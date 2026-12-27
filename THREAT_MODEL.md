# Threat Model — Crosshair Linux

| | |
|---|---|
| **Status** | Living document; reviewed at commit `11bdd4f` |
| **Applies to** | `crosshair-linux` 0.1.0 (`io.github.crosshairlinux.CrosshairLinux`) |
| **Last reviewed** | 2026-12-12 |
| **Hardening applied** | H1 (external SVG references) and H2 (bounded reads) |
| **Reviewer** | Security audit of the current `main` tree |

This document describes what the application protects, who can influence it, where
trust changes hands, and which risks are accepted. It is deliberately about this
program, not about generic Linux desktop security.

---

## 1. System summary

Crosshair Linux is a single-user desktop overlay. It draws a click-through
crosshair and an optional FPS pill above other windows, provides a GTK4 settings
window, a StatusNotifier tray icon, and one global show/hide shortcut.

- **Language / runtime:** Rust 2024, GTK4, wlroots layer-shell (Wayland), X11/XWayland.
- **Process model:** one user process. Work is split across threads (GTK main
  loop, overlay, FPS sampler, hotkey listener); there is no helper daemon,
  child process, setuid binary, or privileged service.
- **Network:** no HTTP/TLS client dependency and no network code. The only IPC is
  the user's session D-Bus (tray, portal, GApplication remote invocation) and the
  display server socket.
- **Persistence:** `~/.config/crosshair-linux/config.toml` and
  `~/.local/share/crosshair-linux/crosshairs/` (SVG/PNG images plus TOML sidecars).
- **Install:** `install.sh` copies a locally built binary into `~/.local` (or a
  chosen prefix), adds a desktop entry and icon. It does not run the binary as
  root and has no post-install hooks.

### Data flow

```text
              ┌──────────────────────── user session ───────────────────────┐
              │                                                             │
  user ──────►│ GTK settings ──► Controller ──► config.toml (atomic write)   │
              │        │              │                                     │
              │        │              ├──► overlay thread ──► X11 / Wayland  │
              │        │              ├──► FPS thread ──────► compositor    │
              │        │              ├──► hotkey listener ◄─ X11 grab /     │
              │        │              │                    GlobalShortcuts   │
              │        │              └──► tray icon ◄────► session D-Bus   │
              │        │                                                    │
  file ──────►│ Import dialog ──► resvg / tiny-skia ──► crosshairs/        │
              │                                                             │
              └─────────────────────────────────────────────────────────────┘
```

---

## 2. Assumptions and deployment context

The ratings below assume the normal deployment:

1. The app runs as the logged-in user, with that user's full authority, and has
   no setuid bit, capabilities, or elevated service.
2. The home directory, `$XDG_RUNTIME_DIR`, and the session bus are private to
   that user, as on a standard Linux desktop.
3. The desktop compositor enforces screen locking and Wayland client isolation.
4. An X11 session is assumed **not** to isolate clients from each other; that is
   an X11 property, not a defect in this app.
5. The user builds and installs from a checkout they trust. `install.sh` copies
   whatever binary is in `target/release`; it does not verify provenance.
6. The app is not a security boundary for the desktop. It is a cosmetic overlay
   running with the same authority as any other program the user starts.

If any assumption is false (shared home directory, untrusted build tree, app
launched by a privileged wrapper, multi-user X11 display), re-evaluate the
corresponding rows in §5.

---

## 3. Assets

| Asset | Why it matters | Who can reach it |
|---|---|---|
| User session / desktop | The app draws above other windows and can be controlled remotely within the session | User, same-session processes |
| Visual integrity of the overlay | The crosshair must remain click-through and must not become an input capture or spoofing surface | App process, display server |
| User files read during rendering | Imported SVG can cause reads of local paths; only image/SVG content is rendered | User-selected files, referenced local paths |
| Configuration and crosshair collection | Settings, custom images, designer output | User, session peers, synced dotfiles |
| Availability of the app | A crash or OOM loses the overlay and settings session | Untrusted imported files |
| Build / release integrity | Users run the binary produced from this source and lockfile | Maintainer, crates.io, local build environment |
| User privacy | Overlay content is visible to screen capture and streaming | User's capture/streaming setup |

The app does **not** hold credentials, keys, tokens, or personal data databases,
and it never reads screen contents or input text.

---

## 4. Actors and trust levels

| Actor | Authority | Trust |
|---|---|---|
| Local user | Full control of the session; can edit config, import files, kill the app | Trusted owner |
| Other processes in the same session | Same user authority; can already control the desktop, send D-Bus messages, and (on X11) synthesize input | Same authority; not a boundary |
| Other local OS users | Normally excluded by home permissions, session-bus socket permissions, and display-server authentication | Untrusted, isolated |
| Sandboxed applications | Wayland clients are isolated; an X11-capable sandbox shares the X11 display | Limited; X11 grants broad access |
| Imported crosshair files / downloaded packs | Attacker-influenced content parsed by the app | Untrusted content |
| `config.toml` from dotfiles/sync | Can select arbitrary local paths and crosshair sources | User-controlled content, but potentially synced from elsewhere |
| Dependency authors / registries | Supply code and build inputs | Trusted via lockfile, but a supply-chain surface |
| Remote network attacker | No network listener or client in the app | Not applicable |

---

## 5. Threats

Risk levels describe the realistic impact on the **user's own account**, because
no higher-privilege principal is involved. "Accepted" means the behavior follows
from the user's existing authority and is not treated as a vulnerability.

### T1 — External references in imported SVG cause local file reads

**Boundary:** untrusted SVG file → app process.
**Path:** `import_files` (`src/ui/gallery.rs`) accepts `.svg`; `render_svg`
(`src/render.rs`) parses it with `resvg::usvg::Options::default()`. The default
usvg string resolver performs `std::fs::read` on the `href` of an `<image>`
element, accepting absolute paths and paths relative to the process working
directory. A bounded probe confirmed that an SVG importing an absolute local SVG
path renders that file; embedded raster decoding is disabled by the build
features, but nested SVG is still read and rendered.
**Impact:** the app reads local files chosen by the SVG author. Non-image
content is discarded; image/SVG content can be drawn on the overlay. A special
file such as `/dev/zero` is read without a size limit and can exhaust memory,
crashing the app. There is no network or write channel, so this is not file
exfiltration.
**Likelihood:** low — requires the user to import a malicious SVG.
**Risk:** **Low** (self-inflicted availability/confidentiality-to-screen only).
**Treatment:** **Mitigated** — external `href` references are now ignored
(`svg_options` in `src/render.rs`) and file reads are bounded (H2). Data-URI
nested SVG remains supported and is bounded by the input limit.

### T2 — Parser and resource exhaustion from untrusted files

**Boundary:** untrusted image file → app process.
**Path:** `render::load_source` reads the entire file (`read_to_string` /
`fs::read`) before parsing. PNG decoding is capped by the `png` crate's default
64 MiB output limit; SVG complexity is otherwise unbounded. Importing a
non-regular file (for example a FIFO named `foo.png`) can block the GTK callback
thread; a very large regular file can exhaust memory.
**Impact:** UI freeze or app crash; no persistence and no other process affected.
**Likelihood:** low; requires choosing such a file.
**Risk:** **Low**.
**Treatment:** **Mitigated** — `read_limited` rejects non-regular files and
anything over 8 MiB before parsing (H2). Parser CPU cost for an in-limit SVG is
still proportional to its content.

### T3 — Same-session control through D-Bus and command line

**Boundary:** same-session process → app actions.
**Path:** GApplication remote invocation (`--toggle`, `--show`, `--hide`,
`--quit`, `--settings`) and the StatusNotifier tray methods both reach
`Controller::handle_action`.
**Impact:** another process owned by the same user can show, hide, or quit the
overlay. That process can already kill the app, inject input, or draw its own
windows, so no authority is crossed.
**Risk:** **Accepted / Informational.**

### T4 — X11 synthetic input and lack of client isolation

**Boundary:** another X11 client → hotkey listener / overlay.
**Path:** the X11 backend uses `XGrabKey` on the root window and an
override-redirect ARGB window; XTEST or synthetic key events can trigger the
shortcut, and other X11 clients can observe window contents. This is inherent to
X11, and the Wayland backend avoids it.
**Impact:** toggling the overlay or observing it within the same X11 session.
**Risk:** **Accepted** for X11 sessions; document it rather than claim isolation.

### T5 — Overlay spoofing / user confusion

**Boundary:** any process able to draw on the display → user's perception.
**Path:** the app draws a small click-through crosshair and FPS pill. A malicious
process could draw a similar always-on-top surface, or abuse the app's ability to
display an imported image. The app does not authenticate other windows.
**Impact:** cosmetic confusion; no input capture (both backends use empty input
regions and no keyboard interactivity).
**Risk:** **Accepted / out of scope.**

### T6 — Installer path and environment handling

**Boundary:** caller-controlled environment → files written by `install.sh`.
**Path:** `PREFIX`, `BINDIR`, `APPDIR`, and `ICONDIR` are interpolated into
destination paths and into the desktop entry's unquoted `Exec=`/`TryExec=` lines.
Running the script as root with attacker-chosen values could write outside the
intended prefix or create a desktop entry that launches a different command.
`--uninstall` removes paths derived the same way.
**Impact:** file placement or shortcut manipulation; requires invoking the
installer with those values. Normal use (the user running their own installer
with default paths) is unaffected.
**Likelihood:** low; the caller already controls the shell and the build tree.
**Risk:** **Low**.
**Treatment:** H4.

### T7 — Supply-chain and release integrity

**Boundary:** dependency/build input → binary the user runs.
**Path:** `Cargo.lock` pins versions; there is no CI audit, signed release, or
checksum published for prebuilt binaries. `install.sh` trusts the existing
`target/release` binary. OSV reports no known vulnerabilities in the current
graph, but `ksni 0.3.7` pulls the now-unmaintained `zbus_names 4.3.1` and
`zvariant 5.9.2` (RUSTSEC-2026-0370/0371/0372, informational, no fixed
vulnerability).
**Impact:** a compromised dependency or tampered build tree can execute with the
user's authority at build/run time. This is the normal Rust supply-chain surface,
not an app-specific flaw.
**Risk:** **Low / Informational.**
**Treatment:** H5.

### T8 — Symlink handling in the crosshair collection

**Boundary:** pre-existing links in the user's data directory → app writes.
**Path:** `save_design` writes `slug.svg` and then `slug.toml` without checking
for a pre-existing symlink at the sidecar path; `import_files` copies to a path
whose uniqueness check follows symlinks. An attacker able to place links in the
user's crosshair folder could redirect a later save/import.
**Impact:** overwriting another file the user can write, with limited control of
the content (the app's own SVG/TOML output). Same-account precondition.
**Risk:** **Informational** (hardening / defense in depth).
**Treatment:** H3.

### T9 — Screen capture, streaming, and game-policy exposure

**Boundary:** app output → user's capture/streaming audience and game software.
**Path:** the overlay and FPS pill are ordinary display surfaces; they appear in
screen recordings, screenshots, and streams. Some games/anti-cheat systems may
treat overlays as prohibited.
**Impact:** visible overlay in captured content; possible account or ToS action
in a game. Controlled by the user's settings and capture setup.
**Risk:** **Informational / user responsibility.**

### T10 — Privilege escalation

There is no setuid component, privileged helper, updater, plugin loader, or
remote service. The system-wide install path only uses `sudo`/root to copy files
and write a desktop entry; the application itself always runs as the invoking
user. No privilege boundary is crossed by the app at runtime.

---

## 6. Existing controls

| Control | Where |
|---|---|
| Overlay never accepts pointer or keyboard input | Empty X11 input shape (`src/overlay/x11.rs`); empty wl_region and `KeyboardInteractivity::None` (`src/overlay/wayland.rs`, `src/overlay/fps.rs`) |
| No network client or listener | `Cargo.toml` / `Cargo.lock`; no HTTP/TLS crates |
| No child processes or shell execution | no `Command`/`exec` on user data |
| Only SVG/PNG accepted for import; extension checked | `src/ui/gallery.rs` |
| External `<image href>` paths in SVG are ignored; data URIs remain | `svg_options` in `src/render.rs` |
| Imported files must be regular files and at most 8 MiB | `read_limited` in `src/render.rs` |
| Designer output is generated from numeric fields and clamped ranges | `src/model.rs` |
| Destination names are slugified; no `..` or separators survive | `src/ui/gallery.rs` |
| Config written to a temp file and renamed; directories created per-user | `src/config.rs` |
| Crosshair size, opacity, FPS opacity clamped before rendering | `src/model.rs` |
| PNG output buffer limited to 64 MiB by the `png` decoder | `png` 0.18.1 default limits |
| Wayland surfaces use the compositor's layer-shell and do not take keyboard focus | `src/overlay/wayland.rs` |
| Session-only D-Bus/tray/portal integration; no system bus | `src/tray.rs`, `src/hotkeys.rs`, `src/main.rs` |

---

## 7. Recommended hardening

These are defense-in-depth changes, not confirmed vulnerabilities. H1–H7 are
implemented, except the release-checksum part of H5, which applies when the
first release binary is published.

- **H1 — Deny external image references in SVG parsing. ✅ Implemented.** In
  `render_svg`, a custom `usvg::Options` replaces the string resolver with one
  that returns `None` (`svg_options` in `src/render.rs`). Data URIs remain
  bounded by the input file size. Regression tests cover an absolute local
  reference (renders empty) and inline SVG content (still renders).
- **H2 — Bound file reads before parsing. ✅ Implemented.** `read_limited`
  rejects non-regular files (FIFO, device, socket), refuses anything over
  8 MiB, and reads through `take(limit + 1)`. Tests cover `/dev/null`, an
  oversized regular file, and a file exactly at the limit.
- **H3 — Avoid following links on writes. ✅ Implemented.** Designer saves,
  imports, and the config temp file are created with
  `OpenOptions::new().create_new(true)`, so a pre-planted symlink is refused
  instead of followed (`write_new` in `src/ui/gallery.rs`, with a regression
  test). This closes the same-account link-redirection case in T8.
- **H4 — Make the installer path handling strict. ✅ Implemented.**
  `install.sh` requires `PREFIX`/`BINDIR`/`APPDIR`/`ICONDIR` to be absolute
  paths without `..` components, refuses `/`, escapes `$BIN_DEST` for the
  desktop entry and quotes `Exec=`, and applies the same validation to
  `--uninstall` before any `rm`.
- **H5 — Add dependency and release checks. ✅ Implemented (CI/audit/updates);
  release checksum pending.** CI (`.github/workflows/ci.yml`) runs
  `cargo test --locked` and `cargo build --release --locked` on every push and
  pull request; a scheduled workflow (`.github/workflows/audit.yml`) runs
  `cargo audit` weekly; Dependabot proposes Cargo and Actions updates weekly.
  Publishing a SHA-256 checksum with any release artifact still applies when
  the first release binary is published. Track `ksni` for a release that uses
  zbus 6; the current advisories are unmaintained-crate warnings with no known
  exploit.
- **H6 — Document X11 authority. ✅ Implemented.** The README (How it works →
  Hotkeys) and §8 above state that any process with access to an X11 display
  can synthesize input and observe windows, so the global hotkey and overlay
  are not isolated on X11. Wayland's portal/layer-shell path is the isolated
  configuration.
- **H7 — Prefer `OwnedFd::try_clone` over raw `dup`. ✅ Implemented.** The
  three `unsafe` `libc::dup` helpers are gone; callers use the safe
  `AsFd::try_clone_to_owned`. `glib::ffi::g_source_remove` in
  `src/app/controller.rs` and `src/ui/window.rs` is deliberate; keep the
  comment and consider a small safe wrapper with tests.

All items above are implemented; re-open on the triggers in §9.

---

## 8. Accepted risks and out of scope

- **Same-account processes are trusted.** They can already read the config,
  replace the binary, send session D-Bus messages, and control the display. The
  app does not attempt to authenticate them.
- **X11 client isolation is absent.** This is a property of X11 and applies to
  every X11 application, including the hotkey grab and override-redirect window.
- **The overlay is cosmetic, not a security control.** It must not be used to
  display secrets or as an input surface.
- **Screen capture/streaming visibility** is controlled by the user's compositor
  and capture tools.
- **Game/anti-cheat policy** is outside the software's threat model.
- **No binary provenance for local builds.** Users who need authenticity should
  build from a trusted checkout and verify the resulting hash.
- **Physical access and a compromised desktop session** are out of scope.

---

## 9. Review triggers

Re-open this model when any of the following changes:

- import/parsing code, `resvg`/`usvg`/`tiny-skia`, or accepted file types;
- config schema, path handling, or the custom-crosshair directory;
- hotkey backend, tray/D-Bus surface, or single-instance command line;
- `install.sh` (paths, privileges, desktop entry) or any packaging/updater work;
- dependencies that add network, crypto, privilege, or a new IPC peer;
- support for multiple users, a system service, plugins, or remote content.

---

## Appendix — Audit notes (commit `11bdd4f`)

- Tree was clean; `main` == `origin/main` == `11bdd4f`; no separate feature
  branch existed at review time, so "review this branch against `main`" reduced
  to reviewing the current tree and the `4629801..11bdd4f` change set (settings
  redesign, FPS monitor, new overlay threads). The new `unsafe` blocks are fd
  duplication; the new surfaces are click-through.
- `cargo test` passes (13 unit tests) and the release build was verified earlier.
- A temporary integration test (removed afterward) confirmed that an imported
  SVG referencing an absolute local SVG path is read and rendered with the
  default `usvg` options. This is the evidence for T1; H1/H2 now prevent it and
  permanent regression tests live in `src/render.rs`.
- OSV query over all 189 locked crates returned only the three informational
  unmaintained-crate advisories listed in T7; no known exploitable advisory.
- No confirmed vulnerability crossing a real trust boundary was found. The
  findings in §5 are hardening items and accepted same-account behaviors.
