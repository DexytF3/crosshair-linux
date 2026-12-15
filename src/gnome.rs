//! Bridge to the bundled GNOME Shell extension.
//!
//! The extension lives in `data/gnome-extension/` and exposes a small session
//! bus service. It draws the crosshair in GNOME Shell's top chrome (above
//! fullscreen Wayland windows) and reports the focused window. This module is
//! the client side: availability checks, focus and monitor queries, crosshair
//! updates, and one-click installation into the user's extension directory.

use crate::model::{ActiveWindow, DisplayInfo};
use gtk4::gio;
use glib::variant::ToVariant;

pub const BUS_NAME: &str = "io.github.dexytf3.CrosshairLinux";
pub const OBJECT_PATH: &str = "/io/github/dexytf3/CrosshairLinux";
pub const INTERFACE: &str = "io.github.dexytf3.CrosshairLinux";
pub const EXTENSION_UUID: &str = "crosshair-linux@dexytf3.github.io";

const EXTENSION_JS: &str = include_str!(
    "../data/gnome-extension/crosshair-linux@dexytf3.github.io/extension.js"
);
const METADATA_JSON: &str = include_str!(
    "../data/gnome-extension/crosshair-linux@dexytf3.github.io/metadata.json"
);

pub fn is_gnome_session() -> bool {
    ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .any(|value| value.to_lowercase().contains("gnome"))
}

pub fn extension_dir() -> std::path::PathBuf {
    glib::user_data_dir()
        .join("gnome-shell")
        .join("extensions")
        .join(EXTENSION_UUID)
}

#[derive(Clone)]
pub struct GnomeClient {
    conn: gio::DBusConnection,
}

impl GnomeClient {
    pub fn connect() -> Result<Self, String> {
        let conn = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>)
            .map_err(|err| format!("connect to the session bus: {err}"))?;
        Ok(Self { conn })
    }

    pub fn is_available(&self) -> bool {
        let params = (BUS_NAME,).to_variant();
        let reply_type = glib::VariantTy::new("(b)").ok();
        self.conn
            .call_sync(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                Some(&params),
                reply_type,
                gio::DBusCallFlags::NONE,
                400,
                None::<&gio::Cancellable>,
            )
            .ok()
            .and_then(|reply| reply.child_value(0).get::<bool>())
            .unwrap_or(false)
    }

    fn call(
        &self,
        method: &str,
        params: Option<&glib::Variant>,
        reply_type: Option<&str>,
    ) -> Result<glib::Variant, String> {
        let reply_ty = reply_type.and_then(|ty| glib::VariantTy::new(ty).ok());
        self.conn
            .call_sync(
                Some(BUS_NAME),
                OBJECT_PATH,
                INTERFACE,
                method,
                params,
                reply_ty,
                gio::DBusCallFlags::NONE,
                1200,
                None::<&gio::Cancellable>,
            )
            .map_err(|err| format!("GNOME extension call {method}: {err}"))
    }

    pub fn focus(&self) -> Result<ActiveWindow, String> {
        let reply = self.call("GetFocus", None, Some("(ssbs)"))?;
        let (class, title, fullscreen, process) = reply
            .get::<(String, String, bool, String)>()
            .ok_or_else(|| "GNOME extension returned an invalid focus reply".to_string())?;
        Ok(ActiveWindow {
            class,
            title,
            fullscreen,
            process,
        })
    }

    pub fn monitors(&self) -> Result<Vec<DisplayInfo>, String> {
        let reply = self.call("ListMonitors", None, Some("(a(ssiiiidb))"))?;
        type RawMonitor = (String, String, i32, i32, i32, i32, f64, bool);
        let list = reply
            .child_value(0)
            .get::<Vec<RawMonitor>>()
            .ok_or_else(|| "GNOME extension returned an invalid monitor list".to_string())?;
        let mut displays: Vec<DisplayInfo> = list
            .into_iter()
            .map(
                |(name, id, x, y, width, height, scale, primary)| DisplayInfo {
                    id,
                    name,
                    x,
                    y,
                    width: width.max(0) as u32,
                    height: height.max(0) as u32,
                    primary,
                    scale: scale.round().max(1.0) as i32,
                    refresh_hz: 0.0,
                },
            )
            .collect();
        if !displays.iter().any(|display| display.primary) {
            if let Some(first) = displays.first_mut() {
                first.primary = true;
            }
        }
        Ok(displays)
    }

    /// Ask the running extension whether it can track the Shell pointer for
    /// Follow cursor. Older extension builds simply do not answer this method,
    /// which keeps Follow disabled until the user logs in and GNOME loads the
    /// updated extension.
    pub fn supports_follow(&self) -> bool {
        self.call("GetCapabilities", None, Some("(as)"))
            .ok()
            .and_then(|reply| reply.child_value(0).get::<Vec<String>>())
            .map(|capabilities| capabilities.iter().any(|item| item == "follow"))
            .unwrap_or(false)
    }

    pub fn set_crosshair(
        &self,
        png: &[u8],
        x: i32,
        y: i32,
        size: u32,
        mode: &str,
        display: &str,
        all_displays: bool,
    ) -> Result<(), String> {
        let params = (png, x, y, size as i32, mode, display, all_displays).to_variant();
        self.call("SetCrosshair", Some(&params), None).map(|_| ())
    }

    pub fn set_visible(&self, visible: bool) -> Result<(), String> {
        let params = (visible,).to_variant();
        self.call("SetVisible", Some(&params), None).map(|_| ())
    }

    pub fn clear(&self) -> Result<(), String> {
        self.call("Clear", None, None).map(|_| ())
    }
}

pub fn available() -> bool {
    GnomeClient::connect()
        .map(|client| client.is_available())
        .unwrap_or(false)
}

pub fn supports_follow() -> bool {
    GnomeClient::connect()
        .map(|client| client.supports_follow())
        .unwrap_or(false)
}

pub fn monitors() -> Result<Vec<DisplayInfo>, String> {
    GnomeClient::connect()?.monitors()
}

/// Install or update the bundled extension in the user's GNOME Shell
/// extension directory and try to enable it. GNOME Shell only rescans
/// extensions when it starts, so a fresh install may require logging out and
/// back in (or restarting the shell on X11).
pub fn install_extension() -> Result<String, String> {
    let dir = extension_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("create {}: {err}", dir.display()))?;
    std::fs::write(dir.join("extension.js"), EXTENSION_JS)
        .map_err(|err| format!("write extension.js: {err}"))?;
    std::fs::write(dir.join("metadata.json"), METADATA_JSON)
        .map_err(|err| format!("write metadata.json: {err}"))?;

    let enabled = std::process::Command::new("gnome-extensions")
        .args(["enable", EXTENSION_UUID])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);

    if enabled {
        Ok(format!(
            "Installed {} and enabled it. Log out and back in if GNOME does not pick it up right away.",
            dir.display()
        ))
    } else {
        Ok(format!(
            "Installed {} to {}. Enable it from Extensions (or run `gnome-extensions enable {}`) after GNOME rescans extensions.",
            EXTENSION_UUID,
            dir.display(),
            EXTENSION_UUID
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_extension_metadata_matches_uuid() {
        assert!(METADATA_JSON.contains(EXTENSION_UUID));
        assert!(EXTENSION_JS.contains(BUS_NAME));
        assert!(EXTENSION_JS.contains(INTERFACE));
        assert!(EXTENSION_JS.contains("GetCapabilities"));
    }
}
