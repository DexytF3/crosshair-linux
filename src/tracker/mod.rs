//! Focused-window tracking for per-game profiles and auto-hide.
//!
//! Two sources are supported:
//!
//! * The bundled GNOME Shell extension reports the focused window (including
//!   native Wayland clients) over D-Bus.
//! * On X11 and XWayland, `_NET_ACTIVE_WINDOW` plus `WM_CLASS`, `_NET_WM_NAME`
//!   and `_NET_WM_STATE_FULLSCREEN` provide the same information.
//!
//! The tracker runs on its own thread at 2 Hz and only forwards changes, so it
//! never causes overlay redraws when nothing changes.

mod gnome;
mod x11;

use crate::model::ActiveWindow;
use async_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub struct TrackerHandle {
    pub source: &'static str,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl TrackerHandle {
    fn new(source: &'static str, stop: Arc<AtomicBool>, thread: JoinHandle<()>) -> Self {
        Self {
            source,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for TrackerHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Start focus tracking if a usable source exists.
pub fn spawn(tx: Sender<ActiveWindow>) -> Option<TrackerHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    if crate::gnome::available() {
        let thread = gnome::spawn(tx, stop.clone())?;
        return Some(TrackerHandle::new("GNOME Shell extension", stop, thread));
    }
    if x11::available() {
        let thread = x11::spawn(tx, stop.clone())?;
        return Some(TrackerHandle::new("X11 / XWayland", stop, thread));
    }
    None
}
