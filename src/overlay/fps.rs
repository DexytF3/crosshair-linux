//! Floating FPS counter overlay.
//!
//! The counter measures how often the display server actually presents a
//! frame. On Wayland this uses `wl_surface.frame` callbacks on the counter's
//! own layer surface. On X11 it asks the Present extension for MSC events,
//! whose media-stream counter and timestamp come from the display clock.
//! XWayland's Present clock is driven by a host window instead of the real
//! vblank clock and ticks at roughly 60 Hz whatever the mode, so there the
//! counter reports the refresh rate from the output mode rather than a
//! fabricated measurement. Either way this is the compositor/display frame
//! rate, not the internal frame rate of a game, which a generic overlay
//! cannot read.
//!
//! Rendering happens once per second at most. Between updates the pill only
//! keeps a frame callback alive (or a single deferred Present request), so
//! the cost stays close to zero.

use crate::model::{DisplayInfo, FpsCorner, Position};
use crate::overlay::{target_display, Backend};
use crate::render;
use calloop::channel::{channel, Channel, Event as ChannelEvent};
use calloop::generic::Generic;
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, Interest, Mode, PostAction};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::{present, shape, xproto};
use x11rb::rust_connection::RustConnection;

const PILL_WIDTH: u32 = render::FPS_PILL_WIDTH;
const PILL_HEIGHT: u32 = render::FPS_PILL_HEIGHT;
const MARGIN: i32 = 24;

/// True when this X11 connection is XWayland. Its Present clock is driven by
/// the host compositor's XWayland surface instead of the real vblank clock,
/// and in practice it ticks at a fixed ~60 Hz regardless of the display mode,
/// so it must not be trusted for measurement. A Wayland session implies that
/// any X11 application is talking to XWayland.
fn is_xwayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind.eq_ignore_ascii_case("wayland"))
}

#[derive(Debug, Clone)]
pub struct FpsSpec {
    pub corner: FpsCorner,
    pub opacity: f32,
    pub display: Option<String>,
}

impl FpsSpec {
    fn position(&self) -> Position {
        Position {
            display: self.display.clone(),
            ..Position::default()
        }
    }
}

#[derive(Debug, Clone)]
pub enum FpsCommand {
    Update { spec: FpsSpec, enabled: bool },
    Shutdown,
}

#[derive(Clone)]
pub struct FpsHandle {
    tx: calloop::channel::Sender<FpsCommand>,
}

impl FpsHandle {
    pub fn update(&self, spec: FpsSpec, enabled: bool) {
        let _ = self.tx.send(FpsCommand::Update { spec, enabled });
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(FpsCommand::Shutdown);
    }
}

pub fn spawn(
    backend: Backend,
    spec: FpsSpec,
    enabled: bool,
) -> Result<FpsHandle, String> {
    let (tx, rx) = channel::<FpsCommand>();
    let handle = FpsHandle { tx: tx.clone() };
    let thread_name = match backend {
        Backend::X11 => "crosshair-fps-x11",
        Backend::Wayland => "crosshair-fps-wayland",
        Backend::Gnome => "crosshair-fps-gnome",
    };
    std::thread::Builder::new()
        .name(thread_name.to_string())
        .spawn(move || {
            let result = match backend {
                Backend::X11 => x11_run(rx, spec, enabled),
                Backend::Wayland => wayland_run(rx, spec, enabled),
                Backend::Gnome => Ok(()),
            };
            if let Err(err) = result {
                eprintln!("crosshair-linux: FPS counter failed: {err}");
            }
        })
        .map_err(|e| format!("spawn FPS thread: {e}"))?;
    Ok(handle)
}

fn refresh_of(displays: &[DisplayInfo], position: &Position) -> f32 {
    target_display(displays, position)
        .map(|display| display.refresh_hz)
        .unwrap_or(0.0)
}

fn apply_opacity(pixmap: &mut tiny_skia::Pixmap, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity >= 0.999 {
        return;
    }
    let factor = (opacity * 255.0).round() as u32;
    for pixel in pixmap.data_mut().chunks_exact_mut(4) {
        for channel in pixel.iter_mut() {
            *channel = ((u32::from(*channel) * factor) / 255) as u8;
        }
    }
}

// ---------------------------------------------------------------------------
// X11 / XWayland
// ---------------------------------------------------------------------------

struct X11Fps {
    conn: RustConnection,
    root: xproto::Window,
    depth: u8,
    visual: xproto::Visualid,
    colormap: xproto::Colormap,
    window: Option<xproto::Window>,
    gc: Option<xproto::Gcontext>,
    present_eid: Option<u32>,
    present_working: bool,
    last_msc: u64,
    spec: FpsSpec,
    enabled: bool,
    displays: Vec<DisplayInfo>,
    refresh_hz: f32,
    fps: u32,
    base_msc: Option<u64>,
    base_ust: Option<u64>,
    image: Vec<u8>,
}

impl X11Fps {
    fn new(conn: RustConnection, screen_num: usize) -> Result<Self, String> {
        let screen = conn.setup().roots[screen_num].clone();
        let depth = screen
            .allowed_depths
            .iter()
            .find(|d| d.depth == 32)
            .ok_or_else(|| "the X server does not offer a 32-bit ARGB visual".to_string())?;
        let visual = depth
            .visuals
            .iter()
            .find(|v| v.class == xproto::VisualClass::TRUE_COLOR)
            .or_else(|| depth.visuals.first())
            .ok_or_else(|| "the 32-bit visual has no visuals attached".to_string())?
            .visual_id;
        let depth = depth.depth;
        let colormap = conn
            .generate_id()
            .map_err(|e| format!("allocate FPS colormap id: {e}"))?;
        xproto::create_colormap(
            &conn,
            xproto::ColormapAlloc::NONE,
            colormap,
            screen.root,
            visual,
        )
        .map_err(|e| format!("create FPS colormap: {e}"))?;

        Ok(Self {
            conn,
            root: screen.root,
            depth,
            visual,
            colormap,
            window: None,
            gc: None,
            present_eid: None,
            present_working: !is_xwayland(),
            last_msc: 0,
            spec: FpsSpec {
                corner: FpsCorner::TopLeft,
                opacity: 0.85,
                display: None,
            },
            enabled: false,
            displays: Vec::new(),
            refresh_hz: 0.0,
            fps: 0,
            base_msc: None,
            base_ust: None,
            image: Vec::new(),
        })
    }

    fn ensure_window(&mut self) -> Result<(), String> {
        if self.window.is_some() {
            return Ok(());
        }
        let window = self
            .conn
            .generate_id()
            .map_err(|e| format!("allocate FPS window id: {e}"))?;
        let gc = self
            .conn
            .generate_id()
            .map_err(|e| format!("allocate FPS gc id: {e}"))?;
        let aux = xproto::CreateWindowAux::new()
            .background_pixel(0u32)
            .border_pixel(0u32)
            .override_redirect(1u32)
            .event_mask(xproto::EventMask::EXPOSURE)
            .colormap(self.colormap);
        xproto::create_window(
            &self.conn,
            self.depth,
            window,
            self.root,
            0,
            0,
            PILL_WIDTH as u16,
            PILL_HEIGHT as u16,
            0,
            xproto::WindowClass::INPUT_OUTPUT,
            self.visual,
            &aux,
        )
        .map_err(|e| format!("create FPS window: {e}"))?;
        xproto::create_gc(&self.conn, gc, window, &xproto::CreateGCAux::new())
            .map_err(|e| format!("create FPS gc: {e}"))?;
        shape::rectangles(
            &self.conn,
            shape::SO::SET,
            shape::SK::INPUT,
            xproto::ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &[],
        )
        .map_err(|e| format!("set empty FPS input shape: {e}"))?;
        let title = b"Crosshair Linux FPS";
        let _ = xproto::change_property(
            &self.conn,
            xproto::PropMode::REPLACE,
            window,
            xproto::AtomEnum::WM_NAME,
            xproto::AtomEnum::STRING,
            8,
            title.len() as u32,
            title,
        );
        self.window = Some(window);
        self.gc = Some(gc);
        self.select_present(window);
        Ok(())
    }

    fn select_present(&mut self, window: xproto::Window) {
        if !self.present_working || self.present_eid.is_some() {
            return;
        }
        if self
            .conn
            .extension_information(present::X11_EXTENSION_NAME)
            .ok()
            .flatten()
            .is_none()
        {
            self.present_working = false;
            return;
        }
        if present::query_version(&self.conn, 1, 2)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_none()
        {
            self.present_working = false;
            return;
        }
        let Ok(eid) = self.conn.generate_id() else {
            self.present_working = false;
            return;
        };
        if present::select_input(
            &self.conn,
            eid,
            window,
            present::EventMask::COMPLETE_NOTIFY,
        )
        .is_err()
        {
            self.present_working = false;
            return;
        }
        self.present_eid = Some(eid);
        self.arm(window, 0);
    }

    /// Ask for one Present clock sample. Targeting the current MSC plus one
    /// refresh period means roughly one wake-up per second on Xorg, rather
    /// than one per vblank. A target of zero asks for the next vblank, which
    /// seeds the clock.
    fn arm(&self, window: xproto::Window, target_msc: u64) {
        if !self.present_working {
            return;
        }
        let _ = present::notify_msc(&self.conn, window, 0, target_msc, 0, 0);
    }

    fn next_target(&self, msc: u64) -> u64 {
        let period = if self.refresh_hz >= 1.0 {
            self.refresh_hz.round() as u64
        } else {
            60
        };
        msc.saturating_add(period.max(1))
    }

    fn destroy_window(&mut self) {
        if let Some(window) = self.window.take() {
            let _ = xproto::destroy_window(&self.conn, window);
        }
        if let Some(gc) = self.gc.take() {
            let _ = xproto::free_gc(&self.conn, gc);
        }
        self.present_eid = None;
        self.base_msc = None;
        self.base_ust = None;
        self.last_msc = 0;
        self.image.clear();
    }

    fn render(&mut self) {
        let mut pixmap = render::fps_pill(self.fps, 1);
        apply_opacity(&mut pixmap, self.spec.opacity);
        self.image = if self.conn.setup().image_byte_order == xproto::ImageOrder::LSB_FIRST {
            render::pixmap_to_bgra(&pixmap)
        } else {
            render::pixmap_to_argb_network(&pixmap)
        };
    }

    fn upload(&self, window: xproto::Window) -> Result<(), String> {
        let Some(gc) = self.gc else {
            return Ok(());
        };
        xproto::put_image(
            &self.conn,
            xproto::ImageFormat::Z_PIXMAP,
            window,
            gc,
            PILL_WIDTH as u16,
            PILL_HEIGHT as u16,
            0,
            0,
            0,
            self.depth,
            &self.image,
        )
        .map(|_| ())
        .map_err(|e| format!("upload FPS pixels: {e}"))
    }

    fn apply(&mut self) -> Result<(), String> {
        self.displays = crate::overlay::list_displays(Backend::X11)?;
        self.refresh_hz = refresh_of(&self.displays, &self.spec.position());
        if !self.enabled {
            self.destroy_window();
            self.conn.flush().map_err(|e| format!("flush FPS requests: {e}"))?;
            return Ok(());
        }
        self.ensure_window()?;
        let window = self.window.expect("window created above");
        let display = target_display(&self.displays, &self.spec.position()).cloned();
        let (x, y) = if let Some(display) = display {
            let x = match self.spec.corner {
                FpsCorner::TopLeft | FpsCorner::BottomLeft => display.x + MARGIN,
                _ => display.x + display.width as i32 - PILL_WIDTH as i32 - MARGIN,
            };
            let y = match self.spec.corner {
                FpsCorner::TopLeft | FpsCorner::TopRight => display.y + MARGIN,
                _ => display.y + display.height as i32 - PILL_HEIGHT as i32 - MARGIN,
            };
            (x, y)
        } else {
            (MARGIN, MARGIN)
        };
        xproto::configure_window(
            &self.conn,
            window,
            &xproto::ConfigureWindowAux::new().x(x).y(y),
        )
        .map_err(|e| format!("move FPS window: {e}"))?;
        self.base_msc = None;
        self.base_ust = None;
        self.last_msc = 0;
        // Start from the mode's refresh rate. Present sampling replaces it
        // once a real display clock is available, which it is on Xorg but not
        // under XWayland.
        self.fps = self.refresh_hz.round().clamp(0.0, 999.0) as u32;
        self.arm(window, 0);
        self.render();
        self.upload(window)?;
        xproto::map_window(&self.conn, window).map_err(|e| format!("map FPS window: {e}"))?;
        xproto::configure_window(
            &self.conn,
            window,
            &xproto::ConfigureWindowAux::new().stack_mode(xproto::StackMode::ABOVE),
        )
        .map_err(|e| format!("raise FPS window: {e}"))?;
        self.conn.flush().map_err(|e| format!("flush FPS requests: {e}"))?;
        Ok(())
    }

    /// Turn Present MSC/UST samples into a frame rate. Xorg reports the real
    /// vblank clock here. XWayland's stub clock does not advance since nothing
    /// presents, so no samples arrive and the refresh-rate fallback stays on
    /// screen. Repeated MSC values are ignored rather than treated as a
    /// measurement.
    fn sample(&mut self, msc: u64, ust: u64) -> bool {
        if msc <= self.last_msc {
            return false;
        }
        self.last_msc = msc;
        let (Some(base_msc), Some(base_ust)) = (self.base_msc, self.base_ust) else {
            self.base_msc = Some(msc);
            self.base_ust = Some(ust);
            return false;
        };
        let delta_msc = msc.saturating_sub(base_msc);
        let delta_ust = ust.saturating_sub(base_ust);
        if delta_ust < 900_000 || delta_msc == 0 {
            return false;
        }
        let fps = (delta_msc as f64 * 1_000_000.0 / delta_ust as f64)
            .round()
            .clamp(0.0, 999.0) as u32;
        self.base_msc = Some(msc);
        self.base_ust = Some(ust);
        let changed = fps != self.fps;
        self.fps = fps;
        changed
    }

    /// Keep the fallback in step when the display mode or target monitor
    /// changes. While Present is producing samples, the event handler keeps
    /// the clock armed and the measurement stays authoritative.
    fn refresh_tick(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        if self.present_working {
            // Nudge the clock if the first sample never arrived (for example
            // on a server that only advances Present on presentation).
            if self.last_msc == 0 {
                if let Some(window) = self.window {
                    self.arm(window, 0);
                }
            }
            return false;
        }
        let fps = self.refresh_hz.round().clamp(0.0, 999.0) as u32;
        let changed = fps != self.fps;
        self.fps = fps;
        changed
    }

    fn redraw(&mut self) -> Result<(), String> {
        if let Some(window) = self.window {
            self.render();
            self.upload(window)?;
        }
        Ok(())
    }

    fn handle_events(&mut self) -> Result<(), String> {
        let mut redraw = false;
        while let Some(event) = self
            .conn
            .poll_for_event()
            .map_err(|e| format!("read FPS X11 event: {e}"))?
        {
            match event {
                x11rb::protocol::Event::Expose(_) => redraw = true,
                x11rb::protocol::Event::PresentCompleteNotify(event) => {
                    if self.sample(event.msc, event.ust) {
                        redraw = true;
                    }
                    if self.present_working {
                        if let Some(window) = self.window {
                            let target = self.next_target(event.msc);
                            self.arm(window, target);
                        }
                    }
                }
                _ => {}
            }
        }
        if redraw {
            if let Some(window) = self.window {
                self.render();
                self.upload(window)?;
            }
        }
        self.conn
            .flush()
            .map_err(|e| format!("flush FPS requests: {e}"))?;
        Ok(())
    }

    fn shutdown(&mut self) {
        self.destroy_window();
        let _ = xproto::free_colormap(&self.conn, self.colormap);
        let _ = self.conn.flush();
    }
}

fn duplicate_fd(fd: i32) -> std::io::Result<OwnedFd> {
    let new_fd = unsafe { libc::dup(fd) };
    if new_fd < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(unsafe { OwnedFd::from_raw_fd(new_fd) })
    }
}

fn x11_run(rx: Channel<FpsCommand>, initial: FpsSpec, enabled: bool) -> Result<(), String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("connect to X11: {e}"))?;
    let mut fps = X11Fps::new(conn, screen_num)?;
    fps.spec = initial;
    fps.enabled = enabled;
    fps.apply()?;

    let mut event_loop: EventLoop<X11Fps> =
        EventLoop::try_new().map_err(|e| format!("create FPS event loop: {e}"))?;
    let handle = event_loop.handle();
    let signal = event_loop.get_signal();

    let x_fd = duplicate_fd(fps.conn.stream().as_raw_fd())
        .map_err(|e| format!("duplicate FPS X11 socket: {e}"))?;
    handle
        .insert_source(
            Generic::new(x_fd, Interest::READ, Mode::Level),
            |_, _, fps: &mut X11Fps| match fps.handle_events() {
                Ok(()) => Ok(PostAction::Continue),
                Err(err) => {
                    eprintln!("crosshair-linux: FPS X11 event error: {err}");
                    Ok(PostAction::Remove)
                }
            },
        )
        .map_err(|e| format!("watch FPS X11 socket: {e}"))?;

    handle
        .insert_source(
            Timer::from_duration(Duration::from_secs(1)),
            |_, _, fps: &mut X11Fps| {
                if fps.refresh_tick() {
                    if let Err(err) = fps.redraw() {
                        eprintln!("crosshair-linux: FPS redraw failed: {err}");
                    }
                }
                TimeoutAction::ToDuration(Duration::from_secs(1))
            },
        )
        .map_err(|e| format!("start FPS refresh timer: {e}"))?;

    let channel_signal = signal.clone();
    handle
        .insert_source(
            rx,
            move |event, _, fps: &mut X11Fps| match event {
                ChannelEvent::Msg(FpsCommand::Update { spec, enabled }) => {
                    fps.spec = spec;
                    fps.enabled = enabled;
                    if let Err(err) = fps.apply() {
                        eprintln!("crosshair-linux: FPS update failed: {err}");
                    }
                }
                ChannelEvent::Msg(FpsCommand::Shutdown) => {
                    fps.shutdown();
                    channel_signal.stop();
                }
                ChannelEvent::Closed => channel_signal.stop(),
            },
        )
        .map_err(|e| format!("watch FPS commands: {e}"))?;

    event_loop
        .run(None, &mut fps, |_| {})
        .map_err(|e| format!("run FPS event loop: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Wayland
// ---------------------------------------------------------------------------

use smithay_client_toolkit::compositor::{
    CompositorHandler, CompositorState, FrameCallbackData, Region,
};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{delegate_registry, delegate_dispatch2};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_output, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

struct FpsSurface {
    layer: LayerSurface,
    pool: SlotPool,
    scale: u32,
    configured: bool,
}

struct WaylandFps {
    conn: Connection,
    registry_state: RegistryState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm: Shm,
    output_state: OutputState,
    qh: QueueHandle<Self>,
    surface: Option<FpsSurface>,
    spec: FpsSpec,
    enabled: bool,
    ready: bool,
    fps: u32,
    frames: u32,
    last_count: Instant,
}

impl WaylandFps {
    fn apply(&mut self) -> Result<(), String> {
        self.surface = None;
        if !self.enabled {
            self.conn
                .flush()
                .map_err(|e| format!("flush FPS requests: {e}"))?;
            return Ok(());
        }
        let displays = crate::overlay::list_displays(Backend::Wayland).unwrap_or_default();
        let target = target_display(&displays, &self.spec.position())
            .map(|display| display.id.clone());
        let outputs = self.output_state.outputs().collect::<Vec<_>>();
        let mut chosen = None;
        for (index, output) in outputs.iter().enumerate() {
            let Some(info) = self.output_state.info(output) else {
                continue;
            };
            let display = crate::overlay::wayland::display_from_output(&info, index, false);
            if target.as_deref().map_or(true, |id| id == display.id) {
                chosen = Some((output.clone(), info.scale_factor.max(1) as u32));
                break;
            }
        }
        let Some((output, scale)) = chosen else {
            self.conn
                .flush()
                .map_err(|e| format!("flush FPS requests: {e}"))?;
            return Ok(());
        };

        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layer_shell.create_layer_surface(
            &self.qh,
            surface,
            Layer::Overlay,
            Some("crosshair-linux-fps"),
            Some(&output),
        );
        let (anchor, top, right, bottom, left) = match self.spec.corner {
            FpsCorner::TopLeft => (Anchor::TOP | Anchor::LEFT, MARGIN, 0, 0, MARGIN),
            FpsCorner::TopRight => (Anchor::TOP | Anchor::RIGHT, MARGIN, MARGIN, 0, 0),
            FpsCorner::BottomLeft => (Anchor::BOTTOM | Anchor::LEFT, 0, 0, MARGIN, MARGIN),
            FpsCorner::BottomRight => (Anchor::BOTTOM | Anchor::RIGHT, 0, MARGIN, MARGIN, 0),
        };
        layer.set_anchor(anchor);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_exclusive_zone(-1);
        layer.set_size(PILL_WIDTH, PILL_HEIGHT);
        layer.set_margin(top, right, bottom, left);
        match Region::new(&self.compositor) {
            Ok(region) => layer.set_input_region(Some(region.wl_region())),
            Err(_) => layer.set_input_region(None),
        }
        let buffer_width = PILL_WIDTH * scale;
        let buffer_height = PILL_HEIGHT * scale;
        let pool_len = (buffer_width as usize)
            .saturating_mul(buffer_height as usize)
            .saturating_mul(4)
            .max(4);
        let pool = SlotPool::new(pool_len, &self.shm)
            .map_err(|e| format!("create FPS shm pool: {e}"))?;
        layer.commit();
        self.surface = Some(FpsSurface {
            layer,
            pool,
            scale,
            configured: false,
        });
        self.conn
            .flush()
            .map_err(|e| format!("flush FPS requests: {e}"))?;
        Ok(())
    }

    fn draw(&mut self) -> Result<(), String> {
        let Some(entry) = self.surface.as_mut() else {
            return Ok(());
        };
        let scale = entry.scale.max(1);
        let width = (PILL_WIDTH * scale) as i32;
        let height = (PILL_HEIGHT * scale) as i32;
        let stride = width * 4;
        let mut pixmap = render::fps_pill(self.fps, scale);
        apply_opacity(&mut pixmap, self.spec.opacity);
        let pixels = render::pixmap_to_bgra(&pixmap);
        let (buffer, canvas) = entry
            .pool
            .create_buffer(width, height, stride, wl_shm::Format::Argb8888)
            .map_err(|e| format!("allocate FPS buffer: {e}"))?;
        canvas[..pixels.len()].copy_from_slice(&pixels);
        let surface = entry.layer.wl_surface().clone();
        let _ = surface.set_buffer_scale(scale as i32);
        surface.damage_buffer(0, 0, width, height);
        buffer
            .attach_to(&surface)
            .map_err(|e| format!("attach FPS buffer: {e}"))?;
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        entry.layer.commit();
        entry.configured = true;
        self.conn
            .flush()
            .map_err(|e| format!("flush FPS frame: {e}"))?;
        Ok(())
    }

    fn tick(&mut self) -> bool {
        let elapsed = self.last_count.elapsed();
        if elapsed.as_millis() < 900 {
            return false;
        }
        let millis = elapsed.as_millis().max(1);
        let fps = ((self.frames as u128 * 1000) / millis).min(999) as u32;
        self.frames = 0;
        self.last_count = Instant::now();
        let changed = fps != self.fps;
        self.fps = fps;
        changed
    }

    fn shutdown(&mut self) {
        self.surface = None;
        let _ = self.conn.flush();
    }
}

impl CompositorHandler for WaylandFps {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        self.frames = self.frames.saturating_add(1);
        if self.tick() {
            if let Err(err) = self.draw() {
                eprintln!("crosshair-linux: FPS redraw failed: {err}");
            }
            return;
        }
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        surface.commit();
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for WaylandFps {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        if self.ready {
            if let Err(err) = self.apply() {
                eprintln!("crosshair-linux: FPS output change failed: {err}");
            }
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        if self.ready {
            if let Err(err) = self.apply() {
                eprintln!("crosshair-linux: FPS output update failed: {err}");
            }
        }
    }

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        if self.ready {
            if let Err(err) = self.apply() {
                eprintln!("crosshair-linux: FPS output removal failed: {err}");
            }
        }
    }
}

impl LayerShellHandler for WaylandFps {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.surface = None;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        if self.surface.as_ref().map(|entry| &entry.layer) != Some(layer) {
            return;
        }
        if self.surface.as_ref().map(|entry| entry.configured) == Some(true) {
            return;
        }
        if let Err(err) = self.draw() {
            eprintln!("crosshair-linux: FPS draw failed: {err}");
        }
    }
}

impl ShmHandler for WaylandFps {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for WaylandFps {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}

delegate_registry!(WaylandFps);
delegate_dispatch2!(WaylandFps);

fn wayland_run(rx: Channel<FpsCommand>, initial: FpsSpec, enabled: bool) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("connect to Wayland: {e}"))?;
    let (globals, mut queue) =
        registry_queue_init(&conn).map_err(|e| format!("initialize FPS registry: {e}"))?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|e| format!("wl_compositor is unavailable: {e}"))?;
    let layer_shell = LayerShell::bind(&globals, &qh)
        .map_err(|e| format!("zwlr_layer_shell_v1 is unavailable: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm is unavailable: {e}"))?;
    let registry_state = RegistryState::new(&globals);
    let output_state = OutputState::new(&globals, &qh);

    let mut state = WaylandFps {
        conn: conn.clone(),
        registry_state,
        compositor,
        layer_shell,
        shm,
        output_state,
        qh,
        surface: None,
        spec: initial,
        enabled,
        ready: false,
        fps: 0,
        frames: 0,
        last_count: Instant::now(),
    };
    queue
        .roundtrip(&mut state)
        .map_err(|e| format!("read FPS outputs: {e}"))?;
    state.apply()?;
    state.ready = true;

    let mut event_loop: EventLoop<WaylandFps> =
        EventLoop::try_new().map_err(|e| format!("create FPS event loop: {e}"))?;
    let handle = event_loop.handle();
    let signal = event_loop.get_signal();
    smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource::new(conn, queue)
        .insert(handle.clone())
        .map_err(|e| format!("watch FPS Wayland socket: {e}"))?;

    let channel_signal = signal.clone();
    handle
        .insert_source(
            rx,
            move |event, _, state: &mut WaylandFps| match event {
                ChannelEvent::Msg(FpsCommand::Update { spec, enabled }) => {
                    let needs_surface = state.spec.corner != spec.corner
                        || state.spec.display != spec.display
                        || state.surface.is_none();
                    let was_enabled = state.enabled;
                    state.spec = spec;
                    state.enabled = enabled;
                    if enabled && !needs_surface && was_enabled {
                        // Opacity-only changes can reuse the layer surface; a
                        // recreate here would flicker while dragging.
                        if let Err(err) = state.draw() {
                            eprintln!("crosshair-linux: FPS redraw failed: {err}");
                        }
                        return;
                    }
                    state.fps = 0;
                    state.frames = 0;
                    state.last_count = Instant::now();
                    if let Err(err) = state.apply() {
                        eprintln!("crosshair-linux: FPS update failed: {err}");
                    }
                }
                ChannelEvent::Msg(FpsCommand::Shutdown) => {
                    state.shutdown();
                    channel_signal.stop();
                }
                ChannelEvent::Closed => channel_signal.stop(),
            },
        )
        .map_err(|e| format!("watch FPS commands: {e}"))?;

    event_loop
        .run(None, &mut state, |_| {})
        .map_err(|e| format!("run FPS event loop: {e}"))?;
    Ok(())
}
