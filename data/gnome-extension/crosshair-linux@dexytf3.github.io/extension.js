// Crosshair Linux overlay for GNOME Shell.
//
// GNOME does not implement wlr-layer-shell, so a normal application cannot put
// a window above a fullscreen Wayland game. This extension exports a small
// D-Bus service instead: the app renders the crosshair to a PNG and asks the
// Shell to show it as a click-through actor in its top chrome. The same service
// reports the focused window (class, title, fullscreen) so the app can switch
// per-game profiles and auto-hide the overlay.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const BUS_NAME = 'io.github.dexytf3.CrosshairLinux';
const OBJECT_PATH = '/io/github/dexytf3/CrosshairLinux';

const INTERFACE_XML = `
<node>
  <interface name="io.github.dexytf3.CrosshairLinux">
    <method name="SetCrosshair">
      <arg type="ay" name="png" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
      <arg type="i" name="size" direction="in"/>
      <arg type="s" name="mode" direction="in"/>
      <arg type="s" name="display" direction="in"/>
      <arg type="b" name="all_displays" direction="in"/>
    </method>
    <method name="SetVisible">
      <arg type="b" name="visible" direction="in"/>
    </method>
    <method name="Clear"/>
    <method name="GetFocus">
      <arg type="s" name="window_class" direction="out"/>
      <arg type="s" name="title" direction="out"/>
      <arg type="b" name="fullscreen" direction="out"/>
      <arg type="s" name="process" direction="out"/>
    </method>
    <method name="ListMonitors">
      <arg type="a(ssiiiidb)" name="monitors" direction="out"/>
    </method>
    <method name="GetCapabilities">
      <arg type="as" name="capabilities" direction="out"/>
    </method>
  </interface>
</node>`;

class CrosshairService {
    constructor() {
        this._impl = Gio.DBusExportedObject.wrapJSObject(INTERFACE_XML, this);
        this._icons = [];
        this._png = null;
        this._visible = true;
        this._x = 0;
        this._y = 0;
        this._size = 48;
        this._mode = 'center';
        this._display = '';
        this._allDisplays = false;
        this._followId = 0;
        this._followMonitor = null;
    }

    export() {
        this._impl.export(Gio.DBus.session, OBJECT_PATH);
    }

    destroy() {
        this._stopFollow();
        this._removeIcons();
        this._impl.unexport();
    }

    SetCrosshair(png, x, y, size, mode, display, allDisplays) {
        this._png = png;
        this._x = x;
        this._y = y;
        this._size = Math.max(8, Math.min(512, size));
        this._mode = mode;
        this._display = display;
        this._allDisplays = allDisplays;
        this._refresh();
    }

    SetVisible(visible) {
        if (this._visible === visible)
            return;
        this._visible = visible;
        this._refresh();
    }

    Clear() {
        this._png = null;
        this._stopFollow();
        this._removeIcons();
    }

    GetFocus() {
        const win = global.display.focus_window;
        if (!win)
            return ['', '', false, ''];
        let windowClass = '';
        try {
            windowClass = win.get_wm_class() || win.get_wm_class_instance() || '';
        } catch (_error) {
            windowClass = '';
        }
        let title = '';
        try {
            title = win.get_title() || '';
        } catch (_error) {
            title = '';
        }
        let process = '';
        try {
            const pid = win.get_pid ? win.get_pid() : 0;
            if (pid > 0) {
                const [ok, bytes] = GLib.file_get_contents(`/proc/${pid}/comm`);
                if (ok)
                    process = String.fromCharCode(...bytes).trim();
            }
        } catch (_error) {
            process = '';
        }
        let fullscreen = false;
        try {
            fullscreen = win.is_fullscreen();
        } catch (_error) {
            fullscreen = false;
        }
        return [windowClass, title, fullscreen, process];
    }

    ListMonitors() {
        const primary = Main.layoutManager.primaryIndex;
        return Main.layoutManager.monitors.map((monitor, index) => [
            `Monitor ${index + 1}`,
            `gnome-${index}`,
            monitor.x,
            monitor.y,
            monitor.width,
            monitor.height,
            monitor.geometry_scale ?? 1.0,
            index === primary,
        ]);
    }

    GetCapabilities() {
        return ['follow', 'focus', 'monitors'];
    }

    _removeIcons() {
        this._stopFollow();
        for (const icon of this._icons) {
            Main.layoutManager.removeChrome(icon);
            icon.destroy();
        }
        this._icons = [];
    }

    _pointer() {
        const [x, y] = global.get_pointer();
        return {x, y};
    }

    _monitorAt(point) {
        const monitors = Main.layoutManager.monitors;
        if (monitors.length === 0 || !point)
            return null;
        const found = monitors.find(monitor =>
            point.x >= monitor.x && point.x < monitor.x + monitor.width &&
            point.y >= monitor.y && point.y < monitor.y + monitor.height);
        if (found)
            return found;
        const primary = Main.layoutManager.primaryIndex;
        if (primary >= 0 && primary < monitors.length)
            return monitors[primary];
        return monitors[0];
    }

    _refresh() {
        this._removeIcons();
        if (!this._visible || !this._png || this._png.length === 0)
            return;

        const follow = this._mode === 'follow';
        const point = follow ? this._pointer() : null;
        const monitors = follow
            ? [this._monitorAt(point)].filter(monitor => monitor !== null)
            : this._monitorsForTarget();
        if (monitors.length === 0)
            return;
        this._followMonitor = follow ? monitors[0] : null;

        let bytes;
        try {
            bytes = new GLib.Bytes(this._png);
        } catch (_error) {
            return;
        }
        const gicon = new Gio.BytesIcon({bytes});

        for (const monitor of monitors) {
            const size = this._size;
            let x;
            let y;
            if (follow) {
                x = point.x - size / 2 + this._x;
                y = point.y - size / 2 + this._y;
            } else if (this._mode === 'pixel') {
                x = monitor.x + this._x;
                y = monitor.y + this._y;
            } else {
                x = monitor.x + Math.round((monitor.width - size) / 2) + this._x;
                y = monitor.y + Math.round((monitor.height - size) / 2) + this._y;
            }
            const icon = new St.Icon({
                gicon,
                icon_size: size,
                reactive: false,
                can_focus: false,
            });
            icon.set_size(size, size);
            icon.set_position(Math.round(x), Math.round(y));
            Main.layoutManager.addTopChrome(icon);
            this._icons.push(icon);
        }

        if (follow)
            this._startFollow();
    }

    _startFollow() {
        this._stopFollow();
        if (this._icons.length !== 1 || this._mode !== 'follow')
            return;
        let last = null;
        this._followId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 16, () => {
            if (!this._visible || this._mode !== 'follow' || this._icons.length !== 1) {
                this._followId = 0;
                return GLib.SOURCE_REMOVE;
            }
            const point = this._pointer();
            if (last && last.x === point.x && last.y === point.y)
                return GLib.SOURCE_CONTINUE;
            last = point;
            const monitor = this._monitorAt(point);
            if (monitor !== this._followMonitor) {
                this._followId = 0;
                this._refresh();
                return GLib.SOURCE_REMOVE;
            }
            const size = this._size;
            this._icons[0].set_position(
                Math.round(point.x - size / 2 + this._x),
                Math.round(point.y - size / 2 + this._y));
            return GLib.SOURCE_CONTINUE;
        });
    }

    _stopFollow() {
        if (!this._followId)
            return;
        GLib.source_remove(this._followId);
        this._followId = 0;
    }

    _monitorsForTarget() {
        const monitors = Main.layoutManager.monitors;
        if (monitors.length === 0)
            return [];
        if (this._allDisplays)
            return monitors;

        const selected = this._display.match(/^gnome-(\d+)$/);
        if (selected) {
            const index = Number.parseInt(selected[1], 10);
            if (index >= 0 && index < monitors.length)
                return [monitors[index]];
        }

        const focused = global.display.focus_window;
        if (focused) {
            const index = focused.get_monitor();
            if (index >= 0 && index < monitors.length)
                return [monitors[index]];
        }
        const primary = Main.layoutManager.primaryIndex;
        if (primary >= 0 && primary < monitors.length)
            return [monitors[primary]];
        return [monitors[0]];
    }
}

export default class CrosshairLinuxExtension extends Extension {
    enable() {
        this._service = new CrosshairService();
        this._service.export();
        this._ownerId = Gio.bus_own_name(
            Gio.BusType.SESSION,
            BUS_NAME,
            Gio.BusNameOwnerFlags.NONE,
            null,
            null,
            null);
    }

    disable() {
        if (this._ownerId) {
            Gio.bus_unown_name(this._ownerId);
            this._ownerId = 0;
        }
        this._service?.destroy();
        this._service = null;
    }
}
