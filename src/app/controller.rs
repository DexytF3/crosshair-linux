//! Main application controller, coordinating config persistence, the overlay
//! backend, global hotkeys, the system tray, and the settings window UI.

use crate::action::AppAction;
use crate::hotkeys::{self, HotkeyBackend, HotkeyService};
use crate::model::{
    ActiveWindow, Config, DisplayInfo, FpsCorner, Position, PositionMode, Profile, Style, Theme,
};
use crate::overlay::fps::{self, FpsHandle, FpsSpec};
use crate::overlay::{self, Backend, OverlayHandle, OverlaySpec};
use crate::tracker::{self, TrackerHandle};
use crate::tray::{self, TrayHandle};
use crate::ui::{self, window::Ui};
use gtk4::prelude::*;
use gtk4::glib;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use async_channel::Sender;

pub struct UiSnapshot {
    pub config: Config,
    pub backend: Option<Backend>,
    pub displays: Vec<DisplayInfo>,
    pub effective_display: Option<String>,
    pub wayland_session: bool,
    pub follow_available: bool,
    pub hotkey_backend: Option<HotkeyBackend>,
    pub hotkey_error: Option<String>,
    pub active_window: Option<ActiveWindow>,
    pub active_profile: Option<usize>,
    pub tracker_source: Option<&'static str>,
    pub gnome_session: bool,
    pub gnome_extension: bool,
}

struct ControllerInner {
    app: gtk4::Application,
    config: RefCell<Config>,
    backend: Option<Backend>,
    displays: RefCell<Vec<DisplayInfo>>,
    wayland_session: bool,
    overlay: RefCell<Option<OverlayHandle>>,
    fps: RefCell<Option<FpsHandle>>,
    hotkey: RefCell<Option<HotkeyService>>,
    hotkey_backend: Cell<Option<HotkeyBackend>>,
    hotkey_error: RefCell<Option<String>>,
    tray: RefCell<Option<TrayHandle>>,
    tracker: RefCell<Option<TrackerHandle>>,
    tracker_started: Cell<bool>,
    tracker_source: Cell<Option<&'static str>>,
    active_window: RefCell<Option<ActiveWindow>>,
    active_profile: RefCell<Option<usize>>,
    /// True when a profile was explicitly loaded for editing while the
    /// settings window is focused, so focus changes inside Settings do not
    /// discard it.
    profile_pinned: Cell<bool>,
    gnome_session: bool,
    gnome_extension: Cell<bool>,
    gnome_follow: bool,
    ui: RefCell<Option<Rc<Ui>>>,
    tx: Sender<AppAction>,
    save_source: RefCell<Option<glib::SourceId>>,
    css_provider: gtk4::CssProvider,
}

#[derive(Clone)]
pub struct Controller {
    inner: Arc<ControllerInner>,
}

impl Controller {
    pub fn new(app: gtk4::Application, tx: Sender<AppAction>) -> Self {
        let config = Config::load();
        let backend = overlay::detect_backend();
        let displays = backend.and_then(|b| overlay::list_displays(b).ok()).unwrap_or_default();
        let wayland_session = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let gnome_session = crate::gnome::is_gnome_session();
        let gnome_extension = gnome_session && crate::gnome::available();
        let gnome_follow = backend == Some(Backend::Gnome) && crate::gnome::supports_follow();

        let css_provider = gtk4::CssProvider::new();
        ui::theme::apply(&css_provider, config.theme);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &css_provider,
                // Some distributions/themes install their palette as a user
                // stylesheet (~/.config/gtk-4.0/gtk.css). Go just above the
                // user priority so our own theme always wins.
                gtk4::STYLE_PROVIDER_PRIORITY_USER + 10,
            );
        }

        let inner = Arc::new(ControllerInner {
            app,
            config: RefCell::new(config),
            backend,
            displays: RefCell::new(displays),
            wayland_session,
            overlay: RefCell::new(None),
            fps: RefCell::new(None),
            hotkey: RefCell::new(None),
            hotkey_backend: Cell::new(None),
            hotkey_error: RefCell::new(None),
            tray: RefCell::new(None),
            tracker: RefCell::new(None),
            tracker_started: Cell::new(false),
            tracker_source: Cell::new(None),
            active_window: RefCell::new(None),
            active_profile: RefCell::new(None),
            profile_pinned: Cell::new(false),
            gnome_session,
            gnome_extension: Cell::new(gnome_extension),
            gnome_follow,
            ui: RefCell::new(None),
            tx,
            save_source: RefCell::new(None),
            css_provider,
        });
        Self { inner }
    }

    pub fn app(&self) -> &gtk4::Application {
        &self.inner.app
    }

    pub fn config(&self) -> Config {
        self.inner.config.borrow().clone()
    }

    fn follow_available(&self) -> bool {
        match self.inner.backend {
            Some(Backend::Gnome) => self.inner.gnome_follow,
            Some(Backend::X11) => !self.inner.wayland_session,
            _ => false,
        }
    }

    pub fn snapshot(&self) -> UiSnapshot {
        let config = self.inner.config.borrow().clone();
        let displays = self.inner.displays.borrow().clone();
        let effective = overlay::target_display(&displays, &config.position).map(|d| d.id.clone());
        let follow_available = self.follow_available();
        UiSnapshot {
            config,
            backend: self.inner.backend,
            displays,
            effective_display: effective,
            wayland_session: self.inner.wayland_session,
            follow_available,
            hotkey_backend: self.inner.hotkey_backend.get(),
            hotkey_error: self.inner.hotkey_error.borrow().clone(),
            active_window: self.inner.active_window.borrow().clone(),
            active_profile: self.inner.active_profile.borrow().clone(),
            tracker_source: self.inner.tracker_source.get(),
            gnome_session: self.inner.gnome_session,
            gnome_extension: self.inner.gnome_extension.get(),
        }
    }

    pub fn bind_ui(&self, ui: Rc<Ui>) {
        *self.inner.ui.borrow_mut() = Some(ui);
        self.start_tracker();
        self.reconcile_window_state();
        self.sync_fps();
        self.sync_tray();
        self.sync_hotkeys();
        self.refresh_ui();
    }

    fn start_tracker(&self) {
        if self.inner.tracker_started.replace(true) {
            return;
        }
        let (tx, rx) = async_channel::bounded(16);
        match tracker::spawn(tx) {
            Some(handle) => {
                self.inner.tracker_source.set(Some(handle.source));
                *self.inner.tracker.borrow_mut() = Some(handle);
                let controller = self.clone();
                glib::spawn_future_local(async move {
                    while let Ok(info) = rx.recv().await {
                        controller.on_active_window(info);
                    }
                });
            }
            None => {
                self.inner.tracker_source.set(None);
            }
        }
    }

    fn restart_tracker(&self) {
        *self.inner.tracker.borrow_mut() = None;
        self.inner.tracker_started.set(false);
        *self.inner.active_window.borrow_mut() = None;
        self.start_tracker();
        self.reconcile_window_state();
    }

    fn on_active_window(&self, info: ActiveWindow) {
        if self.inner.active_window.borrow().as_ref() == Some(&info) {
            return;
        }
        *self.inner.active_window.borrow_mut() = Some(info);
        self.reconcile_window_state();
    }

    /// Recompute profile matching, overlay visibility, and the settings UI
    /// after focus, profile, or auto-hide settings change.
    fn reconcile_window_state(&self) {
        let (self_focused, profile_match) = {
            let cfg = self.inner.config.borrow();
            let window = self.inner.active_window.borrow();
            match window.as_ref() {
                Some(info) if info.is_self_window() => (true, None),
                Some(info) => (
                    false,
                    cfg.profiles
                        .iter()
                        .position(|profile| {
                            profile.matches(&info.class, &info.title, &info.process)
                        }),
                ),
                None => (false, None),
            }
        };
        let auto_switch = self.inner.config.borrow().auto_switch_profiles;
        if self_focused {
            // Keep a profile that was loaded from the list for editing, but do
            // not carry the game's matched profile into Settings; that would
            // preview the profile in the overlay while the controls show the
            // base style.
            if !auto_switch || !self.inner.profile_pinned.get() {
                *self.inner.active_profile.borrow_mut() = None;
                self.inner.profile_pinned.set(false);
            }
        } else {
            self.inner.profile_pinned.set(false);
            *self.inner.active_profile.borrow_mut() =
                if auto_switch { profile_match } else { None };
        }
        self.sync_overlay();
        self.sync_tray();
        self.refresh_ui();
    }

    fn effective_style_position(&self, cfg: &Config) -> (Style, Position) {
        if cfg.auto_switch_profiles {
            if let Some(index) = *self.inner.active_profile.borrow() {
                if let Some(profile) = cfg.profiles.get(index) {
                    return (profile.style.clone(), profile.position.clone());
                }
            }
        }
        (cfg.style.clone(), cfg.position.clone())
    }

    fn auto_visible(&self, cfg: &Config) -> bool {
        if !cfg.auto_hide_unmatched && !cfg.auto_hide_not_fullscreen {
            return true;
        }
        let window = self.inner.active_window.borrow();
        let Some(info) = window.as_ref() else {
            // Without focus information there is nothing reliable to hide on.
            return true;
        };
        if info.is_self_window() {
            return true;
        }
        let mut visible = true;
        if cfg.auto_hide_unmatched && !cfg.profiles.is_empty() {
            let matches = cfg
                .profiles
                .iter()
                .any(|profile| profile.matches(&info.class, &info.title, &info.process));
            if !matches {
                visible = false;
            }
        }
        if cfg.auto_hide_not_fullscreen && !info.fullscreen {
            visible = false;
        }
        visible
    }

    fn mirror_edit_to_profile(&self, cfg: &mut Config) {
        let Some(index) = *self.inner.active_profile.borrow() else {
            return;
        };
        if !cfg.auto_switch_profiles {
            return;
        }
        let style = cfg.style.clone();
        let position = cfg.position.clone();
        if let Some(profile) = cfg.profiles.get_mut(index) {
            profile.style = style;
            profile.position = position;
        }
    }

    pub fn refresh_ui(&self) {
        if let Some(ui) = self.inner.ui.borrow().as_ref() {
            ui::window::refresh(self, ui);
        }
    }

    // -----------------------------------------------------------------------
    // Actions & Events
    // -----------------------------------------------------------------------

    pub fn handle_action(&self, action: AppAction) {
        match action {
            AppAction::Toggle => {
                let mut cfg = self.inner.config.borrow_mut();
                cfg.overlay_on = !cfg.overlay_on;
                let active = cfg.overlay_on;
                drop(cfg);
                self.schedule_save();
                self.sync_overlay();
                self.refresh_ui();
                self.sync_tray();
                let state_name = if active { "visible" } else { "hidden" };
                self.notice(format!("Crosshair is now {state_name}."));
            }
            AppAction::Show => {
                let mut cfg = self.inner.config.borrow_mut();
                if !cfg.overlay_on {
                    cfg.overlay_on = true;
                    drop(cfg);
                    self.schedule_save();
                    self.sync_overlay();
                    self.refresh_ui();
                    self.sync_tray();
                }
            }
            AppAction::Hide => {
                let mut cfg = self.inner.config.borrow_mut();
                if cfg.overlay_on {
                    cfg.overlay_on = false;
                    drop(cfg);
                    self.schedule_save();
                    self.sync_overlay();
                    self.refresh_ui();
                    self.sync_tray();
                }
            }
            AppAction::OpenSettings => {
                self.present_settings();
            }
            AppAction::Quit => {
                self.quit();
            }
            AppAction::Notice(msg) => {
                self.notice(msg);
            }
        }
    }

    pub fn present_settings(&self) {
        if let Some(ui) = self.inner.ui.borrow().as_ref() {
            ui.window.present();
        }
    }

    pub fn notice(&self, message: impl Into<String>) {
        let msg = message.into();
        eprintln!("crosshair-linux: {msg}");
        if let Some(ui) = self.inner.ui.borrow().as_ref() {
            ui::window::show_notice(ui, &msg);
        }
    }

    pub fn quit(&self) {
        self.flush_save();
        self.shutdown_overlay();
        self.shutdown_fps();
        self.inner.hotkey.borrow_mut().take();
        if let Some(tray) = self.inner.tray.borrow_mut().take() {
            tray.shutdown();
        }
        self.inner.app.quit();
    }

    // -----------------------------------------------------------------------
    // State mutators
    // -----------------------------------------------------------------------

    pub fn set_enabled(&self, enabled: bool) {
        let mut cfg = self.inner.config.borrow_mut();
        if cfg.overlay_on == enabled {
            return;
        }
        cfg.overlay_on = enabled;
        drop(cfg);
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
        self.sync_tray();
    }

    pub fn update_style(&self, f: impl FnOnce(&mut Style)) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            f(&mut cfg.style);
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
    }

    pub fn set_crosshair(&self, source: &str) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.style.crosshair = source.to_string();
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
    }

    pub fn reload_crosshairs(&self) {
        let displays = self.inner.backend.and_then(|b| overlay::list_displays(b).ok()).unwrap_or_default();
        *self.inner.displays.borrow_mut() = displays;
        if let Some(ui) = self.inner.ui.borrow().as_ref() {
            ui::window::reload_crosshairs(self, ui);
        }
    }

    pub fn set_show_all(&self, show_all: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.show_on_all_displays = show_all;
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
    }

    pub fn set_display(&self, display: Option<String>) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.position.display = display;
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.sync_fps();
        self.refresh_ui();
    }

    pub fn set_position_mode(&self, mode: PositionMode) {
        {
            if mode == PositionMode::Follow && !self.follow_available() {
                return;
            }
            let mut cfg = self.inner.config.borrow_mut();
            cfg.position.mode = mode;
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
    }

    pub fn update_position(&self, f: impl FnOnce(&mut Position)) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            f(&mut cfg.position);
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
    }

    pub fn set_theme(&self, theme: Theme) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.theme = theme;
        }
        self.schedule_save();
        ui::theme::apply(&self.inner.css_provider, theme);
        self.refresh_ui();
    }

    pub fn set_fps_enabled(&self, enabled: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.fps.enabled = enabled;
        }
        self.schedule_save();
        self.sync_fps();
        self.refresh_ui();
    }

    pub fn set_fps_corner(&self, corner: FpsCorner) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.fps.corner = corner;
        }
        self.schedule_save();
        self.sync_fps();
        self.refresh_ui();
    }

    pub fn set_fps_opacity(&self, opacity: f32) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.fps.opacity = opacity.clamp(0.2, 1.0);
        }
        self.schedule_save();
        self.sync_fps();
        self.refresh_ui();
    }

    pub fn set_tray_enabled(&self, enabled: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.tray = enabled;
        }
        self.schedule_save();
        self.sync_tray();
        self.refresh_ui();
    }

    pub fn apply_hotkey_entry(&self, entry: &gtk4::Entry) {
        let text = entry.text().trim().to_string();
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.toggle_hotkey = text;
        }
        self.schedule_save();
        self.sync_hotkeys();
        self.refresh_ui();
    }

    pub fn reset_style(&self) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            let crosshair = cfg.style.crosshair.clone();
            cfg.style = Style::default();
            cfg.style.crosshair = crosshair;
            self.mirror_edit_to_profile(&mut cfg);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
        self.notice("Style reset to defaults.");
    }

    pub fn set_auto_switch_profiles(&self, enabled: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.auto_switch_profiles = enabled;
        }
        if !enabled {
            self.inner.profile_pinned.set(false);
        }
        self.schedule_save();
        self.reconcile_window_state();
    }

    pub fn set_auto_hide_unmatched(&self, enabled: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.auto_hide_unmatched = enabled;
        }
        self.schedule_save();
        self.reconcile_window_state();
    }

    pub fn set_auto_hide_not_fullscreen(&self, enabled: bool) {
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.auto_hide_not_fullscreen = enabled;
        }
        self.schedule_save();
        self.reconcile_window_state();
    }

    pub fn add_profile(&self, name: &str, class: &str, title: &str, process: &str) {
        let window = self.inner.active_window.borrow().clone();
        let mut class = class.trim().to_string();
        let title = title.trim().to_string();
        let mut process = process.trim().to_string();
        if class.is_empty() && title.is_empty() && process.is_empty() {
            if let Some(info) = window.as_ref().filter(|info| !info.is_self_window()) {
                class = info.class.trim().to_string();
                process = info.process.trim().to_string();
            }
        }
        if class.is_empty() && title.is_empty() && process.is_empty() {
            self.notice(
                "Focus the game first, or enter a window class, title, or process name to match.",
            );
            return;
        }
        let mut name = name.trim().to_string();
        if name.is_empty() {
            name = window
                .as_ref()
                .filter(|info| !info.is_self_window())
                .and_then(|info| {
                    let title = info.title.trim();
                    if !title.is_empty() {
                        Some(title.chars().take(32).collect::<String>())
                    } else if !info.class.trim().is_empty() {
                        Some(info.class.trim().to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| {
                    format!("Profile {}", self.inner.config.borrow().profiles.len() + 1)
                });
        }
        let mut cfg = self.inner.config.borrow_mut();
        if cfg
            .profiles
            .iter()
            .any(|profile| profile.name.eq_ignore_ascii_case(&name))
        {
            drop(cfg);
            self.notice(format!("A profile named \"{name}\" already exists."));
            return;
        }
        let style = cfg.style.clone();
        let position = cfg.position.clone();
        let auto_switch = cfg.auto_switch_profiles;
        let index = cfg.profiles.len();
        cfg.profiles.push(Profile {
            name: name.clone(),
            class,
            title,
            process,
            style,
            position,
        });
        drop(cfg);
        if auto_switch {
            *self.inner.active_profile.borrow_mut() = Some(index);
            self.inner.profile_pinned.set(true);
        }
        self.schedule_save();
        self.reconcile_window_state();
        self.notice(format!("Saved profile \"{name}\"."));
    }

    pub fn remove_profile(&self, index: usize) {
        let removed = {
            let mut cfg = self.inner.config.borrow_mut();
            if index < cfg.profiles.len() {
                Some(cfg.profiles.remove(index))
            } else {
                None
            }
        };
        let Some(profile) = removed else {
            return;
        };
        {
            let mut active = self.inner.active_profile.borrow_mut();
            if let Some(current) = *active {
                if current == index {
                    *active = None;
                    self.inner.profile_pinned.set(false);
                } else if current > index {
                    *active = Some(current - 1);
                }
            }
        }
        self.schedule_save();
        self.reconcile_window_state();
        self.notice(format!("Deleted profile \"{}\".", profile.name));
    }

    pub fn load_profile(&self, index: usize) {
        let profile = self.inner.config.borrow().profiles.get(index).cloned();
        let Some(profile) = profile else {
            return;
        };
        {
            let mut cfg = self.inner.config.borrow_mut();
            cfg.style = profile.style.clone();
            cfg.position = profile.position.clone();
            if cfg.auto_switch_profiles {
                *self.inner.active_profile.borrow_mut() = Some(index);
                self.inner.profile_pinned.set(true);
            } else {
                self.inner.profile_pinned.set(false);
            }
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
        self.notice(format!("Loaded profile \"{}\" into the editor.", profile.name));
    }

    pub fn update_profile_from_current(&self, index: usize) {
        let updated = {
            let mut cfg = self.inner.config.borrow_mut();
            let style = cfg.style.clone();
            let position = cfg.position.clone();
            if let Some(profile) = cfg.profiles.get_mut(index) {
                profile.style = style;
                profile.position = position;
                Some(profile.name.clone())
            } else {
                None
            }
        };
        let Some(name) = updated else {
            return;
        };
        if self.inner.config.borrow().auto_switch_profiles {
            *self.inner.active_profile.borrow_mut() = Some(index);
            self.inner.profile_pinned.set(true);
        }
        self.schedule_save();
        self.sync_overlay();
        self.refresh_ui();
        self.notice(format!("Updated profile \"{name}\" from the current style."));
    }

    pub fn install_gnome_extension(&self) {
        match crate::gnome::install_extension() {
            Ok(message) => {
                self.inner.gnome_extension.set(crate::gnome::available());
                if self.inner.gnome_extension.get() {
                    self.restart_tracker();
                }
                self.notice(message);
                self.refresh_ui();
            }
            Err(err) => self.notice(format!("Could not install GNOME extension: {err}")),
        }
    }

    pub fn show_about(&self) {
        let ui = self.inner.ui.borrow().as_ref().cloned();
        let Some(ui) = ui else {
            return;
        };
        ui::about::present(&ui.window);
    }

    // -----------------------------------------------------------------------
    // Orchestration & Services
    // -----------------------------------------------------------------------

    fn sync_overlay(&self) {
        let backend = self.inner.backend;
        let (master, visible, spec) = {
            let cfg = self.inner.config.borrow();
            let master = cfg.overlay_on;
            let visible = self.auto_visible(&cfg);
            let (style, position) = self.effective_style_position(&cfg);
            (
                master,
                visible,
                OverlaySpec::new(style, position, cfg.show_on_all_displays),
            )
        };

        if !master {
            self.shutdown_overlay();
            return;
        }

        let Some(backend) = backend else {
            self.shutdown_overlay();
            return;
        };

        let mut overlay_ref = self.inner.overlay.borrow_mut();
        if let Some(handle) = overlay_ref.as_ref() {
            if handle.backend == backend {
                handle.update(spec, visible);
                return;
            }
            handle.shutdown();
            *overlay_ref = None;
        }

        match overlay::spawn(backend, spec, visible) {
            Ok(handle) => {
                *overlay_ref = Some(handle);
            }
            Err(err) => {
                self.notice(format!("Could not start overlay: {err}"));
            }
        }
    }

    fn shutdown_overlay(&self) {
        if let Some(handle) = self.inner.overlay.borrow_mut().take() {
            handle.shutdown();
        }
    }

    fn fps_spec(&self) -> FpsSpec {
        let cfg = self.inner.config.borrow();
        FpsSpec {
            corner: cfg.fps.corner,
            opacity: cfg.fps.clamped_opacity(),
            display: cfg.position.display.clone(),
        }
    }

    fn sync_fps(&self) {
        let enabled = self.inner.config.borrow().fps.enabled;
        let backend = self.inner.backend.map(|backend| match backend {
            // The FPS pill is not part of the GNOME extension; use the
            // XWayland/X11 backend for it on GNOME Wayland.
            Backend::Gnome => Backend::X11,
            other => other,
        });
        let Some(backend) = backend else {
            if let Some(handle) = self.inner.fps.borrow_mut().take() {
                handle.shutdown();
            }
            return;
        };
        let spec = self.fps_spec();
        let mut fps_ref = self.inner.fps.borrow_mut();
        if let Some(handle) = fps_ref.as_ref() {
            handle.update(spec, enabled);
            return;
        }
        if !enabled {
            return;
        }
        match fps::spawn(backend, spec, enabled) {
            Ok(handle) => {
                *fps_ref = Some(handle);
            }
            Err(err) => {
                self.notice(format!("Could not start the FPS counter: {err}"));
            }
        }
    }

    fn shutdown_fps(&self) {
        if let Some(handle) = self.inner.fps.borrow_mut().take() {
            handle.shutdown();
        }
    }

    fn sync_hotkeys(&self) {
        let hotkey_str = self.inner.config.borrow().toggle_hotkey.clone();
        self.inner.hotkey.borrow_mut().take();
        self.inner.hotkey_backend.set(None);
        self.inner.hotkey_error.borrow_mut().take();

        if hotkey_str.trim().is_empty() {
            return;
        }

        match hotkeys::start(&hotkey_str, self.inner.tx.clone()) {
            Ok(service) => {
                self.inner.hotkey_backend.set(Some(service.backend));
                *self.inner.hotkey.borrow_mut() = Some(service);
            }
            Err(err) => {
                *self.inner.hotkey_error.borrow_mut() = Some(err.clone());
                self.notice(err);
            }
        }
    }

    fn sync_tray(&self) {
        let (enabled, visible, backend_label, hotkey) = {
            let cfg = self.inner.config.borrow();
            let backend_str = self.inner.backend.map_or("No backend", Backend::label);
            (cfg.tray, cfg.overlay_on, backend_str, cfg.toggle_hotkey.clone())
        };

        if !enabled {
            if let Some(tray) = self.inner.tray.borrow_mut().take() {
                tray.shutdown();
            }
            return;
        }

        let tray_ref = self.inner.tray.borrow();
        if let Some(tray) = tray_ref.as_ref() {
            tray.set_visible(visible);
            tray.set_status(backend_label, &hotkey);
            return;
        }
        drop(tray_ref);

        match tray::spawn(self.inner.tx.clone(), visible, backend_label, &hotkey) {
            Ok(tray) => {
                *self.inner.tray.borrow_mut() = Some(tray);
            }
            Err(err) => {
                // Tray failure on desktops without SNI host is non-fatal.
                eprintln!("crosshair-linux: tray warning: {err}");
            }
        }
    }

    fn schedule_save(&self) {
        if let Some(source) = self.inner.save_source.borrow_mut().take() {
            remove_source(source);
        }
        let inner = self.inner.clone();
        let source = glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
            inner.save_source.borrow_mut().take();
            let cfg = inner.config.borrow().clone();
            if let Err(err) = cfg.save() {
                eprintln!("crosshair-linux: save config: {err}");
            }
        });
        *self.inner.save_source.borrow_mut() = Some(source);
    }

    fn flush_save(&self) {
        if let Some(source) = self.inner.save_source.borrow_mut().take() {
            remove_source(source);
        }
        let cfg = self.inner.config.borrow().clone();
        if let Err(err) = cfg.save() {
            eprintln!("crosshair-linux: save config: {err}");
        }
    }
}

fn remove_source(source: glib::SourceId) {
    // `SourceId::remove` panics when the source already fired. Calling the
    // FFI directly keeps shutdown safe in that case.
    unsafe {
        glib::ffi::g_source_remove(source.as_raw());
    }
}
