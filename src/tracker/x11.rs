use crate::model::ActiveWindow;
use async_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

struct Atoms {
    active: Atom,
    wm_state: Atom,
    fullscreen: Atom,
    net_wm_name: Atom,
    utf8_string: Atom,
    pid: Atom,
}

fn intern(conn: &RustConnection, name: &str) -> Option<Atom> {
    let atom = conn
        .intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()?
        .atom;
    (atom != x11rb::NONE).then_some(atom)
}

impl Atoms {
    fn new(conn: &RustConnection) -> Option<Self> {
        Some(Self {
            active: intern(conn, "_NET_ACTIVE_WINDOW")?,
            wm_state: intern(conn, "_NET_WM_STATE")?,
            fullscreen: intern(conn, "_NET_WM_STATE_FULLSCREEN")?,
            net_wm_name: intern(conn, "_NET_WM_NAME")?,
            utf8_string: intern(conn, "UTF8_STRING")?,
            pid: intern(conn, "_NET_WM_PID")?,
        })
    }
}

pub fn available() -> bool {
    if std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    x11rb::connect(None).is_ok()
}

pub fn spawn(
    tx: Sender<ActiveWindow>,
    stop: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let atoms = Atoms::new(&conn)?;
    std::thread::Builder::new()
        .name("crosshair-focus-x11".to_string())
        .spawn(move || {
            let mut last = ActiveWindow::default();
            while !stop.load(Ordering::Relaxed) {
                let info = read(&conn, root, &atoms);
                if info != last {
                    if tx.send_blocking(info.clone()).is_err() {
                        break;
                    }
                    last = info;
                }
                sleep(stop.as_ref(), 400);
            }
        })
        .ok()
}

fn read(conn: &RustConnection, root: Window, atoms: &Atoms) -> ActiveWindow {
    let active = conn
        .get_property(false, root, atoms.active, AtomEnum::WINDOW, 0, 1)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().and_then(|mut values| values.next()))
        .filter(|window| *window != x11rb::NONE);
    let Some(window) = active else {
        return ActiveWindow::default();
    };

    let class = conn
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 1024)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| window_class(&reply.value))
        .unwrap_or_default();

    let title = conn
        .get_property(
            false,
            window,
            atoms.net_wm_name,
            atoms.utf8_string,
            0,
            1024,
        )
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| String::from_utf8_lossy(&reply.value).trim().to_string())
        .filter(|title| !title.is_empty())
        .or_else(|| {
            conn.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 1024)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| String::from_utf8_lossy(&reply.value).trim().to_string())
        })
        .unwrap_or_default();

    let process = conn
        .get_property(false, window, atoms.pid, AtomEnum::CARDINAL, 0, 1)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().and_then(|mut values| values.next()))
        .and_then(process_name)
        .unwrap_or_default();

    let fullscreen = conn
        .get_property(false, window, atoms.wm_state, AtomEnum::ATOM, 0, 64)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(|mut values| values.any(|atom| atom == atoms.fullscreen)))
        .unwrap_or(false);

    ActiveWindow {
        class,
        title,
        fullscreen,
        process,
    }
}

/// Read the executable name for a pid. `comm` is limited to 15 characters but
/// is enough for the process names games and launchers use (cs2, steam, etc.).
fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let name = comm.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `WM_CLASS` holds two NUL-separated strings: the instance name and the
/// class name. Use the class when present and fall back to the instance.
fn window_class(value: &[u8]) -> String {
    let mut parts = value
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).trim().to_string());
    let first = parts.next();
    let second = parts.next();
    second.or(first).unwrap_or_default()
}

fn sleep(stop: &AtomicBool, millis: u64) {
    let mut waited = 0;
    while waited < millis && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(100));
        waited += 100;
    }
}

#[cfg(test)]
mod tests {
    use super::window_class;

    #[test]
    fn parses_wm_class_pairs() {
        assert_eq!(window_class(b"steam_app_123\0Steam\0"), "Steam");
        assert_eq!(window_class(b"only-one\0"), "only-one");
        assert_eq!(window_class(b""), "");
    }
}
