#!/usr/bin/env bash
#
# Crosshair Linux — installer
#
#   ./install.sh                Install for the current user (~/.local)
#   sudo PREFIX=/usr ./install.sh   Install system-wide
#   ./install.sh --uninstall    Remove the installed files
#   ./install.sh --help         Show this help
#
# The installer uses the compiled binary (or builds one), the icon (when
# present), and an app shortcut. It never touches your existing settings.
#
set -euo pipefail

APP_NAME="Crosshair Linux"
BIN_NAME="crosshair-linux"
APP_ID="io.github.crosshairlinux.CrosshairLinux"
ICON_NAME="$APP_ID"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="${BINDIR:-$PREFIX/bin}"
APPS_DIR="${APPDIR:-$PREFIX/share/applications}"
ICON_ROOT="${ICONDIR:-$PREFIX/share/icons/hicolor}"
ICON_PNG_DIR="$ICON_ROOT/512x512/apps"
ICON_SVG_DIR="$ICON_ROOT/scalable/apps"

BIN_DEST="$BIN_DIR/$BIN_NAME"
DESKTOP_DEST="$APPS_DIR/$APP_ID.desktop"
LEGACY_DESKTOP="$APPS_DIR/$BIN_NAME.desktop"
ICON_PNG_DEST="$ICON_PNG_DIR/$ICON_NAME.png"
ICON_SVG_DEST="$ICON_SVG_DIR/$ICON_NAME.svg"
LEGACY_ICON_PNG="$ICON_PNG_DIR/$BIN_NAME.png"
LEGACY_ICON_SVG="$ICON_SVG_DIR/$BIN_NAME.svg"

BOLD=$'\033[1m'; GREEN=$'\033[32m'; YELLOW=$'\033[33m'; RED=$'\033[31m'; BLUE=$'\033[34m'; RESET=$'\033[0m'
info() { echo "${BLUE}::${RESET} $*"; }
ok()   { echo "${GREEN}✓${RESET} $*"; }
warn() { echo "${YELLOW}!${RESET} $*"; }
fail() { echo "${RED}✗${RESET} $*" >&2; exit 1; }

validate_paths() {
    local dir
    for dir in "$PREFIX" "$BIN_DIR" "$APPS_DIR" "$ICON_ROOT"; do
        case "$dir" in
            /*) ;;
            *) fail "Install paths must be absolute, got: $dir" ;;
        esac
        case "/$dir/" in
            */../*) fail "Install paths must not contain '..', got: $dir" ;;
        esac
        [ "$dir" != "/" ] || fail "Refusing to use / as an install path."
    done
}

desktop_escape() {
    # Escape a path for a desktop entry: \, " and % are special there.
    local escaped
    escaped=$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/%/%%/g')
    printf '%s' "$escaped"
}

usage() {
    sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'
    exit 0
}

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
    fi
    if [ -d "$ICON_ROOT" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$ICON_ROOT" >/dev/null 2>&1 || true
    fi
}

uninstall() {
    validate_paths
    info "Removing $APP_NAME"
    rm -f "$BIN_DEST" "$DESKTOP_DEST" "$LEGACY_DESKTOP" \
          "$ICON_PNG_DEST" "$ICON_SVG_DEST" "$LEGACY_ICON_PNG" "$LEGACY_ICON_SVG"
    refresh_caches
    ok "Removed the binary, icon, and application shortcut."
    echo "Your settings in ~/.config/crosshair-linux were left untouched."
}

case "${1:-}" in
    -h|--help) usage ;;
    --uninstall) uninstall; exit 0 ;;
    "") ;;
    *) fail "Unknown option: $1 (try --help)" ;;
esac

validate_paths

echo
echo "${BOLD}  ┼  ${APP_NAME} installer${RESET}"
echo

# --- Build (or reuse a release build when cargo is unavailable) ----------
BIN_SRC="${CARGO_TARGET_DIR:-$SCRIPT_DIR/target}/release/$BIN_NAME"
if command -v cargo >/dev/null 2>&1; then
    info "Building a release binary…"
    (cd "$SCRIPT_DIR" && cargo build --release --locked)
    [ -x "$BIN_SRC" ] || fail "Build finished but $BIN_SRC was not created."
    ok "Build complete"
elif [ -x "$BIN_SRC" ]; then
    warn "cargo not found, using the existing release build"
else
    fail "cargo is not installed and no release binary was found. Build the app first: cargo build --release --locked"
fi

# --- Install the binary -----------------------------------------------------
mkdir -p "$BIN_DIR"
rm -f "$BIN_DEST"
install -m 755 "$BIN_SRC" "$BIN_DEST"
ok "Binary installed to $BIN_DEST"

# --- Icon (only when the asset exists) -------------------------------------
if [ -f "$SCRIPT_DIR/assets/icon.png" ]; then
    mkdir -p "$ICON_PNG_DIR"
    install -m 644 "$SCRIPT_DIR/assets/icon.png" "$ICON_PNG_DEST"
    ok "Icon installed"
elif [ -f "$SCRIPT_DIR/assets/icon.svg" ]; then
    mkdir -p "$ICON_SVG_DIR"
    install -m 644 "$SCRIPT_DIR/assets/icon.svg" "$ICON_SVG_DEST"
    ok "Vector icon installed"
else
    warn "No app icon found in assets/ — the shortcut will use a generic icon"
fi

# Drop files from older installs so only one desktop entry/icon remains.
rm -f "$LEGACY_DESKTOP" "$LEGACY_ICON_PNG" "$LEGACY_ICON_SVG"

# --- Application menu shortcut ---------------------------------------------
mkdir -p "$APPS_DIR"
DESKTOP_TMP="$(mktemp "$APPS_DIR/.$APP_ID.desktop.XXXXXX")"
trap 'rm -f "$DESKTOP_TMP"' EXIT
cat > "$DESKTOP_TMP" <<EOF
[Desktop Entry]
Type=Application
Name=$APP_NAME
GenericName=Crosshair Overlay
Comment=Minimal crosshair overlay for Linux
Exec="$(desktop_escape "$BIN_DEST")"
TryExec=$(desktop_escape "$BIN_DEST")
Icon=$ICON_NAME
Terminal=false
Categories=Game;
Keywords=crosshair;overlay;gaming;fps;
StartupNotify=true
StartupWMClass=$APP_ID
EOF
chmod 644 "$DESKTOP_TMP"
mv -f "$DESKTOP_TMP" "$DESKTOP_DEST"
trap - EXIT
ok "Application shortcut installed to $DESKTOP_DEST"

refresh_caches

# --- PATH hint --------------------------------------------------------------
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) warn "$BIN_DIR is not in your PATH. The application menu shortcut still works." ;;
esac

echo
echo "${GREEN}${BOLD}Done!${RESET} Launch ${BOLD}${APP_NAME}${RESET} from your application menu,"
echo "or run: ${BOLD}$BIN_DEST${RESET}"
echo "To uninstall: ./install.sh --uninstall"
echo
