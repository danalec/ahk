#!/usr/bin/python3
# Copyright (c) 2026 Dan Alec and contributors
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

"""GTK3 Window Spy GUI and Event History Log helper for Linux."""

import json
import shutil
import subprocess
import sys
import threading

try:
    import cairo
except ImportError:
    cairo = None

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import GLib, Gtk, Pango  # noqa: E402
from gi.repository import Gdk  # noqa: E402

try:
    gi.require_version("GtkLayerShell", "0.1")
    from gi.repository import GtkLayerShell  # noqa: E402
except Exception:
    GtkLayerShell = None

DARK_PALETTE = {
    "bg": "#0D1117",
    "card_bg": "#161B22",
    "btn_bg": "#21262D",
    "btn_hover": "#30363D",
    "border": "#30363D",
    "text": "#E6EDF3",
    "muted": "#8B949E",
    "accent": "#58A6FF",
    "accent_ink": "#0D1117",
    "frozen": "#F85149",
}

LIGHT_PALETTE = {
    "bg": "#F5F6F8",
    "card_bg": "#FFFFFF",
    "btn_bg": "#FFFFFF",
    "btn_hover": "#EAECFF",
    "border": "#D0D7DE",
    "text": "#1F2328",
    "muted": "#57606A",
    "accent": "#0969DA",
    "accent_ink": "#FFFFFF",
    "frozen": "#CF222E",
}

THEME_LABELS = {
    "auto": "Theme: Auto",
    "dark": "Theme: Dark",
    "light": "Theme: Light",
}


def send_cmd(payload):
    try:
        sys.stdout.write(json.dumps(payload) + "\n")
        sys.stdout.flush()
    except Exception:
        pass


def build_css(is_dark):
    p = DARK_PALETTE if is_dark else LIGHT_PALETTE
    return f"""
window.spy-window {{
    background-color: {p['bg']};
    color: {p['text']};
}}
.spy-toolbar {{
    background-color: {p['bg']};
    border-bottom: 1px solid {p['border']};
    padding: 8px 13px;
}}
.spy-footer {{
    background-color: {p['bg']};
    border-top: 1px solid {p['border']};
    padding: 6px 13px;
}}
.spy-status {{
    color: {p['text']};
    font-size: 12px;
}}
.spy-status-frozen {{
    color: {p['frozen']};
    font-weight: bold;
    font-size: 12px;
}}
.spy-header {{
    color: {p['text']};
    font-weight: bold;
    font-size: 12px;
}}
.spy-header-accent {{
    color: {p['accent']};
    font-weight: bold;
    font-size: 12px;
}}
.spy-card {{
    background-color: {p['card_bg']};
    border: 1px solid {p['border']};
    border-radius: 4px;
}}
.spy-textview, .spy-textview text {{
    background-color: {p['card_bg']};
    color: {p['text']};
    font-family: monospace;
    font-size: 12px;
}}
.spy-button {{
    background-image: none;
    background-color: {p['btn_bg']};
    color: {p['text']};
    border: 1px solid {p['border']};
    border-radius: 4px;
    padding: 3px 10px;
    min-height: 24px;
    font-size: 12px;
}}
.spy-button:hover {{
    background-color: {p['btn_hover']};
    border-color: {p['accent']};
}}
.spy-mini-btn {{
    background-image: none;
    background-color: {p['btn_bg']};
    color: {p['text']};
    border: 1px solid {p['border']};
    border-radius: 3px;
    padding: 1px 6px;
    min-height: 20px;
    min-width: 18px;
    font-size: 11px;
}}
.spy-mini-btn:hover {{
    background-color: {p['btn_hover']};
    border-color: {p['accent']};
}}
.spy-mini-accent {{
    color: {p['accent']};
    border-color: {p['accent']};
    font-weight: bold;
}}
.spy-pause-btn {{
    background-image: none;
    background-color: {p['btn_bg']};
    color: {p['accent']};
    border: 1px solid {p['accent']};
    border-radius: 4px;
    padding: 3px 12px;
    min-height: 24px;
    font-weight: bold;
    font-size: 12px;
}}
.spy-pause-btn.paused {{
    color: {p['frozen']};
    border-color: {p['frozen']};
}}
checkbutton {{
    color: {p['text']};
    font-size: 12px;
}}
checkbutton check {{
    background-image: none;
    background-color: {p['card_bg']};
    border: 1px solid {p['border']};
    border-radius: 3px;
}}
checkbutton check:checked {{
    background-color: {p['accent']};
    border-color: {p['accent']};
    color: {p['accent_ink']};
}}
.spy-listbox {{
    background-color: {p['card_bg']};
    color: {p['text']};
}}
.spy-listbox row {{
    padding: 2px 6px;
    background-color: {p['card_bg']};
    color: {p['text']};
}}
.spy-event-row {{
    font-family: monospace;
    font-size: 11px;
}}
.spy-listbox row:selected {{
    background-color: {p['accent']};
    color: {p['accent_ink']};
}}
paned > separator {{
    background-color: {p['border']};
    min-width: 2px;
    min-height: 2px;
}}
"""


def set_buffer_if_changed(textview, text):
    buf = textview.get_buffer()
    start, end = buf.get_bounds()
    current = buf.get_text(start, end, False)
    if current != text:
        buf.set_text(text)


def make_card(title, accent=False, hscroll=False, extra_right_widget=None):
    outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
    hdr_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
    lbl = Gtk.Label(label=title, xalign=0.0)
    lbl.get_style_context().add_class("spy-header-accent" if accent else "spy-header")
    hdr_row.pack_start(lbl, True, True, 0)
    if extra_right_widget is not None:
        hdr_row.pack_end(extra_right_widget, False, False, 0)
    outer.pack_start(hdr_row, False, False, 0)

    frame = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    frame.get_style_context().add_class("spy-card")

    scrolled = Gtk.ScrolledWindow()
    scrolled.set_policy(
        Gtk.PolicyType.AUTOMATIC if hscroll else Gtk.PolicyType.NEVER,
        Gtk.PolicyType.AUTOMATIC,
    )
    tv = Gtk.TextView()
    tv.set_editable(False)
    tv.set_cursor_visible(False)
    tv.set_wrap_mode(Gtk.WrapMode.NONE if hscroll else Gtk.WrapMode.WORD_CHAR)
    tv.set_left_margin(7)
    tv.set_right_margin(7)
    tv.set_top_margin(5)
    tv.set_bottom_margin(5)
    tv.get_style_context().add_class("spy-textview")
    scrolled.add(tv)
    frame.pack_start(scrolled, True, True, 0)
    outer.pack_start(frame, True, True, 0)
    return outer, tv


class HighlightOverlay:
    BORDER_PX = 3

    def __init__(self, backend="X11"):
        self.backend = backend
        self.use_layer_shell = (
            backend == "Wayland"
            and GtkLayerShell is not None
            and hasattr(GtkLayerShell, "is_supported")
            and GtkLayerShell.is_supported()
        )
        screen = Gdk.Screen.get_default()
        self.use_border_strips = (
            backend == "X11"
            and not self.use_layer_shell
            and (screen is None or not screen.is_composited())
        )
        self.last_rect = None
        self.visible = False
        self.win = None
        self.strips = []

        if self.use_border_strips:
            for _ in range(4):
                w = Gtk.Window(type=Gtk.WindowType.POPUP)
                w.set_decorated(False)
                w.set_accept_focus(False)
                w.set_skip_taskbar_hint(True)
                w.set_skip_pager_hint(True)
                w.set_keep_above(True)
                w.set_app_paintable(True)
                w.connect("draw", self.on_draw_strip)
                self.strips.append(w)
        else:
            win_type = Gtk.WindowType.TOPLEVEL if self.use_layer_shell else Gtk.WindowType.POPUP
            self.win = Gtk.Window(type=win_type)
            self.win.set_decorated(False)
            self.win.set_accept_focus(False)
            self.win.set_skip_taskbar_hint(True)
            self.win.set_skip_pager_hint(True)
            self.win.set_keep_above(True)
            self.win.set_app_paintable(True)
            if self.use_layer_shell:
                GtkLayerShell.init_for_window(self.win)
                GtkLayerShell.set_layer(self.win, GtkLayerShell.Layer.OVERLAY)
                GtkLayerShell.set_anchor(self.win, GtkLayerShell.Edge.TOP, True)
                GtkLayerShell.set_anchor(self.win, GtkLayerShell.Edge.LEFT, True)
                GtkLayerShell.set_keyboard_interactivity(self.win, False)
            win_screen = self.win.get_screen()
            if win_screen is not None:
                visual = win_screen.get_rgba_visual()
                if visual is not None:
                    self.win.set_visual(visual)
            self.win.connect("draw", self.on_draw)

    def supported(self):
        return self.backend == "X11" or self.use_layer_shell

    def on_draw_strip(self, widget, cr):
        if cairo is None:
            return False
        alloc = widget.get_allocation()
        cr.set_source_rgb(0.898, 0.224, 0.208)  # #E53935 solid (safe without compositor)
        cr.rectangle(0, 0, alloc.width, alloc.height)
        cr.fill()
        return True

    def on_draw(self, widget, cr):
        if cairo is None:
            return False
        alloc = widget.get_allocation()
        cr.set_operator(cairo.OPERATOR_SOURCE)
        cr.set_source_rgba(0, 0, 0, 0)
        cr.paint()
        cr.set_operator(cairo.OPERATOR_OVER)
        cr.set_source_rgba(0.898, 0.224, 0.208, 0.95)  # #E53935
        cr.set_line_width(float(self.BORDER_PX))
        cr.rectangle(1.5, 1.5, max(1, alloc.width - 3), max(1, alloc.height - 3))
        cr.stroke()
        return True

    @staticmethod
    def _make_click_through(window):
        if cairo is not None and window.get_window() is not None:
            try:
                window.input_shape_combine_region(cairo.Region())
            except Exception:
                pass

    def update(self, rect, enabled):
        if not self.supported() or not enabled or not rect or len(rect) != 4 or rect[2] <= 0 or rect[3] <= 0:
            self.hide()
            return
        x, y, w, h = int(rect[0]), int(rect[1]), max(6, int(rect[2])), max(6, int(rect[3]))
        if self.last_rect == (x, y, w, h) and self.visible:
            return
        self.last_rect = (x, y, w, h)

        if self.use_border_strips:
            t = self.BORDER_PX
            geoms = (
                (x, y, w, t),                      # top
                (x, y + h - t, w, t),              # bottom
                (x, y, t, h),                      # left
                (x + w - t, y, t, h),              # right
            )
            for strip, (sx, sy, sw, sh) in zip(self.strips, geoms):
                strip.move(sx, sy)
                strip.resize(max(1, sw), max(1, sh))
                if not self.visible:
                    strip.show_all()
                self._make_click_through(strip)
                strip.queue_draw()
            self.visible = True
            return

        if self.use_layer_shell:
            GtkLayerShell.set_margin(self.win, GtkLayerShell.Edge.LEFT, max(0, x))
            GtkLayerShell.set_margin(self.win, GtkLayerShell.Edge.TOP, max(0, y))
        else:
            self.win.move(x, y)
        self.win.resize(w, h)
        if not self.visible:
            self.win.show_all()
            self.visible = True
        self._make_click_through(self.win)
        self.win.queue_draw()

    def hide(self):
        if self.visible:
            if self.use_border_strips:
                for strip in self.strips:
                    strip.hide()
            elif self.win is not None:
                self.win.hide()
            self.visible = False
            self.last_rect = None


class EventLogWindow:
    def __init__(self, parent_app):
        self.app = parent_app
        self.win = Gtk.Window(title="AHK Window Spy \u2014 Event History Log")
        self.win.get_style_context().add_class("spy-window")
        self.win.set_default_size(920, 568)
        self.win.set_size_request(620, 400)
        self.win.connect("delete-event", self.on_delete)

        self.recording = True
        self.items_by_seq = {}
        self.last_seen_seq = 0
        self.user_selected_seq = None
        self.paned_initialized = False

        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        self.win.add(root)

        # Toolbar row 1: Pause/Resume + filters + Save/Copy/Clear
        toolbar = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        toolbar.get_style_context().add_class("spy-toolbar")

        row1 = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self.pause_btn = Gtk.Button(label="\u23F8 Pause")
        self.pause_btn.get_style_context().add_class("spy-pause-btn")
        self.pause_btn.connect("clicked", lambda *_: send_cmd({"op": "event_toggle_recording"}))
        row1.pack_start(self.pause_btn, False, False, 0)

        self.chk_keyboard = self._filter_check("Keyboard", "keyboard", True)
        self.chk_mouse = self._filter_check("Mouse", "mouse", True)
        self.chk_move = self._filter_check("Mouse Move", "mouse_move", False)
        self.chk_display = self._filter_check("X11/Wayland", "display", False)
        self.chk_atspi = self._filter_check("AT-SPI", "atspi", False)
        self.chk_dbus = self._filter_check("D-Bus", "dbus", False)
        for chk in (
            self.chk_keyboard,
            self.chk_mouse,
            self.chk_move,
            self.chk_display,
            self.chk_atspi,
            self.chk_dbus,
        ):
            row1.pack_start(chk, False, False, 0)

        toolbar.pack_start(row1, False, False, 0)

        row2 = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self.chk_grab_win = self._filter_check("Window Data", "grab_window", True)
        self.chk_grab_atspi = self._filter_check("AT-SPI Data", "grab_atspi", True)
        row2.pack_start(self.chk_grab_win, False, False, 0)
        row2.pack_start(self.chk_grab_atspi, False, False, 0)

        spacer = Gtk.Box()
        row2.pack_start(spacer, True, True, 0)

        self.btn_save = Gtk.Button(label="Save JSON...")
        self.btn_save.get_style_context().add_class("spy-button")
        self.btn_save.connect("clicked", self.on_save_json)
        self.btn_copy = Gtk.Button(label="Copy JSON")
        self.btn_copy.get_style_context().add_class("spy-button")
        self.btn_copy.connect("clicked", lambda *_: send_cmd({"op": "event_request_json", "action": "copy"}))
        self.btn_clear = Gtk.Button(label="Clear")
        self.btn_clear.get_style_context().add_class("spy-button")
        self.btn_clear.connect("clicked", self.on_clear)
        for btn in (self.btn_save, self.btn_copy, self.btn_clear):
            row2.pack_end(btn, False, False, 0)
        toolbar.pack_start(row2, False, False, 0)
        root.pack_start(toolbar, False, False, 0)

        # Body paned (56% stream / 44% inspector)
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        content.set_border_width(13)
        self.vpaned = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL)
        self.vpaned.connect("size-allocate", self.on_paned_alloc)

        # Top: Event History Stream
        stream_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
        stream_lbl = Gtk.Label(
            label="Event History Stream (Timestamp \u2022 Source \u2022 Type \u2022 Coords \u2022 Window / AT-SPI2)",
            xalign=0.0,
        )
        stream_lbl.get_style_context().add_class("spy-header-accent")
        stream_box.pack_start(stream_lbl, False, False, 0)

        stream_frame = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        stream_frame.get_style_context().add_class("spy-card")
        self.stream_scroll = Gtk.ScrolledWindow()
        self.stream_scroll.set_policy(Gtk.PolicyType.AUTOMATIC, Gtk.PolicyType.AUTOMATIC)
        self.listbox = Gtk.ListBox()
        self.listbox.get_style_context().add_class("spy-listbox")
        self.listbox.set_selection_mode(Gtk.SelectionMode.SINGLE)
        self.listbox.connect("row-selected", self.on_row_selected)
        self.stream_scroll.add(self.listbox)
        stream_frame.pack_start(self.stream_scroll, True, True, 0)
        stream_box.pack_start(stream_frame, True, True, 0)
        self.vpaned.pack1(stream_box, resize=True, shrink=False)

        # Bottom: Event Details Inspector
        detail_box, self.detail_tv = make_card("Selected / Latest Event Details", accent=False, hscroll=True)
        set_buffer_if_changed(
            self.detail_tv,
            "No events captured yet. Interact with any window or toggle Keyboard / Mouse / X11/Wayland / AT-SPI / D-Bus.",
        )
        self.vpaned.pack2(detail_box, resize=True, shrink=False)

        content.pack_start(self.vpaned, True, True, 0)
        root.pack_start(content, True, True, 0)

        # Footer
        footer = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        footer.get_style_context().add_class("spy-footer")
        self.status_lbl = Gtk.Label(
            label="Recording \u2022 0 events \u2022 Sources: Keyboard, Mouse \u2022 Context: Window+AT-SPI2",
            xalign=0.0,
        )
        self.status_lbl.set_ellipsize(Pango.EllipsizeMode.END)
        self.status_lbl.get_style_context().add_class("spy-status")
        footer.pack_start(self.status_lbl, True, True, 0)
        root.pack_end(footer, False, False, 0)

    def _filter_check(self, label, key, default):
        chk = Gtk.CheckButton(label=label)
        chk.set_active(default)
        chk.connect("toggled", lambda w: send_cmd({"op": "event_set_filter", "key": key, "value": w.get_active()}))
        return chk

    def on_paned_alloc(self, widget, alloc):
        if not self.paned_initialized and alloc.height > 100:
            self.vpaned.set_position(int(alloc.height * 0.56))
            self.paned_initialized = True

    def on_delete(self, *_args):
        self.win.hide()
        return True

    def show(self):
        self.win.show_all()
        self.win.present()

    def on_clear(self, *_args):
        for child in self.listbox.get_children():
            self.listbox.remove(child)
        self.items_by_seq.clear()
        self.last_seen_seq = 0
        self.user_selected_seq = None
        set_buffer_if_changed(self.detail_tv, "Event history cleared.")
        send_cmd({"op": "event_clear"})

    def on_row_selected(self, _lb, row):
        if row is None:
            return
        seq = getattr(row, "spy_seq", None)
        if seq is not None and seq in self.items_by_seq:
            self.user_selected_seq = seq
            set_buffer_if_changed(self.detail_tv, self.items_by_seq[seq]["inspector"])

    def on_save_json(self, *_args):
        dialog = Gtk.FileChooserDialog(
            title="Save Event History as JSON",
            parent=self.win,
            action=Gtk.FileChooserAction.SAVE,
        )
        dialog.add_buttons(
            Gtk.STOCK_CANCEL,
            Gtk.ResponseType.CANCEL,
            Gtk.STOCK_SAVE,
            Gtk.ResponseType.OK,
        )
        dialog.set_do_overwrite_confirmation(True)
        dialog.set_current_name("ahk-window-spy-events.json")
        filt = Gtk.FileFilter()
        filt.set_name("JSON Files (*.json)")
        filt.add_pattern("*.json")
        dialog.add_filter(filt)
        resp = dialog.run()
        path = dialog.get_filename()
        dialog.destroy()
        if resp == Gtk.ResponseType.OK and path:
            send_cmd({"op": "event_request_json", "action": "save", "path": path})

    def apply_events_msg(self, msg):
        recording = bool(msg.get("recording", True))
        if recording != self.recording:
            self.recording = recording
            ctx = self.pause_btn.get_style_context()
            if recording:
                self.pause_btn.set_label("\u23F8 Pause")
                ctx.remove_class("paused")
            else:
                self.pause_btn.set_label("\u25B6 Resume")
                ctx.add_class("paused")

        status = msg.get("status")
        if status:
            self.status_lbl.set_text(status)
            ctx = self.status_lbl.get_style_context()
            if recording:
                ctx.remove_class("spy-status-frozen")
                ctx.add_class("spy-status")
            else:
                ctx.remove_class("spy-status")
                ctx.add_class("spy-status-frozen")

        events = msg.get("events", [])
        total = msg.get("total", 0)
        if total == 0 and not events and self.items_by_seq:
            for child in self.listbox.get_children():
                self.listbox.remove(child)
            self.items_by_seq.clear()
            self.last_seen_seq = 0
            self.user_selected_seq = None
            return

        added = False
        latest_item = None
        for ev in events:
            seq = ev.get("seq", 0)
            latest_item = ev
            if seq <= self.last_seen_seq:
                continue
            self.last_seen_seq = seq
            self.items_by_seq[seq] = ev
            row = Gtk.ListBoxRow()
            row.spy_seq = seq
            lbl = Gtk.Label(label=ev.get("line", ""), xalign=0.0)
            lbl.set_selectable(False)
            lbl.get_style_context().add_class("spy-event-row")
            row.add(lbl)
            row.show_all()
            self.listbox.add(row)
            added = True

        if added:
            children = self.listbox.get_children()
            while len(children) > 300:
                oldest = children.pop(0)
                old_seq = getattr(oldest, "spy_seq", None)
                if old_seq is not None:
                    self.items_by_seq.pop(old_seq, None)
                self.listbox.remove(oldest)
            GLib.idle_add(self._scroll_to_bottom)
            if self.user_selected_seq is None and latest_item is not None:
                set_buffer_if_changed(self.detail_tv, latest_item.get("inspector", ""))

    def _scroll_to_bottom(self):
        vadj = self.stream_scroll.get_vadjustment()
        if vadj is not None:
            vadj.set_value(max(0.0, vadj.get_upper() - vadj.get_page_size()))
        return False


class SpyApp:
    def __init__(self):
        self.css_provider = Gtk.CssProvider()
        screen = Gdk.Screen.get_default()
        if screen is not None:
            Gtk.StyleContext.add_provider_for_screen(
                screen,
                self.css_provider,
                Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
            )

        self.is_dark = True
        self.theme_pref = "auto"
        self.backend = "Wayland"
        self.compositor = ""
        self.highlight_enabled = True
        self.quitting = False
        self._syncing_freeze = False
        self.latest_snapshot = {}
        self.pixel_hex = ""
        self.hpaned_initialized = False
        self.left_vpaned_initialized = False
        self.right_vpaned1_initialized = False
        self.right_vpaned2_initialized = False

        self.win = Gtk.Window(title="AHK Window Spy (AT-SPI2)")
        self.win.get_style_context().add_class("spy-window")
        self.win.set_default_size(960, 593)
        self.win.set_size_request(640, 440)
        self.win.set_keep_above(True)
        self.win.connect("destroy", self.on_quit)
        self.win.connect("key-press-event", self.on_key_event)
        self.win.connect("key-release-event", self.on_key_event)

        self.overlay = HighlightOverlay("X11")
        self.event_log = EventLogWindow(self)

        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=0)
        self.win.add(root)

        # Toolbar
        toolbar = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        toolbar.get_style_context().add_class("spy-toolbar")

        self.chk_follow = Gtk.CheckButton(label="Follow Mouse")
        self.chk_follow.set_active(True)
        self.chk_follow.connect(
            "toggled", lambda w: send_cmd({"op": "set_follow", "value": w.get_active()})
        )

        self.chk_topmost = Gtk.CheckButton(label="Always on Top")
        self.chk_topmost.set_active(True)
        self.chk_topmost.connect("toggled", self.on_toggle_topmost)

        self.chk_highlight = Gtk.CheckButton(label="Highlight Element")
        self.chk_highlight.set_active(True)
        self.chk_highlight.connect("toggled", self.on_toggle_highlight)

        self.chk_freeze = Gtk.CheckButton(label="Freeze (F9 / Ctrl+Shift)")
        self.chk_freeze.set_active(False)
        self.chk_freeze.connect("toggled", self.on_toggle_freeze)

        for chk in (self.chk_follow, self.chk_topmost, self.chk_highlight, self.chk_freeze):
            toolbar.pack_start(chk, False, False, 0)

        spacer = Gtk.Box()
        toolbar.pack_start(spacer, True, True, 0)

        self.btn_events = Gtk.Button(label="Event Log")
        self.btn_events.connect("clicked", lambda *_: self.event_log.show())
        self.btn_theme = Gtk.Button(label="Theme: Auto")
        self.btn_theme.connect("clicked", lambda *_: send_cmd({"op": "cycle_theme"}))
        self.btn_copy_ahk = Gtk.Button(label="Copy AHK")
        self.btn_copy_ahk.connect("clicked", lambda *_: self.copy_field("ahk_snippet", "Copied AHK snippet to clipboard!"))
        self.btn_copy_atspi = Gtk.Button(label="Copy AT-SPI")
        self.btn_copy_atspi.connect("clicked", lambda *_: self.copy_field("atspi_selector", "Copied AT-SPI2 selector to clipboard!"))
        self.btn_copy_json = Gtk.Button(label="Copy JSON")
        self.btn_copy_json.connect("clicked", lambda *_: self.copy_field("snapshot_json", "Copied JSON snapshot to clipboard!"))

        for btn in (
            self.btn_events,
            self.btn_theme,
            self.btn_copy_ahk,
            self.btn_copy_atspi,
            self.btn_copy_json,
        ):
            btn.get_style_context().add_class("spy-button")
            toolbar.pack_start(btn, False, False, 0)

        root.pack_start(toolbar, False, False, 0)

        # Golden-ratio main content area (61.8% left / 38.2% right)
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        content.set_border_width(13)

        self.hpaned = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL)
        self.hpaned.connect("size-allocate", self.on_hpaned_alloc)

        # Left column: 61.8% Element / 38.2% Tree & Actions
        self.left_vpaned = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL)
        self.left_vpaned.connect("size-allocate", self.on_left_vpaned_alloc)

        nav_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=3)
        self.btn_enable_atspi = self._mini_btn(
            "Enable AT-SPI2",
            "enable_atspi",
            "Enable desktop accessibility (org.a11y.Status.IsEnabled=true) for GTK4/Qt/Electron/browsers",
            accent=True,
        )
        self.btn_enable_atspi.set_no_show_all(True)
        nav_box.pack_start(self.btn_enable_atspi, False, False, 0)
        for label, op, tip, is_accent in (
            ("\u25B2 Par", "nav_parent", "Navigate to AT-SPI2 parent node", False),
            ("\u25BC Chd", "nav_child", "Navigate to first AT-SPI2 child node", False),
            ("\u25C4", "nav_prev", "Navigate to previous sibling node", False),
            ("\u25BA", "nav_next", "Navigate to next sibling node", False),
            ("Focus", "nav_focus", "Send Component.GrabFocus to inspected element", False),
            ("Invoke", "nav_invoke", "Invoke default AT-SPI2 Action (click/activate)", False),
            ("Live", "nav_live", "Resume live tracking (exit tree navigation)", True),
        ):
            nav_box.pack_start(self._mini_btn(label, op, tip, accent=is_accent), False, False, 0)

        card_atspi, self.tv_atspi = make_card(
            "AT-SPI2 Accessibility Element",
            accent=True,
            extra_right_widget=nav_box,
        )
        card_tree, self.tv_tree = make_card("AT-SPI2 Actions & Ancestor Tree", accent=True, hscroll=True)
        self.left_vpaned.pack1(card_atspi, resize=True, shrink=False)
        self.left_vpaned.pack2(card_tree, resize=True, shrink=False)
        self.hpaned.pack1(self.left_vpaned, resize=True, shrink=False)

        # Right column: 38.2% Window / 38.2% Mouse+Pixel+Control / 23.6% Visible Text
        self.right_vpaned1 = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL)
        self.right_vpaned1.connect("size-allocate", self.on_right_vpaned1_alloc)
        self.right_vpaned2 = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL)
        self.right_vpaned2.connect("size-allocate", self.on_right_vpaned2_alloc)

        card_win, self.tv_window = make_card("Window (Title, Class, Process & Geometry)")
        self.swatch = Gtk.DrawingArea()
        self.swatch.set_size_request(26, 15)
        self.swatch.connect("draw", self.on_draw_swatch)
        card_mouse, self.tv_mouse = make_card("Mouse, Pixel & Control", extra_right_widget=self.swatch)
        card_text, self.tv_text = make_card("Visible Window Text")

        self.right_vpaned2.pack1(card_mouse, resize=True, shrink=False)
        self.right_vpaned2.pack2(card_text, resize=True, shrink=False)
        self.right_vpaned1.pack1(card_win, resize=True, shrink=False)
        self.right_vpaned1.pack2(self.right_vpaned2, resize=True, shrink=False)
        self.hpaned.pack2(self.right_vpaned1, resize=True, shrink=False)

        content.pack_start(self.hpaned, True, True, 0)
        root.pack_start(content, True, True, 0)

        # Footer (clean status only - no license text)
        footer = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        footer.get_style_context().add_class("spy-footer")
        self.status_lbl = Gtk.Label(
            label="Live \u2022 Initializing AT-SPI2 \u2014 Hold Ctrl+Shift to freeze",
            xalign=0.0,
        )
        self.status_lbl.set_ellipsize(Pango.EllipsizeMode.END)
        self.status_lbl.get_style_context().add_class("spy-status")
        footer.pack_start(self.status_lbl, True, True, 0)
        root.pack_end(footer, False, False, 0)

        self.apply_theme("auto", True)

    def on_hpaned_alloc(self, _w, alloc):
        if not self.hpaned_initialized and alloc.width > 200:
            self.hpaned.set_position(int(alloc.width * 0.618))
            self.hpaned_initialized = True

    def on_left_vpaned_alloc(self, _w, alloc):
        if not self.left_vpaned_initialized and alloc.height > 150:
            self.left_vpaned.set_position(int(alloc.height * 0.618))
            self.left_vpaned_initialized = True

    def on_right_vpaned1_alloc(self, _w, alloc):
        if not self.right_vpaned1_initialized and alloc.height > 150:
            self.right_vpaned1.set_position(int(alloc.height * 0.382))
            self.right_vpaned1_initialized = True

    def on_right_vpaned2_alloc(self, _w, alloc):
        if not self.right_vpaned2_initialized and alloc.height > 100:
            self.right_vpaned2.set_position(int(alloc.height * 0.618))
            self.right_vpaned2_initialized = True

    def apply_theme(self, pref, is_dark):
        self.theme_pref = pref
        self.is_dark = bool(is_dark)
        self.btn_theme.set_label(THEME_LABELS.get(pref, "Theme: Auto"))
        css = build_css(self.is_dark)
        try:
            self.css_provider.load_from_data(css.encode("utf-8"))
        except Exception:
            pass
        self.swatch.queue_draw()

    def on_draw_swatch(self, widget, cr):
        if cairo is None:
            return False
        alloc = widget.get_allocation()
        p = DARK_PALETTE if self.is_dark else LIGHT_PALETTE
        r, g, b = self.parse_hex_rgb(self.pixel_hex) or self.parse_hex_rgb(p["card_bg"])
        cr.set_source_rgb(r, g, b)
        cr.rectangle(0, 0, alloc.width, alloc.height)
        cr.fill()
        br, bg, bb = self.parse_hex_rgb(p["border"])
        cr.set_source_rgb(br, bg, bb)
        cr.set_line_width(1.0)
        cr.rectangle(0.5, 0.5, max(1, alloc.width - 1), max(1, alloc.height - 1))
        cr.stroke()
        return True

    @staticmethod
    def parse_hex_rgb(hex_str):
        if not hex_str or not hex_str.startswith("#") or len(hex_str) != 7:
            return None
        try:
            r = int(hex_str[1:3], 16) / 255.0
            g = int(hex_str[3:5], 16) / 255.0
            b = int(hex_str[5:7], 16) / 255.0
            return (r, g, b)
        except ValueError:
            return None

    @staticmethod
    def _mini_btn(label, op, tooltip, accent=False):
        btn = Gtk.Button(label=label)
        btn.set_tooltip_text(tooltip)
        ctx = btn.get_style_context()
        ctx.add_class("spy-mini-btn")
        if accent:
            ctx.add_class("spy-mini-accent")
        btn.connect("clicked", lambda *_: send_cmd({"op": op}))
        return btn

    def on_toggle_freeze(self, widget):
        if self._syncing_freeze:
            return
        send_cmd({"op": "set_freeze", "value": widget.get_active()})

    def on_toggle_topmost(self, widget):
        self.win.set_keep_above(widget.get_active())

    def on_toggle_highlight(self, widget):
        self.highlight_enabled = widget.get_active()
        if not self.highlight_enabled:
            self.overlay.hide()

    def on_key_event(self, _widget, event):
        state = event.state
        ctrl = bool(state & Gdk.ModifierType.CONTROL_MASK)
        shift = bool(state & Gdk.ModifierType.SHIFT_MASK)
        keyval = event.keyval
        is_press = event.type == Gdk.EventType.KEY_PRESS
        if is_press and keyval == Gdk.KEY_F9:
            self.chk_freeze.set_active(not self.chk_freeze.get_active())
            return True
        if keyval in (Gdk.KEY_Control_L, Gdk.KEY_Control_R):
            ctrl = is_press
        elif keyval in (Gdk.KEY_Shift_L, Gdk.KEY_Shift_R):
            shift = is_press
        send_cmd({"op": "set_gui_hotkey_freeze", "value": bool(ctrl and shift)})
        return False

    def copy_text(self, text, status_msg):
        clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
        clip.set_text(text, -1)
        clip.store()
        if self.backend == "Wayland":
            wl_copy = shutil.which("wl-copy")
            if wl_copy:
                def _persist_wayland_clip(data):
                    try:
                        proc = subprocess.Popen(
                            [wl_copy],
                            stdin=subprocess.PIPE,
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL,
                            start_new_session=True,
                        )
                        if proc.stdin is not None:
                            proc.stdin.write(data.encode("utf-8"))
                            proc.stdin.close()
                    except Exception:
                        pass
                threading.Thread(target=_persist_wayland_clip, args=(text,), daemon=True).start()
        self.status_lbl.set_text(status_msg)

    def copy_field(self, field, status_msg):
        val = self.latest_snapshot.get(field)
        if val:
            self.copy_text(val, status_msg)

    def handle_message(self, msg):
        op = msg.get("op")
        if op == "init":
            self.backend = msg.get("backend", "Wayland")
            self.compositor = msg.get("compositor", "")
            backend_disp = (
                f"{self.backend} ({self.compositor})"
                if self.backend == "Wayland" and self.compositor
                else self.backend
            )
            self.win.set_title(f"AHK Window Spy (AT-SPI2 \u2022 {backend_disp})")
            self.overlay.hide()
            self.overlay = HighlightOverlay(self.backend)
            if self.backend == "Wayland":
                self.chk_topmost.set_tooltip_text(
                    "Wayland xdg-shell leaves window stacking to your compositor (use your compositor's Keep Above shortcut if needed)"
                )
            else:
                self.chk_topmost.set_tooltip_text("Keep Window Spy above other windows")
            if not self.overlay.supported():
                self.chk_highlight.set_tooltip_text(
                    "Red highlight box requires X11 or gtk-layer-shell on Wayland"
                )
            elif self.overlay.use_border_strips:
                self.chk_highlight.set_tooltip_text(
                    "Draw a 4-edge red highlight frame around the inspected element (non-composited X11 mode)"
                )
            else:
                self.chk_highlight.set_tooltip_text("Draw a red border around the inspected element")
            self.apply_theme(msg.get("theme", "auto"), msg.get("is_dark", True))
            if msg.get("smoke", False):
                self.win.set_focus_on_map(False)
            self.win.show_all()
            if msg.get("open_event_log", False):
                self.event_log.show()
        elif op == "smoke_quit":
            self.overlay.hide()
            if not self.quitting:
                self.quitting = True
                Gtk.main_quit()
        elif op == "toast":
            if msg.get("status"):
                self.status_lbl.set_text(msg["status"])
        elif op == "theme":
            self.apply_theme(msg.get("pref", "auto"), msg.get("is_dark", True))
            if msg.get("status"):
                self.status_lbl.set_text(msg["status"])
        elif op == "snapshot":
            self.latest_snapshot = msg
            frozen = bool(msg.get("frozen", False))
            preserved = bool(msg.get("preserved_self", False))
            nav_locked = bool(msg.get("nav_locked", False))
            a11y_disabled = bool(msg.get("a11y_disabled", False))
            if a11y_disabled:
                self.btn_enable_atspi.show()
            else:
                self.btn_enable_atspi.hide()
            if nav_locked and not self.chk_freeze.get_active():
                self._syncing_freeze = True
                self.chk_freeze.set_active(True)
                self._syncing_freeze = False
            elif not frozen and self.chk_freeze.get_active():
                self._syncing_freeze = True
                self.chk_freeze.set_active(False)
                self._syncing_freeze = False

            status = msg.get("status", "")
            self.status_lbl.set_text(status)
            ctx = self.status_lbl.get_style_context()
            if frozen:
                ctx.remove_class("spy-status")
                ctx.add_class("spy-status-frozen")
            else:
                ctx.remove_class("spy-status-frozen")
                ctx.add_class("spy-status")

            set_buffer_if_changed(self.tv_atspi, msg.get("atspi_text", ""))
            set_buffer_if_changed(self.tv_tree, msg.get("atspi_tree", ""))
            set_buffer_if_changed(self.tv_window, msg.get("window_text", ""))
            set_buffer_if_changed(self.tv_mouse, msg.get("mouse_text", ""))
            set_buffer_if_changed(self.tv_text, msg.get("visible_text", ""))

            px = msg.get("pixel_hex", "")
            if px != self.pixel_hex:
                self.pixel_hex = px
                self.swatch.queue_draw()

            can_overlay = (
                self.highlight_enabled
                and (nav_locked or (not frozen and not preserved))
                and self.overlay.supported()
            )
            self.overlay.update(msg.get("atspi_rect"), can_overlay)
        elif op == "events":
            self.event_log.apply_events_msg(msg)
        elif op == "events_json":
            action = msg.get("action")
            content = msg.get("json", "{}")
            count = msg.get("count", 0)
            if action == "copy":
                self.copy_text(content, f"Copied {count} events as JSON to clipboard!")
                self.event_log.status_lbl.set_text(f"Copied {count} events as JSON to clipboard!")
            elif action == "save":
                path = msg.get("path", "")
                if path:
                    try:
                        with open(path, "w", encoding="utf-8") as fh:
                            fh.write(content)
                        self.event_log.status_lbl.set_text(f"Saved {count} events to {path}")
                    except OSError as exc:
                        self.event_log.status_lbl.set_text(f"Save failed: {exc}")
        return False

    def on_quit(self, *_args):
        if self.quitting:
            return
        self.quitting = True
        self.overlay.hide()
        send_cmd({"op": "quit"})
        Gtk.main_quit()


def stdin_reader_loop(app):
    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except Exception:
            continue
        GLib.idle_add(app.handle_message, msg)
    GLib.idle_add(app.on_quit)


def main():
    app = SpyApp()
    reader = threading.Thread(target=stdin_reader_loop, args=(app,), daemon=True)
    reader.start()
    send_cmd({"op": "ready"})
    Gtk.main()


if __name__ == "__main__":
    main()
