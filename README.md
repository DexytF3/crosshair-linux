# Crosshair Linux

<p align="center">
  <img src="assets/icon.png" width="96" height="96" alt="Crosshair Linux icon">
</p>

<p align="center">
  A minimal, native crosshair overlay for Linux — built with Rust and GTK4.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8a7fd6" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/platform-Linux-8a7fd6" alt="Platform: Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GTK4-8a7fd6" alt="Built with Rust and GTK4">
  <a href="https://dexytf3.github.io/crosshair-linux/"><img src="https://img.shields.io/badge/website-live-8a7fd6" alt="Website"></a>
</p>

![Crosshair Linux settings window](assets/screenshot.png)

Crosshair Linux draws a small, click-through crosshair on top of your games and
desktop. It stays out of the way: no Electron, no Chromium — just a native GTK4
app and a lightweight overlay backend.

There is a [website with a live preview and the full crosshair library](https://dexytf3.github.io/crosshair-linux/).

This project is a fork of [**Dilates Crosshair**](https://github.com/dilates/crosshair).
The original app is Electron-based; this fork is vibe-coded in Rust with GTK4 for
a much smaller memory and storage footprint, while keeping the settings UI simple:
preview, style, crosshair picker, display, position, FPS counter, and a few
general options.

## Features

- Built-in crosshair pack with 28 designs, plus your own SVG/PNG crosshairs
- Built-in designer to create, name, and save custom crosshairs
- Parametric shape controls: center gap, arm length, thickness, and center dot
- Size, color hue, rotation, outline, and opacity controls with a one-click **Reset**
- Per-game profiles matched by window class, title, or process name
- Auto-switch profiles when a game is focused, and auto-hide outside profiles or
  when the focused window is not fullscreen
- Center, custom offset, and follow-cursor positioning (follow on X11 and the
  GNOME extension)
- Multi-monitor support, including "show on all displays"
- Floating FPS counter with four corner presets and adjustable opacity
- X11/XWayland and wlr-layer-shell Wayland overlay backends
- Native GNOME Wayland overlay through a bundled GNOME Shell extension
- System tray icon and a rebindable global show/hide hotkey
- Cream, light, dark, and AMOLED palettes (cream is the default)
- Settings persist automatically; the overlay renders only when something changes

## Tested

- **Combat Master** on Steam — tested and working.

Working on games with anti-cheat is not tested. Use Crosshair Linux with
anti-cheat-protected games at your own risk.

## Install

### Requirements

- Linux with an X11 or Wayland session
- GTK 4.10 or newer at runtime
- Rust 1.85+ and the development headers listed below when the installer has to
  build from source
- For the native Wayland overlay: a compositor that supports `wlr-layer-shell`
  (Sway, Hyprland, KWin, and other compositors that implement it).
- On GNOME Wayland: GNOME Shell 45–51 and the bundled extension. Install it from
  **Settings → GNOME Wayland** or with `crosshair-linux --install-gnome-extension`,
  then log out and back in so GNOME scans it. Without the extension, GNOME uses
  XWayland instead.

Some games block overlays. Prefer borderless windowed mode if the overlay does
not appear.

### Quick install (single command)

Clone the repository, enter it, and run the installer:

```sh
git clone https://github.com/DexytF3/crosshair-linux.git && cd crosshair-linux && ./install.sh
```

### Step by step

```sh
git clone https://github.com/DexytF3/crosshair-linux.git
cd crosshair-linux
./install.sh
```

If no compiled binary exists, `install.sh` builds a release binary for you
(requires Rust and the build dependencies listed below).

The installer places everything under `~/.local`:

| File | Location |
| --- | --- |
| Binary | `~/.local/bin/crosshair-linux` |
| Application shortcut | `~/.local/share/applications/io.github.crosshairlinux.CrosshairLinux.desktop` |
| Icon | `~/.local/share/icons/hicolor/512x512/apps/io.github.crosshairlinux.CrosshairLinux.png` |

After installing, launch **Crosshair Linux** from your application menu, or run:

```sh
crosshair-linux
```

If `~/.local/bin` is not on your `PATH`, use the full path
(`~/.local/bin/crosshair-linux`) or add it to your shell profile.

### System-wide install

```sh
sudo PREFIX=/usr ./install.sh
```

### Uninstall

```sh
./install.sh --uninstall
```

This removes the binary, icon, and application shortcut. Your settings in
`~/.config/crosshair-linux` and custom crosshairs are left untouched. Use
`./install.sh --help` to see all options.

## Usage

- Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>X</kbd> to show or hide the crosshair (rebindable in Settings).
- Click the tray icon to open settings, middle-click to toggle.
- Closing the settings window hides it; the app keeps running in the background.

The same actions are available from the command line:

| Command | Description |
| --- | --- |
| `crosshair-linux --settings` | Open the settings window (default) |
| `crosshair-linux --toggle` | Show or hide the crosshair |
| `crosshair-linux --show` | Force the crosshair to be visible |
| `crosshair-linux --hide` | Force the crosshair to be hidden |
| `crosshair-linux --quit` | Exit the running instance |
| `crosshair-linux --install-gnome-extension` | Install the bundled GNOME Shell extension |
| `crosshair-linux --version` | Print the version |
| `crosshair-linux --help` | Show all options |

Crosshair Linux runs as a single instance per session, so these commands talk to
the app whether it is already running or not.

## Configuration

Settings live in:

```
~/.config/crosshair-linux/config.toml
```

Custom crosshairs (imported files and designer output) live in:

```
~/.local/share/crosshair-linux/crosshairs/
```

Use the **Import…** button in the Crosshair card to copy an SVG or PNG into your
collection, open the designer to build one from scratch, or tune the **Custom
shape** sliders for a generated four-arm crosshair. Everything is saved
automatically.

### Per-game profiles and auto-hide

Open **Games** in Settings, focus the game, and choose **Save current style as
profile**. A profile stores the current crosshair, position, and display choice,
and matches the focused window by any combination of:

- **Window class** — for example `cs2` or `steam_app_730`
- **Title** — a case-insensitive fragment of the window title
- **Process** — the executable name from `/proc/<pid>/comm`

Empty matchers are ignored. With **Switch profiles automatically** enabled, the
overlay switches to the matching profile while that window is focused. **Hide
outside profiles** keeps the crosshair hidden when no profile matches, and
**Hide when not fullscreen** hides it for desktop windows and menus. The
settings window itself is always exempt so you can tune the crosshair while the
overlay is visible. With **Switch profiles automatically** on, choose **Load** on
a profile to edit it; while it is loaded, style and position edits are mirrored
into that profile. The **Hide outside profiles** switch does nothing until at
least one profile exists, so the overlay is never hidden by an empty list.

Focus tracking uses `_NET_ACTIVE_WINDOW` on X11 and XWayland, and the GNOME
extension on GNOME Wayland. Other Wayland sessions can only see XWayland windows,
so auto-hide fails open (stays visible) when no focus information is available.

## Build from source

Build dependencies: Rust 1.85+, GTK 4.10 development headers, and the usual
X11/Wayland development packages.

<details>
<summary>Install build dependencies</summary>

**Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libwayland-dev libx11-dev libxrandr-dev
```

**Fedora**

```sh
sudo dnf install gcc pkgconf-pkg-config gtk4-devel wayland-devel libX11-devel libXrandr-devel
```

**Arch Linux**

```sh
sudo pacman -S --needed base-devel gtk4 wayland libx11 libxrandr
```

</details>

Then build and run:

```sh
cargo build --release
./target/release/crosshair-linux --settings
```

## How it works

- **Overlay** — a transparent, always-on-top, click-through surface. On
  compositors that support `zwlr_layer_shell_v1` it uses the native Wayland
  path. On GNOME Wayland the bundled extension draws the rendered crosshair in
  GNOME Shell's top chrome, above fullscreen windows. Elsewhere it creates an
  override-redirect ARGB window through X11/XWayland.
- **Rendering** — crosshairs are rasterized with `tiny-skia` + `resvg` into a
  shared-memory buffer. Nothing redraws until the style, position, or display
  layout changes.
- **FPS counter** — a small pill in the corner of the selected display. On
  Wayland it follows `wl_surface.frame` callbacks; on X11 it samples the Present
  extension's display clock. The refresh rate is read from the output mode.
  XWayland's Present clock ticks near 60 Hz whatever the mode, so there the
  counter shows the display refresh rate instead of a false measurement. It
  measures display/compositor frames, not the frame rate inside a game.
- **Hotkeys** — X11 uses passive key grabs; Wayland uses the desktop's
  `GlobalShortcuts` portal.
- **Settings** — changes are debounced and saved atomically to TOML.

You can force a backend when needed:

```sh
CROSSHAIR_BACKEND=x11 crosshair-linux
CROSSHAIR_BACKEND=wayland crosshair-linux
CROSSHAIR_BACKEND=gnome crosshair-linux
```

### GNOME extension

The extension lives in
`data/gnome-extension/crosshair-linux@dexytf3.github.io`. It exports a small
session-bus service; the app renders the crosshair to a PNG and the extension
shows it as a non-reactive actor in GNOME Shell's top chrome. The same service
reports the focused window for profiles and auto-hide, and powers Follow cursor
by tracking the Shell pointer. There is no extra daemon and the overlay still
only repaints when a setting changes.

To remove it, disable **Crosshair Linux Overlay** in the Extensions app and delete
`~/.local/share/gnome-shell/extensions/crosshair-linux@dexytf3.github.io`.

## Contributors

- **Dexytf3** — creator and maintainer
- **[opencode](https://opencode.ai)** — AI coding assistant used to build and refine the app

## Attribution

- Inspired by [**Dilates Crosshair**](https://github.com/dilates/crosshair) (Electron original)
- Fork maintained by **Dexytf3** — <https://github.com/DexytF3>
- Licensed under the MIT License. See [LICENSE](LICENSE).

Enjoy the app. Made with Love.
