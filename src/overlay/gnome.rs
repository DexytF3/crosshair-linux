//! Native GNOME Wayland overlay through the bundled GNOME Shell extension.
//!
//! GNOME does not support `wlr-layer-shell`, so the app renders the crosshair
//! to a PNG and hands it to the Shell extension over D-Bus. The extension shows
//! it as a click-through actor above fullscreen windows.

use crate::gnome::GnomeClient;
use crate::model::{DisplayInfo, Position, PositionMode};
use crate::overlay::OverlaySpec;
use crate::render::{self, RenderOptions, Source};

pub fn available() -> bool {
    crate::gnome::available()
}

pub fn list_displays() -> Result<Vec<DisplayInfo>, String> {
    crate::gnome::monitors()
}

#[derive(Clone)]
pub struct GnomeOverlay {
    client: GnomeClient,
}

impl GnomeOverlay {
    pub fn connect() -> Result<Self, String> {
        let client = GnomeClient::connect()?;
        if !client.is_available() {
            return Err("GNOME Shell extension is not running".to_string());
        }
        Ok(Self { client })
    }

    pub fn update(&self, spec: &OverlaySpec, visible: bool) -> Result<(), String> {
        if !visible {
            return self.client.set_visible(false);
        }
        let style = &spec.style;
        let size = style.clamped_size();
        // Render at 2x so the Shell can scale the icon on HiDPI displays.
        let render_size = (size * 2).clamp(32, 512);
        let pixmap = render::render(
            &Source::from_style(style),
            &RenderOptions::from_style(style, render_size),
        );
        let png = pixmap
            .encode_png()
            .map_err(|err| format!("encode crosshair PNG: {err}"))?;
        let (mode, x, y) = crosshair_placement(&spec.position, size);
        self.client.set_crosshair(
            png.as_slice(),
            x,
            y,
            size,
            mode,
            spec.position.display.as_deref().unwrap_or(""),
            spec.show_all,
        )?;
        self.client.set_visible(true)
    }

    pub fn clear(&self) -> Result<(), String> {
        self.client.clear()
    }
}

fn crosshair_placement(position: &Position, size: u32) -> (&'static str, i32, i32) {
    match position.mode {
        PositionMode::Pixel => ("pixel", position.x - size as i32 / 2, position.y - size as i32 / 2),
        PositionMode::Follow => ("follow", position.x, position.y),
        PositionMode::Center => ("center", position.x, position.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PositionMode;

    #[test]
    fn follow_mode_is_sent_to_the_extension() {
        let position = Position {
            mode: PositionMode::Follow,
            x: 12,
            y: -8,
            display: None,
        };
        assert_eq!(
            crosshair_placement(&position, 64),
            ("follow", 12, -8)
        );
    }
}
