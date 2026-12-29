#!/usr/bin/python3
"""The window of a script, drawn by AppKit, driven over a pipe.

This is the helper of a Mac, and it speaks the same protocol as the Linux GTK
helper (`ahk-gui.py`): one line of JSON in, one line of JSON out.

    in   {"op": "window", "title": "ahk-gui-probe"}
    out  {"ok": true}

Why a helper at all: the language crate does no I/O and holds no toolkit, so
the window is created here by a separate process and the runner talks to it
over standard input and output. The pipe is read on a background thread and
each command is dispatched once onto `NSOperationQueue.mainQueue()`, because
AppKit windows and controls belong to the main thread.

Screen coordinates in AutoHotkey and CoreGraphics use top-left origin relative
to the primary display, whereas AppKit uses bottom-left origin. Conversions
are handled in `the_place_of_the_window` and `the_window_is_moved`.
"""

import json
import sys
import threading

import objc
from AppKit import (
    NSAlert,
    NSAlertFirstButtonReturn,
    NSAlertStyleCritical,
    NSAlertStyleInformational,
    NSAlertStyleWarning,
    NSApp,
    NSApplication,
    NSApplicationActivationPolicyRegular,
    NSBackingStoreBuffered,
    NSBezelStyleRounded,
    NSBox,
    NSButton,
    NSButtonTypeRadio,
    NSButtonTypeSwitch,
    NSColor,
    NSControlStateValueMixed,
    NSControlStateValueOff,
    NSControlStateValueOn,
    NSDatePicker,
    NSFloatingWindowLevel,
    NSFont,
    NSImage,
    NSImageNameCaution,
    NSImageNameInfo,
    NSIndexSet,
    NSMakeRect,
    NSMenu,
    NSMenuItem,
    NSMutableIndexSet,
    NSNormalWindowLevel,
    NSOutlineView,
    NSPanel,
    NSPopUpButton,
    NSProgressIndicator,
    NSScreen,
    NSScrollView,
    NSSlider,
    NSStackView,
    NSStepper,
    NSTableColumn,
    NSTableView,
    NSTabView,
    NSTabViewItem,
    NSTextField,
    NSUserInterfaceLayoutOrientationVertical,
    NSViewHeightSizable,
    NSViewWidthSizable,
    NSWindow,
    NSWindowStyleMaskBorderless,
    NSWindowStyleMaskClosable,
    NSWindowStyleMaskMiniaturizable,
    NSWindowStyleMaskResizable,
    NSWindowStyleMaskTitled,
)
from Foundation import NSObject, NSOperationQueue

state = {
    "window": None,
    "box": None,
    "controls": [],
    "next_id": 1,
    "events": None,
    "cues": {},
    "message_handlers": {},
    "targets": [],
    "second_values": {},
    "list_views": {},
    "tree_views": {},
    "tab_pages": {},
    "menubar": None,
    "menubar_items": [],
    "tooltip": None,
    "tip_no": 0,
    "pic_paths": {},
    "multi_listboxes": {},
    "radio_groups": [],
    "last_kind": None,
    "hidden_controls": set(),
    "margin_x": 12,
    "margin_y": 6,
    "back_color": None,
    "font": None,
}

THE_HEIGHT = 24
THE_GAP = 6
THE_MARGIN = 12
THE_WIDTH = 320


def answer(what):
    """Write one line of JSON on the output of the helper."""
    sys.stdout.write(json.dumps(what) + "\n")
    sys.stdout.flush()


def an_event(name):
    """Write one event line to the watched events file, if configured."""
    path = state.get("events")
    if not path:
        return
    try:
        with open(path, "a", encoding="utf-8") as handle:
            handle.write(name + "\n")
    except OSError:
        pass


class TheTarget(NSObject):
    """Objective-C action target forwarding clicks and menu activations to Python."""

    def initWithCallback_(self, callback):
        self = objc.super(TheTarget, self).init()
        if self is None:
            return None
        self.callback = callback
        return self

    def clicked_(self, sender):
        self.callback()


def the_target_of(callback):
    """Create and retain an Objective-C target invoking `callback`."""
    target = TheTarget.alloc().initWithCallback_(callback)
    state["targets"].append(target)
    return target


class TableDataSource(NSObject):
    """Simple `NSTableViewDataSource` backed by a Python list of row lists."""

    def initWithRows_(self, rows):
        self = objc.super(TableDataSource, self).init()
        if self is None:
            return None
        self.rows = rows
        return self

    def numberOfRowsInTableView_(self, table_view):
        return len(self.rows)

    def tableView_objectValueForTableColumn_row_(self, table_view, column, row):
        try:
            col_idx = int(column.identifier())
        except Exception:
            col_idx = 0
        if 0 <= row < len(self.rows) and 0 <= col_idx < len(self.rows[row]):
            return self.rows[row][col_idx]
        return ""


class TreeNode(NSObject):
    """Objective-C node wrapper for `NSOutlineView` items."""

    def initWithItemId_text_(self, item_id, text):
        self = objc.super(TreeNode, self).init()
        if self is None:
            return None
        self.item_id = item_id
        self.text = text
        self.children = []
        return self


class OutlineDataSource(NSObject):
    """Simple `NSOutlineViewDataSource` backed by `TreeNode` instances."""

    def initWithRoots_(self, roots):
        self = objc.super(OutlineDataSource, self).init()
        if self is None:
            return None
        self.roots = roots
        return self

    def outlineView_numberOfChildrenOfItem_(self, outline_view, item):
        if item is None:
            return len(self.roots)
        return len(item.children)

    def outlineView_child_ofItem_(self, outline_view, index, item):
        seq = self.roots if item is None else item.children
        return seq[index]

    def outlineView_isItemExpandable_(self, outline_view, item):
        return bool(item is not None and len(item.children) > 0)

    def outlineView_objectValueForTableColumn_byItem_(self, outline_view, column, item):
        return item.text if item is not None else ""


def primary_screen_height():
    """Height in points of the primary display (screen 0 in AppKit)."""
    screens = NSScreen.screens()
    if screens and len(screens) > 0:
        return screens[0].frame().size.height
    screen = NSScreen.mainScreen()
    return screen.frame().size.height if screen is not None else 0.0


def _split_list_items(text):
    if not text:
        return []
    sep = "\n" if "\n" in text else "|"
    return [item for item in text.split(sep) if item != ""]


_NAMED_COLORS = {
    "black": (0.0, 0.0, 0.0),
    "silver": (0.753, 0.753, 0.753),
    "gray": (0.502, 0.502, 0.502),
    "white": (1.0, 1.0, 1.0),
    "maroon": (0.502, 0.0, 0.0),
    "red": (1.0, 0.0, 0.0),
    "purple": (0.502, 0.0, 0.502),
    "fuchsia": (1.0, 0.0, 1.0),
    "green": (0.0, 0.502, 0.0),
    "lime": (0.0, 1.0, 0.0),
    "olive": (0.502, 0.502, 0.0),
    "yellow": (1.0, 1.0, 0.0),
    "navy": (0.0, 0.0, 0.502),
    "blue": (0.0, 0.0, 1.0),
    "teal": (0.0, 0.502, 0.502),
    "aqua": (0.0, 1.0, 1.0),
}


def _parse_nscolor(spec):
    col = str(spec or "").strip()
    if not col or col.lower() == "default":
        return None
    low = col.lower()
    if low in _NAMED_COLORS:
        r, g, b = _NAMED_COLORS[low]
        return NSColor.colorWithCalibratedRed_green_blue_alpha_(r, g, b, 1.0)
    if low.startswith("0x"):
        hex_str = col[2:]
    elif col.startswith("#"):
        hex_str = col[1:]
    else:
        hex_str = col
    if len(hex_str) == 3 and all(c in "0123456789abcdefABCDEF" for c in hex_str):
        hex_str = "".join(c * 2 for c in hex_str)
    if len(hex_str) == 6 and all(c in "0123456789abcdefABCDEF" for c in hex_str):
        r = int(hex_str[0:2], 16) / 255.0
        g = int(hex_str[2:4], 16) / 255.0
        b = int(hex_str[4:6], 16) / 255.0
        return NSColor.colorWithCalibratedRed_green_blue_alpha_(r, g, b, 1.0)
    return None


def _selected_indices_from_table(table):
    """Return sorted 0-based selected row indices from an NSTableView."""
    indices = []
    try:
        idx_set = table.selectedRowIndexes()
        if idx_set is not None and idx_set.count() > 0:
            cur = idx_set.firstIndex()
            while cur != objc.NSNotFound and cur < 0x7FFF_FFFF:
                indices.append(int(cur))
                cur = idx_set.indexGreaterThanIndex_(cur)
    except Exception:
        pass
    if not indices:
        try:
            row = int(table.selectedRow())
            if row >= 0:
                indices.append(row)
        except Exception:
            pass
    return sorted(set(indices))


def _make_index_set(indices):
    """Build an NSIndexSet containing all non-negative integer `indices`."""
    mutable = NSMutableIndexSet.indexSet()
    for idx in indices:
        if idx >= 0:
            mutable.addIndex_(idx)
    return mutable


def _radio_select_in_group(number):
    """Select radio `number` and clear sibling radios in its group."""
    for grp in state.get("radio_groups", []):
        if number in grp:
            for item_id in grp:
                _k, btn = the_control_of(item_id)
                if btn is not None and hasattr(btn, "setState_"):
                    btn.setState_(
                        NSControlStateValueOn if item_id == number else NSControlStateValueOff
                    )
            return
    _k, btn = the_control_of(number)
    if btn is not None and hasattr(btn, "setState_"):
        btn.setState_(NSControlStateValueOn)


def the_class_of(kind):
    """Win32/AHK v2 class name corresponding to a control kind."""
    if kind == "Text":
        return "Static"
    if kind in ("CheckBox", "Radio", "GroupBox"):
        return "Button"
    if kind == "ListBox":
        return "ListBox"
    if kind in ("DropDownList", "DDL", "ComboBox"):
        return "ComboBox"
    if kind == "StatusBar":
        return "msctls_statusbar32"
    if kind == "ListView":
        return "SysListView32"
    if kind == "TreeView":
        return "SysTreeView32"
    if kind == "UpDown":
        return "msctls_updown32"
    if kind == "Slider":
        return "msctls_trackbar32"
    if kind == "Progress":
        return "msctls_progress32"
    if kind == "DateTime":
        return "SysDateTimePick32"
    if kind == "MonthCal":
        return "SysMonthCal32"
    if kind == "Hotkey":
        return "msctls_hotkey32"
    if kind == "Link":
        return "SysLink"
    if kind in ("Pic", "Picture"):
        return "Static"
    if kind in ("Tab", "Tab2", "Tab3"):
        return "SysTabControl32"
    return kind


def the_classnn_of(number):
    """ClassNN name counted per v2 class (e.g. `Static1`, `Edit1`, `Button1`)."""
    seen = {}
    for held, kind, _control in state["controls"]:
        held_class = the_class_of(kind)
        seen[held_class] = seen.get(held_class, 0) + 1
        if held == number:
            return "%s%d" % (held_class, seen[held_class])
    return None


def the_control_of(number):
    """Return `(kind, control)` for a control id, or `(None, None)`."""
    for held, kind, control in state["controls"]:
        if held == number:
            return kind, control
    return None, None


def the_text_of_a_control(number, kind, control):
    """Read the display text of any control."""
    if kind in ("Button", "CheckBox", "Radio", "GroupBox"):
        return control.title()
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        indices = _selected_indices_from_table(ml["table"])
        return "|".join(
            ml["rows"][i][0] for i in indices if 0 <= i < len(ml["rows"])
        )
    if kind in ("DropDownList", "DDL", "ComboBox", "ListBox"):
        index = control.indexOfSelectedItem()
        if index < 0:
            return ""
        return control.itemAtIndex_(index).title()
    if kind in ("Tab", "Tab2", "Tab3"):
        selected = control.selectedTabViewItem()
        return selected.label() if selected is not None else ""
    if kind in ("Pic", "Picture"):
        return state.get("pic_paths", {}).get(number, "")
    if kind in ("ListView", "TreeView"):
        return ""
    if kind in ("Slider", "Progress", "UpDown"):
        return str(int(round(control.doubleValue())))
    if kind in ("DateTime", "MonthCal"):
        return str(control.dateValue())
    return control.stringValue()


def the_window(title):
    """Create (or replace) the script's window without showing it."""
    if state["window"] is not None:
        state["window"].close()
    window = NSWindow.alloc().initWithContentRect_styleMask_backing_defer_(
        NSMakeRect(0, 0, THE_WIDTH, 180),
        NSWindowStyleMaskTitled
        | NSWindowStyleMaskClosable
        | NSWindowStyleMaskMiniaturizable
        | NSWindowStyleMaskResizable,
        NSBackingStoreBuffered,
        False,
    )
    window.setTitle_(title)
    window.setReleasedWhenClosed_(False)
    box = NSStackView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 180))
    box.setOrientation_(NSUserInterfaceLayoutOrientationVertical)
    box.setAlignment_(0)
    box.setSpacing_(THE_GAP)
    box.setAutoresizingMask_(NSViewWidthSizable | NSViewHeightSizable)
    window.contentView().addSubview_(box)
    state["window"] = window
    state["box"] = box
    state["controls"] = []
    state["next_id"] = 1
    state["list_views"] = {}
    state["tree_views"] = {}
    state["tab_pages"] = {}
    state["second_values"] = {}
    state["pic_paths"] = {}
    state["multi_listboxes"] = {}
    state["radio_groups"] = []
    state["last_kind"] = None
    state["hidden_controls"] = set()
    state["margin_x"] = THE_MARGIN
    state["margin_y"] = THE_GAP
    state["back_color"] = None
    state["font"] = None
    answer({"ok": True})


def the_window_grows():
    """Resize the window height to fit all added controls."""
    window = state["window"]
    if window is None:
        return
    margin_x = state.get("margin_x", THE_MARGIN)
    margin_y = state.get("margin_y", THE_GAP)
    total_h = margin_y * 2
    for n, kind, _c in state["controls"]:
        if kind in ("ListView", "TreeView", "Tab", "Tab2", "Tab3") or n in state.get("multi_listboxes", {}):
            row_h = 120
        elif kind == "GroupBox":
            row_h = 60
        else:
            row_h = THE_HEIGHT
        total_h += row_h + margin_y
    frame = window.frame()
    window.setFrame_display_(
        NSMakeRect(frame.origin.x, frame.origin.y, frame.size.width, max(total_h, 60)),
        True,
    )
    state["box"].setFrame_(
        NSMakeRect(
            margin_x,
            margin_y,
            max(frame.size.width - margin_x * 2, 40),
            max(total_h - margin_y * 2, 20),
        )
    )


def the_show():
    """Show and activate the script window."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window to show"})
        return
    NSApp.activateIgnoringOtherApps_(True)
    state["window"].makeKeyAndOrderFront_(None)
    answer({"ok": True})


def the_hide():
    """Hide the script window without destroying it."""
    if state["window"] is not None:
        state["window"].orderOut_(None)
    answer({"ok": True})


def the_destroy():
    """Close and reset the script window."""
    if state["window"] is not None:
        state["window"].close()
    state["window"] = None
    state["box"] = None
    state["controls"] = []
    state["next_id"] = 1
    state["list_views"] = {}
    state["tree_views"] = {}
    state["tab_pages"] = {}
    state["second_values"] = {}
    state["pic_paths"] = {}
    state["multi_listboxes"] = {}
    state["radio_groups"] = []
    state["last_kind"] = None
    state["hidden_controls"] = set()
    state["margin_x"] = THE_MARGIN
    state["margin_y"] = THE_GAP
    state["back_color"] = None
    state["font"] = None
    answer({"ok": True})


def the_show_opts(x, y, width, height, hide, mode, centered):
    """Show/hide/place the window with `Gui.Show` options."""
    window = state.get("window")
    if window is None:
        answer({"ok": False, "error": "there is no window to show"})
        return
    cur_x, cur_y, cur_w, cur_h = the_place_of_the_window()
    nw = max(int(width), 1) if (width is not None and int(width) > 0) else cur_w
    nh = max(int(height), 1) if (height is not None and int(height) > 0) else cur_h
    nx = cur_x if x is None else int(x)
    ny = cur_y if y is None else int(y)
    screen_h = primary_screen_height()
    if centered and any(centered):
        screens = NSScreen.screens()
        screen_w = screens[0].frame().size.width if screens and len(screens) > 0 else 0.0
        if centered[0] and screen_w > 0:
            nx = int((screen_w - nw) / 2.0)
        if len(centered) > 1 and centered[1] and screen_h > 0:
            ny = int((screen_h - nh) / 2.0)
    bottom = screen_h - ny - nh
    window.setFrame_display_(NSMakeRect(nx, bottom, nw, nh), True)
    if hide:
        window.orderOut_(None)
    else:
        mode_low = (mode or "").lower()
        NSApp.activateIgnoringOtherApps_(True)
        window.makeKeyAndOrderFront_(None)
        if mode_low == "minimize":
            window.miniaturize_(None)
        elif mode_low == "maximize":
            window.zoom_(None)
        elif mode_low == "restore":
            window.deminiaturize_(None)
            window.makeKeyAndOrderFront_(None)
    answer({"ok": True})


def the_title(setting):
    """Read or set the window title."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if setting is not None:
        state["window"].setTitle_(setting)
    answer({"ok": True, "title": state["window"].title()})


def the_control(kind, text, opts=None):
    """Add a control to the window and return its id and ClassNN."""
    if state["box"] is None:
        answer({"ok": False, "error": "there is no window to add a control to"})
        return
    opts = opts or {}
    from_options = bool(opts.get("from_options", False))
    multi = bool(opts.get("multi", False))
    group = bool(opts.get("group", False))
    disabled = bool(opts.get("disabled", False))
    hidden = bool(opts.get("hidden", False))
    readonly = bool(opts.get("readonly", False))
    checked_opt = opts.get("checked")
    choose_opt = opts.get("choose")
    w_opt = opts.get("w")
    h_opt = opts.get("h")

    number = state["next_id"]
    if kind == "Edit":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(not readonly)
        control.setBezeled_(True)
        control.setDrawsBackground_(True)
    elif kind == "Button":
        control = NSButton.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setTitle_(text)
        control.setBezelStyle_(NSBezelStyleRounded)
    elif kind == "Text":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
        control.setSelectable_(False)
    elif kind == "CheckBox":
        control = NSButton.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setTitle_(text)
        control.setButtonType_(NSButtonTypeSwitch)
        control.setAllowsMixedState_(True)
        if checked_opt is not None:
            if int(checked_opt) < 0:
                control.setState_(NSControlStateValueMixed)
            elif checked_opt:
                control.setState_(NSControlStateValueOn)
            else:
                control.setState_(NSControlStateValueOff)
    elif kind == "Radio":
        control = NSButton.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setTitle_(text)
        control.setButtonType_(NSButtonTypeRadio)
        groups = state.setdefault("radio_groups", [])
        if group or state.get("last_kind") != "Radio" or not groups:
            groups.append([number])
        else:
            groups[-1].append(number)
        control.setTarget_(
            the_target_of(lambda n=number: (_radio_select_in_group(n), an_event("click:%d" % n)))
        )
        control.setAction_("clicked:")
    elif kind == "GroupBox":
        control = NSBox.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 60))
        control.setTitle_(text)
    elif kind == "StatusBar":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
    elif kind in ("DropDownList", "DDL", "ComboBox", "ListBox"):
        if kind == "DDL":
            kind = "DropDownList"
        items = _split_list_items(text)
        if kind == "ListBox" and multi:
            scroll = NSScrollView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
            table = NSTableView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
            table.setHeaderView_(None)
            table.setAllowsMultipleSelection_(True)
            col = NSTableColumn.alloc().initWithIdentifier_("0")
            col.setWidth_(THE_WIDTH - 20)
            table.addTableColumn_(col)
            rows = [[item] for item in items]
            ds = TableDataSource.alloc().initWithRows_(rows)
            table.setDataSource_(ds)
            scroll.setDocumentView_(table)
            scroll.setHasVerticalScroller_(True)
            if choose_opt is not None and 1 <= int(choose_opt) <= len(rows):
                table.selectRowIndexes_byExtendingSelection_(
                    NSIndexSet.indexSetWithIndex_(int(choose_opt) - 1), False
                )
            state["multi_listboxes"][number] = {
                "table": table,
                "data_source": ds,
                "rows": rows,
            }
            control = scroll
        else:
            control = NSPopUpButton.alloc().initWithFrame_(
                NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT)
            )
            for item in items:
                control.addItemWithTitle_(item)
            if choose_opt is not None and 1 <= int(choose_opt) <= control.numberOfItems():
                control.selectItemAtIndex_(int(choose_opt) - 1)
    elif kind == "Link":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
    elif kind == "Hotkey":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(True)
        control.setBezeled_(True)
    elif kind in ("Pic", "Picture"):
        kind = "Pic"
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
        state["pic_paths"][number] = text
    elif kind == "ListView":
        if from_options:
            headers = [h for h in text.split("\n") if h]
        else:
            headers = [h for h in text.split("\n") if h] or ["Column1"]
        scroll = NSScrollView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
        table = NSTableView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
        table.setAllowsMultipleSelection_(True)
        for idx, header in enumerate(headers):
            col = NSTableColumn.alloc().initWithIdentifier_(str(idx))
            col.headerCell().setStringValue_(header)
            col.setWidth_(max(80, THE_WIDTH // max(len(headers), 1)))
            table.addTableColumn_(col)
        rows = []
        ds = TableDataSource.alloc().initWithRows_(rows)
        table.setDataSource_(ds)
        scroll.setDocumentView_(table)
        scroll.setHasVerticalScroller_(True)
        state["list_views"][number] = {
            "table": table,
            "data_source": ds,
            "rows": rows,
            "headers": list(headers),
            "columns": len(headers),
            "selected": set(),
        }
        control = scroll
    elif kind == "TreeView":
        scroll = NSScrollView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
        outline = NSOutlineView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
        col = NSTableColumn.alloc().initWithIdentifier_("0")
        col.headerCell().setStringValue_(text or "Tree")
        col.setWidth_(THE_WIDTH - 20)
        outline.addTableColumn_(col)
        outline.setOutlineTableColumn_(col)
        roots = []
        ds = OutlineDataSource.alloc().initWithRoots_(roots)
        outline.setDataSource_(ds)
        scroll.setDocumentView_(outline)
        scroll.setHasVerticalScroller_(True)
        state["tree_views"][number] = {
            "outline": outline,
            "data_source": ds,
            "roots": roots,
            "next": 1,
            "by_id": {},
            "selected": 0,
        }
        control = scroll
    elif kind in ("Tab", "Tab2", "Tab3"):
        kind = "Tab"
        control = NSTabView.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, 120))
        labels = [item for item in text.split("\n") if item] or ["Tab1"]
        for idx, label in enumerate(labels):
            tab_item = NSTabViewItem.alloc().initWithIdentifier_(str(idx + 1))
            tab_item.setLabel_(label)
            control.addTabViewItem_(tab_item)
        state["tab_pages"][number] = 1
    elif kind == "Slider":
        control = NSSlider.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setMinValue_(0.0)
        control.setMaxValue_(100.0)
        try:
            control.setDoubleValue_(float(text))
        except ValueError:
            control.setDoubleValue_(0.0)
    elif kind == "Progress":
        control = NSProgressIndicator.alloc().initWithFrame_(
            NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT)
        )
        control.setIndeterminate_(False)
        control.setMinValue_(0.0)
        control.setMaxValue_(100.0)
        try:
            control.setDoubleValue_(float(text))
        except ValueError:
            control.setDoubleValue_(0.0)
    elif kind == "UpDown":
        control = NSStepper.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setMinValue_(0.0)
        control.setMaxValue_(100.0)
        try:
            control.setDoubleValue_(float(text))
        except ValueError:
            control.setDoubleValue_(0.0)
    elif kind in ("DateTime", "MonthCal"):
        control = NSDatePicker.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
    else:
        answer({"ok": False, "error": "%s is not a kind of control" % kind})
        return

    state["next_id"] += 1
    state["last_kind"] = kind
    if disabled and hasattr(control, "setEnabled_"):
        control.setEnabled_(False)
    if (w_opt is not None and int(w_opt) > 0) or (h_opt is not None and int(h_opt) > 0):
        cur_size = control.frame().size
        nw = int(w_opt) if (w_opt is not None and int(w_opt) > 0) else cur_size.width
        nh = int(h_opt) if (h_opt is not None and int(h_opt) > 0) else cur_size.height
        control.setFrameSize_(NSMakeRect(0, 0, nw, nh).size)
    the_font_applies(control)
    state["controls"].append((number, kind, control))
    state["box"].addArrangedSubview_(control)
    if kind == "Radio" and checked_opt:
        _radio_select_in_group(number)
    if hidden:
        state.setdefault("hidden_controls", set()).add(number)
        control.setHidden_(True)
    the_window_grows()
    if kind == "Button":
        control.setTarget_(the_target_of(lambda n=number: an_event("click:%d" % n)))
        control.setAction_("clicked:")
    answer({"ok": True, "id": number, "classnn": the_classnn_of(number)})


def the_controls():
    """Return every control's ClassNN, one per line (`WinGetControls`)."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    seen = {}
    names = []
    for _number, kind, _control in state["controls"]:
        held = the_class_of(kind)
        seen[held] = seen.get(held, 0) + 1
        names.append("%s%d" % (held, seen[held]))
    answer({"ok": True, "value": "\n".join(names)})


def the_text_of_all():
    """Return the text of every control separated by newlines (`WinGetText`)."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    parts = []
    for number, kind, control in state["controls"]:
        if kind in ("UpDown", "Slider", "Progress", "MonthCal", "Hotkey"):
            continue
        parts.append(the_text_of_a_control(number, kind, control))
        parts.append("\n")
    answer({"ok": True, "value": "".join(parts)})


def the_value(number, text):
    """Read or write a control's value/text."""
    kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if text is None:
        answer({"ok": True, "value": the_text_of_a_control(number, kind, control)})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        try:
            index = int(text)
        except ValueError:
            index = 0
        if index <= 0:
            ml["table"].deselectAll_(None)
        elif index <= len(ml["rows"]):
            ml["table"].selectRowIndexes_byExtendingSelection_(
                NSIndexSet.indexSetWithIndex_(index - 1), True
            )
    elif kind in ("DropDownList", "ComboBox", "ListBox"):
        try:
            index = int(text)
        except ValueError:
            index = 0
        control.selectItemAtIndex_(index - 1 if 0 < index <= control.numberOfItems() else -1)
    elif kind == "Tab":
        try:
            index = int(text)
        except ValueError:
            index = 1
        if 1 <= index <= control.numberOfTabViewItems():
            control.selectTabViewItemAtIndex_(index - 1)
            state["tab_pages"][number] = index
    elif kind == "CheckBox":
        if text == "-1":
            control.setState_(NSControlStateValueMixed)
        elif text == "1":
            control.setState_(NSControlStateValueOn)
        elif text == "0":
            control.setState_(NSControlStateValueOff)
        else:
            control.setTitle_(text)
    elif kind == "Radio":
        if text == "1":
            _radio_select_in_group(number)
        elif text == "0":
            control.setState_(NSControlStateValueOff)
        else:
            control.setTitle_(text)
    elif kind in ("Button", "GroupBox"):
        control.setTitle_(text)
    elif kind in ("Slider", "Progress", "UpDown"):
        try:
            control.setDoubleValue_(float(text))
        except ValueError:
            pass
    elif kind in ("ListView", "TreeView", "DateTime", "MonthCal"):
        pass
    else:
        control.setStringValue_(text)
    answer({"ok": True, "value": text})


def the_flag(number, name, setting):
    """Read or write `enabled` / `visible` flags of a control."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if name == "enabled":
        if setting is not None and hasattr(control, "setEnabled_"):
            control.setEnabled_(bool(setting))
        enabled = control.isEnabled() if hasattr(control, "isEnabled") else True
        answer({"ok": True, "value": 1 if enabled else 0})
    elif name == "visible":
        if setting is not None:
            control.setHidden_(not setting)
        answer({"ok": True, "value": 0 if control.isHidden() else 1})
    else:
        answer({"ok": False, "error": "%s is not a flag of a control" % name})


def the_checked(number, setting, value_setting=None):
    """Read or write a CheckBox/Radio checked state (`0`, `1`, or `-1`)."""
    kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if kind not in ("CheckBox", "Radio"):
        answer({"ok": False, "error": "%s%d is not a check box" % (kind, number)})
        return
    if value_setting is not None:
        v = int(value_setting)
        if v < 0 and kind == "CheckBox":
            control.setAllowsMixedState_(True)
            control.setState_(NSControlStateValueMixed)
        elif v != 0:
            if kind == "Radio":
                _radio_select_in_group(number)
            else:
                control.setState_(NSControlStateValueOn)
        else:
            control.setState_(NSControlStateValueOff)
    elif setting is not None:
        if setting:
            if kind == "Radio":
                _radio_select_in_group(number)
            else:
                control.setState_(NSControlStateValueOn)
        else:
            control.setState_(NSControlStateValueOff)
    st = control.state()
    if kind == "CheckBox" and st == NSControlStateValueMixed:
        val = -1
    elif st == NSControlStateValueOn:
        val = 1
    else:
        val = 0
    answer({"ok": True, "value": val})


def the_state_of(classnn, what, on):
    """Set `enabled` or `visible` on a control identified by ClassNN."""
    wanted = classnn.strip().lower()
    for number, _kind, control in state["controls"]:
        if (the_classnn_of(number) or "").lower() != wanted:
            continue
        if what == "enabled":
            if hasattr(control, "setEnabled_"):
                control.setEnabled_(bool(on))
        else:
            control.setHidden_(not on)
        answer({"ok": True})
        return
    answer({"ok": False, "error": "there is no control named %s" % classnn})


def the_number_named(classnn):
    """Resolve a control's ClassNN to its numeric id (`ControlGetHwnd`)."""
    wanted = classnn.strip().lower()
    for number, _kind, _control in state["controls"]:
        if (the_classnn_of(number) or "").lower() == wanted:
            answer({"ok": True, "value": number})
            return
    answer({"ok": False, "error": "there is no control named %s" % classnn})


def the_classnn_of_a_control(number):
    """Resolve a control's numeric id to its ClassNN."""
    name = the_classnn_of(number)
    if name is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    answer({"ok": True, "value": name})


def the_focused():
    """Return the ClassNN of the currently focused control, or empty string."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    held = state["window"].firstResponder()
    for number, _kind, control in state["controls"]:
        if control is held:
            answer({"ok": True, "value": the_classnn_of(number)})
            return
        if hasattr(control, "currentEditor") and control.currentEditor() is held:
            answer({"ok": True, "value": the_classnn_of(number)})
            return
    answer({"ok": True, "value": ""})


def the_focus(number):
    """Focus a control of the window."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if state["window"] is not None:
        state["window"].makeKeyAndOrderFront_(None)
        state["window"].makeFirstResponder_(control)
    answer({"ok": True, "value": 1})


def the_size(number, width, height):
    """Resize a control."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if width > 0 and height > 0:
        control.setFrameSize_(NSMakeRect(0, 0, width, height).size)
    answer({"ok": True, "value": [width, height]})


def the_place_of_the_window():
    """Return `[x, y, w, h]` in top-left global display coordinates."""
    window = state["window"]
    if window is None:
        return None
    frame = window.frame()
    screen_h = primary_screen_height()
    top = screen_h - (frame.origin.y + frame.size.height)
    return [int(round(frame.origin.x)), int(round(top)), int(round(frame.size.width)), int(round(frame.size.height))]


def the_window_is_moved(x, y, width, height):
    """Move/resize the window using top-left global display coordinates."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    cur_x, cur_y, cur_w, cur_h = the_place_of_the_window()
    nx = cur_x if x is None else x
    ny = cur_y if y is None else y
    nw = cur_w if width is None else width
    nh = cur_h if height is None else height
    screen_h = primary_screen_height()
    bottom = screen_h - ny - nh
    window.setFrame_display_(NSMakeRect(nx, bottom, max(nw, 1), max(nh, 1)), True)
    answer({"ok": True})


def the_geometry():
    """Return the window's top-left global geometry (`GetPos`)."""
    place = the_place_of_the_window()
    if place is None:
        answer({"ok": False, "error": "there is no window"})
        return
    answer({"ok": True, "value": place})


def the_option(name, on):
    """Apply a window option (`AlwaysOnTop`, `Resize`, `Caption`, etc.)."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    low = name.lower()
    if low == "alwaysontop":
        window.setLevel_(NSFloatingWindowLevel if on else NSNormalWindowLevel)
    elif low == "resize":
        style = window.styleMask()
        style = (style | NSWindowStyleMaskResizable) if on else (style & ~NSWindowStyleMaskResizable)
        window.setStyleMask_(style)
    elif low == "caption":
        style = window.styleMask()
        style = (style | NSWindowStyleMaskTitled) if on else (style & ~NSWindowStyleMaskTitled)
        window.setStyleMask_(style)
    elif low == "disabled":
        window.setIgnoresMouseEvents_(bool(on))
        if on:
            window.resignKeyWindow()
    elif low == "activate":
        NSApp.activateIgnoringOtherApps_(True)
        window.makeKeyAndOrderFront_(None)
    elif low == "minimize":
        window.miniaturize_(None)
    elif low == "maximize":
        window.zoom_(None)
    elif low == "restore":
        window.deminiaturize_(None)
        window.makeKeyAndOrderFront_(None)
    elif low == "close":
        window.performClose_(None)
    elif low == "redraw":
        window.display()
    elif low == "clickthrough":
        window.setIgnoresMouseEvents_(bool(on))
    elif low == "movebottom":
        window.orderBack_(None)
    elif low in ("dpiresize", "dpiscale"):
        state[low] = bool(on)
    else:
        answer({"ok": False, "error": "%s is not an option of the window" % name})
        return
    answer({"ok": True})


def the_region(spec):
    """Apply a CoreAnimation CAShapeLayer mask to the script's NSWindow."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    view = window.contentView()
    if view is None:
        answer({"ok": True})
        return
    view.setWantsLayer_(True)
    layer = view.layer()
    if layer is None or not spec or spec.get("kind") == "clear":
        if layer is not None:
            layer.setMask_(None)
        window.setOpaque_(True)
        answer({"ok": True})
        return
    try:
        import Quartz
        kind = spec.get("kind")
        path = Quartz.CGPathCreateMutable()
        if kind == "rect":
            x, y = float(spec.get("x", 0)), float(spec.get("y", 0))
            w, h = max(1.0, float(spec.get("width", 1))), max(1.0, float(spec.get("height", 1)))
            rw = min(float(spec.get("round_w", 0)) / 2.0, w / 2.0)
            rh = min(float(spec.get("round_h", 0)) / 2.0, h / 2.0)
            rect = Quartz.CGRectMake(x, y, w, h)
            if rw > 0.0 and rh > 0.0:
                Quartz.CGPathAddRoundedRect(path, None, rect, rw, rh)
            else:
                Quartz.CGPathAddRect(path, None, rect)
        elif kind == "ellipse":
            x, y = float(spec.get("x", 0)), float(spec.get("y", 0))
            w, h = max(1.0, float(spec.get("width", 1))), max(1.0, float(spec.get("height", 1)))
            Quartz.CGPathAddEllipseInRect(path, None, Quartz.CGRectMake(x, y, w, h))
        elif kind == "polygon":
            pts = spec.get("points") or []
            if len(pts) >= 3:
                Quartz.CGPathMoveToPoint(path, None, float(pts[0][0]), float(pts[0][1]))
                for pt in pts[1:]:
                    Quartz.CGPathAddLineToPoint(path, None, float(pt[0]), float(pt[1]))
                Quartz.CGPathCloseSubpath(path)
        mask = Quartz.CAShapeLayer.layer()
        mask.setPath_(path)
        layer.setMask_(mask)
        window.setOpaque_(False)
        window.setBackgroundColor_(NSColor.clearColor())
    except Exception:
        pass
    answer({"ok": True})


def the_trans_color(color):
    """Toggle transparent NSWindow background for WinSetTransColor."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if not color or color.lower() == "off":
        window.setOpaque_(True)
        window.setBackgroundColor_(NSColor.windowBackgroundColor())
    else:
        window.setOpaque_(False)
        window.setBackgroundColor_(NSColor.clearColor())
    answer({"ok": True})


def the_opacity(setting):
    """Read or write window opacity on AHK's 0..255 scale."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if setting is not None:
        window.setAlphaValue_(max(0.0, min(1.0, setting / 255.0)))
    answer({"ok": True, "value": int(round(window.alphaValue() * 255))})


def _the_caret_of(control):
    """Return the character index of the caret inside an `NSTextField`."""
    try:
        editor = control.currentEditor()
        if editor is None:
            return len(control.stringValue())
        return int(editor.selectedRange().location)
    except Exception:
        return len(control.stringValue()) if hasattr(control, "stringValue") else 0


def the_cursor(number):
    """Return the character position of the caret in an Edit control."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    answer({"ok": True, "value": _the_caret_of(control)})


def the_paste(number, text):
    """Insert `text` at the caret position of an Edit/Hotkey control."""
    kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if kind not in ("Edit", "Hotkey"):
        answer({"ok": False, "error": "%s%d is not an edit" % (kind, number)})
        return
    whole = control.stringValue()
    at = max(0, min(len(whole), _the_caret_of(control)))
    control.setStringValue_(whole[:at] + text + whole[at:])
    answer({"ok": True, "value": control.stringValue()})


def the_caret():
    """Return `{x, y}` of the active text caret in window client coordinates (`CaretGetPos`)."""
    window = state["window"]
    if window is None:
        answer({"ok": True, "value": None})
        return
    held = window.firstResponder()
    if held is None:
        answer({"ok": True, "value": None})
        return
    try:
        editor = held.currentEditor() if hasattr(held, "currentEditor") else held
        if editor is None or not hasattr(editor, "firstRectForCharacterRange_actualRange_"):
            answer({"ok": True, "value": None})
            return
        screen_rect = editor.firstRectForCharacterRange_actualRange_(editor.selectedRange(), None)
        if isinstance(screen_rect, tuple):
            screen_rect = screen_rect[0]
        win_rect = window.convertRectFromScreen_(screen_rect)
        content_h = window.contentView().frame().size.height
        x = int(round(win_rect.origin.x))
        y = int(round(content_h - (win_rect.origin.y + win_rect.size.height)))
        answer({"ok": True, "value": {"x": x, "y": y}})
    except Exception:
        answer({"ok": True, "value": None})


def the_selection(number):
    """Return the selected substring of a text control."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    try:
        editor = control.currentEditor()
        if editor is None:
            answer({"ok": True, "value": ""})
            return
        whole = control.stringValue()
        bounds = editor.selectedRange()
        answer({"ok": True, "value": whole[bounds.location : bounds.location + bounds.length]})
    except Exception:
        answer({"ok": True, "value": ""})


def the_lines(number):
    """Return the line count of a control's text (`EditGetLineCount`)."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    text = control.stringValue() if hasattr(control, "stringValue") else ""
    answer({"ok": True, "value": text.count("\n") + 1})


def the_control_pos(number):
    """Return `{x, y, w, h}` of a control relative to the window client area."""
    _kind, control = the_control_of(number)
    if control is None or state["window"] is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    content = state["window"].contentView()
    frame = control.convertRect_toView_(control.bounds(), content)
    content_h = content.frame().size.height
    top = content_h - (frame.origin.y + frame.size.height)
    answer(
        {
            "ok": True,
            "x": int(round(frame.origin.x)),
            "y": int(round(top)),
            "w": int(round(frame.size.width)),
            "h": int(round(frame.size.height)),
        }
    )


def the_list_shaped(number):
    """Return `(kind, control)` when `number` is a combo/list/DDL/Tab control."""
    for held, kind, control in state["controls"]:
        if held == number and kind in ("DropDownList", "ComboBox", "ListBox", "Tab"):
            return kind, control
    return None, None


def the_combo_items(number):
    """Return newline-joined items of a combo/list/DDL/Tab control."""
    kind, control = the_list_shaped(number)
    if control is None:
        answer({"ok": True, "value": "", "count": 0})
        return
    if kind == "Tab":
        items = [
            control.tabViewItemAtIndex_(idx).label()
            for idx in range(control.numberOfTabViewItems())
        ]
        answer({"ok": True, "value": "\n".join(items), "count": len(items)})
        return
    if number in state.get("multi_listboxes", {}):
        items = [r[0] for r in state["multi_listboxes"][number]["rows"]]
        answer({"ok": True, "value": "\n".join(items), "count": len(items)})
        return
    items = [control.itemAtIndex_(index).title() for index in range(control.numberOfItems())]
    answer({"ok": True, "value": "\n".join(items), "count": len(items)})


def the_combo_add(number, text):
    """Append an item to a combo/list/DDL control."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        ml["rows"].append([text])
        ml["table"].reloadData()
    else:
        control.addItemWithTitle_(text)
    answer({"ok": True})


def the_combo_select(number, wanted, by_text):
    """Select an item by 1-based index or text."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        rows = ml["rows"]
        if by_text:
            for at, row in enumerate(rows):
                if row[0] == wanted:
                    ml["table"].selectRowIndexes_byExtendingSelection_(
                        NSIndexSet.indexSetWithIndex_(at), True
                    )
                    answer({"ok": True, "value": at + 1})
                    return
            answer({"ok": False, "error": "there is no item named %s" % wanted})
            return
        try:
            index = int(wanted)
        except ValueError:
            index = 0
        if index <= 0:
            ml["table"].deselectAll_(None)
            answer({"ok": True, "value": 0})
            return
        if index > len(rows):
            answer({"ok": False, "error": "there is no item at %d" % index})
            return
        ml["table"].selectRowIndexes_byExtendingSelection_(
            NSIndexSet.indexSetWithIndex_(index - 1), True
        )
        answer({"ok": True, "value": index})
        return
    if by_text:
        for at in range(control.numberOfItems()):
            if control.itemAtIndex_(at).title() == wanted:
                control.selectItemAtIndex_(at)
                answer({"ok": True, "value": at + 1})
                return
        answer({"ok": False, "error": "there is no item named %s" % wanted})
        return
    try:
        index = int(wanted)
    except ValueError:
        index = 0
    if index <= 0:
        control.selectItemAtIndex_(-1)
        answer({"ok": True, "value": 0})
        return
    if index > control.numberOfItems():
        answer({"ok": False, "error": "there is no item at %d" % index})
        return
    control.selectItemAtIndex_(index - 1)
    answer({"ok": True, "value": index})


def the_combo_choice(number):
    """Return the selected item's 1-based index and text."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        indices = _selected_indices_from_table(ml["table"])
        if not indices:
            answer({"ok": True, "index": 0, "text": ""})
            return
        answer(
            {
                "ok": True,
                "index": indices[0] + 1,
                "text": ml["rows"][indices[0]][0],
            }
        )
        return
    index = control.indexOfSelectedItem()
    if index < 0:
        answer({"ok": True, "index": 0, "text": ""})
        return
    answer(
        {
            "ok": True,
            "index": index + 1,
            "text": the_text_of_a_control(number, kind, control),
        }
    )


def the_control_choice(number):
    """Return the 1-based index of the selected item in a list-shaped or Tab control."""
    kind, control = the_list_shaped(number)
    if control is None:
        answer({"ok": True, "index": 0})
        return
    if kind == "Tab":
        answer({"ok": True, "index": state["tab_pages"].get(number, 1)})
        return
    if number in state.get("multi_listboxes", {}):
        indices = _selected_indices_from_table(state["multi_listboxes"][number]["table"])
        answer({"ok": True, "index": indices[0] + 1 if indices else 0})
        return
    index = control.indexOfSelectedItem()
    answer({"ok": True, "index": 0 if index < 0 else index + 1})


def the_control_choices(number):
    """Return all chosen 1-based item indices of a multi-select ListBox (or single item)."""
    kind, control = the_list_shaped(number)
    if control is None:
        answer({"ok": True, "indices": []})
        return
    if number in state.get("multi_listboxes", {}):
        indices = _selected_indices_from_table(state["multi_listboxes"][number]["table"])
        answer({"ok": True, "indices": [idx + 1 for idx in indices]})
        return
    if kind == "Tab":
        idx = state["tab_pages"].get(number, 1)
        answer({"ok": True, "indices": [idx] if idx > 0 else []})
        return
    index = control.indexOfSelectedItem()
    answer({"ok": True, "indices": [index + 1] if index >= 0 else []})


def the_control_select(number, index):
    """Select an item of a list-shaped or Tab control by its 1-based index."""
    kind, control = the_list_shaped(number)
    if control is None:
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if kind == "Tab":
        pages = control.numberOfTabViewItems()
        if index < 1 or index > pages:
            answer({"ok": False, "error": "Invalid value."})
            return
        state["tab_pages"][number] = index
        control.selectTabViewItemAtIndex_(index - 1)
        answer({"ok": True, "value": index})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        if index <= 0:
            ml["table"].deselectAll_(None)
            answer({"ok": True, "value": 0})
            return
        if index > len(ml["rows"]):
            answer({"ok": False, "error": "there is no item at %d" % index})
            return
        ml["table"].selectRowIndexes_byExtendingSelection_(
            NSIndexSet.indexSetWithIndex_(index - 1), True
        )
        answer({"ok": True, "value": index})
        return
    if index <= 0:
        control.selectItemAtIndex_(-1)
        answer({"ok": True, "value": 0})
        return
    if index > control.numberOfItems():
        answer({"ok": False, "error": "there is no item at %d" % index})
        return
    control.selectItemAtIndex_(index - 1)
    answer({"ok": True, "value": index})


def the_combo_dropdown(number, show):
    """Open or dismiss the popup menu of an `NSPopUpButton`."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    try:
        if number in state.get("multi_listboxes", {}):
            pass
        elif show:
            control.performClick_(None)
        elif control.menu() is not None:
            control.menu().cancelTracking()
    except Exception:
        pass
    answer({"ok": True})


def the_combo_delete(number, wanted):
    """Remove an item by 1-based index or text."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if number in state.get("multi_listboxes", {}):
        ml = state["multi_listboxes"][number]
        rows = ml["rows"]
        try:
            idx = int(wanted)
            if 1 <= idx <= len(rows):
                rows.pop(idx - 1)
                ml["table"].reloadData()
                answer({"ok": True})
                return
        except ValueError:
            pass
        for at, row in enumerate(rows):
            if row[0] == wanted:
                rows.pop(at)
                ml["table"].reloadData()
                answer({"ok": True})
                return
        answer({"ok": False, "error": "there is no item named %s" % wanted})
        return
    try:
        idx = int(wanted)
        if 1 <= idx <= control.numberOfItems():
            control.removeItemAtIndex_(idx - 1)
            answer({"ok": True})
            return
    except ValueError:
        pass
    for at in range(control.numberOfItems()):
        if control.itemAtIndex_(at).title() == wanted:
            control.removeItemAtIndex_(at)
            answer({"ok": True})
            return
    answer({"ok": False, "error": "there is no item named %s" % wanted})


def the_combo_find(number, text):
    """Return 1-based index of the first matching item, or 0."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "%d is not a list-shaped control" % number})
        return
    if number in state.get("multi_listboxes", {}):
        for at, row in enumerate(state["multi_listboxes"][number]["rows"]):
            if row[0] == text:
                answer({"ok": True, "value": at + 1})
                return
        answer({"ok": True, "value": 0})
        return
    for at in range(control.numberOfItems()):
        if control.itemAtIndex_(at).title() == text:
            answer({"ok": True, "value": at + 1})
            return
    answer({"ok": True, "value": 0})


def the_status_text():
    """Return the text of the window's StatusBar."""
    for _number, kind, control in state["controls"]:
        if kind == "StatusBar":
            answer({"ok": True, "value": control.stringValue()})
            return
    answer({"ok": False, "error": "there is no status bar on the window"})


# --- ListView ops (NSTableView) -----------------------------------------

def _lv_selected_indices(lv):
    """Return sorted 0-based selected row indices of a ListView."""
    indices = _selected_indices_from_table(lv["table"])
    if indices:
        return indices
    sel = lv.get("selected", set())
    if isinstance(sel, int):
        return [sel] if sel >= 0 else []
    return sorted(i for i in sel if 0 <= i < len(lv["rows"]))


def _lv_rebuild_columns(lv):
    """Rebuild `NSTableColumn`s from `lv['headers']` and reload rows."""
    table = lv["table"]
    for col in list(table.tableColumns()):
        table.removeTableColumn_(col)
    headers = lv["headers"]
    lv["columns"] = len(headers)
    for idx, header in enumerate(headers):
        col = NSTableColumn.alloc().initWithIdentifier_(str(idx))
        col.headerCell().setStringValue_(header)
        col.setWidth_(max(80, THE_WIDTH // max(len(headers), 1)))
        table.addTableColumn_(col)
    table.reloadData()


def _lv_apply_row_options(lv, row_index, options):
    """Apply `Select`/`-Select`/`Focus` tokens to a 0-based ListView row."""
    if not options:
        return
    sel = lv.setdefault("selected", set())
    if isinstance(sel, int):
        sel = {sel} if sel >= 0 else set()
        lv["selected"] = sel
    changed = False
    for tok in str(options).lower().split():
        if tok in ("select", "+select", "sel", "+sel"):
            sel.add(row_index)
            changed = True
        elif tok in ("-select", "-sel"):
            sel.discard(row_index)
            changed = True
    if changed:
        lv["table"].selectRowIndexes_byExtendingSelection_(_make_index_set(sorted(sel)), False)


def _the_list_write_at(number, index, cells, options=""):
    """Insert or append a row to a ListView (`index = None` appends) and return 1-based row."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    if lv["columns"] == 0:
        cols_needed = max(1, len(cells))
        lv["headers"] = ["Column %d" % (i + 1) for i in range(cols_needed)]
        _lv_rebuild_columns(lv)
    cols = lv["columns"]
    row = [str(c) for c in cells[:cols]]
    while len(row) < cols:
        row.append("")
    if index is None:
        lv["rows"].append(row)
        row_index = len(lv["rows"]) - 1
    else:
        pos = max(0, min(len(lv["rows"]), int(index) - 1))
        lv["rows"].insert(pos, row)
        row_index = pos
    lv["table"].reloadData()
    _lv_apply_row_options(lv, row_index, options)
    answer({"ok": True, "value": row_index + 1})


def the_list_add(number, cells, options=""):
    """Append a row to a ListView and return its 1-based row number."""
    _the_list_write_at(number, None, cells, options)


def the_list_insert(number, row, cells, options=""):
    """Insert a row into a ListView before 1-based `row` and return its 1-based row number."""
    _the_list_write_at(number, row, cells, options)


def the_list_count(number):
    """Return the row count of a ListView."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    answer({"ok": True, "value": len(lv["rows"])})


def the_list_col_count(number):
    """Return the column count of a ListView (`lv.GetCount('Col')`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    answer({"ok": True, "value": len(lv["headers"])})


def the_list_insert_col(number, col, options, title):
    """Insert a column into a ListView (`lv.InsertCol`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    headers = lv["headers"]
    insert_at = max(0, min(len(headers), int(col) - 1 if int(col) >= 1 else 0))
    headers.insert(insert_at, title if title is not None else "")
    for row in lv["rows"]:
        while len(row) < insert_at:
            row.append("")
        row.insert(insert_at, "")
    _lv_rebuild_columns(lv)
    answer({"ok": True, "value": insert_at + 1})


def the_list_modify_col(number, col, options, title):
    """Modify a ListView column header/width (`lv.ModifyCol`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    idx = int(col) - 1
    if idx < 0 or idx >= len(lv["headers"]):
        answer({"ok": True, "value": 0})
        return
    table_cols = lv["table"].tableColumns()
    if title is not None:
        lv["headers"][idx] = title
        if idx < len(table_cols):
            table_cols[idx].headerCell().setStringValue_(title)
    for tok in str(options or "").split():
        if tok.isdigit() and int(tok) > 0 and idx < len(table_cols):
            table_cols[idx].setWidth_(int(tok))
    answer({"ok": True, "value": 1})


def the_list_delete_col(number, col):
    """Delete a ListView column (`lv.DeleteCol`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    idx = int(col) - 1
    if idx < 0 or idx >= len(lv["headers"]):
        answer({"ok": True, "value": 0})
        return
    lv["headers"].pop(idx)
    for row in lv["rows"]:
        if idx < len(row):
            row.pop(idx)
    _lv_rebuild_columns(lv)
    answer({"ok": True, "value": 1})


def the_list_delete(number, row):
    """Delete one row or all rows (`row <= 0`). `lv.Delete`."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    rows = lv["rows"]
    if row <= 0:
        rows.clear()
        lv["selected"] = set()
        lv["table"].deselectAll_(None)
        lv["table"].reloadData()
        answer({"ok": True, "value": 1})
        return
    if row > len(rows):
        answer({"ok": True, "value": 0})
        return
    removed = int(row) - 1
    rows.pop(removed)
    sel = lv.get("selected", set())
    if isinstance(sel, int):
        sel = {sel} if sel >= 0 else set()
    lv["selected"] = {
        (idx - 1 if idx > removed else idx) for idx in sel if idx != removed
    }
    lv["table"].reloadData()
    lv["table"].selectRowIndexes_byExtendingSelection_(
        _make_index_set(sorted(lv["selected"])), False
    )
    answer({"ok": True, "value": 1})


def the_list_text(number, row, column):
    """Return the 1-based `(row, column)` cell text or header (`row <= 0`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    if row <= 0:
        headers = lv["headers"]
        answer({"ok": True, "value": headers[column - 1] if 1 <= column <= len(headers) else ""})
        return
    rows = lv["rows"]
    if row < 1 or row > len(rows) or column < 1 or column > len(rows[row - 1]):
        answer({"ok": True, "value": ""})
        return
    answer({"ok": True, "value": rows[row - 1][column - 1]})


def the_list_content(number, selected_only):
    """Return all or selected rows of a ListView (`ListViewGetContent`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    selected_indices = set(_lv_selected_indices(lv)) if selected_only else None
    parts = []
    for idx, row in enumerate(lv["rows"]):
        if selected_only and idx not in selected_indices:
            continue
        parts.append("\t".join(row))
    answer({"ok": True, "value": "\n".join(parts)})


def the_list_modify(number, row, cells, options=None):
    """Update cells and/or options of a 1-based row (`lv.Modify`)."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    if row < 1 or row > len(lv["rows"]):
        answer({"ok": False, "error": "there is no row %d" % row})
        return
    current = lv["rows"][row - 1]
    for idx, text in enumerate(cells):
        if idx < len(current):
            current[idx] = str(text)
    lv["table"].reloadData()
    if options is None:
        lv["selected"] = {row - 1}
        lv["table"].selectRowIndexes_byExtendingSelection_(
            NSIndexSet.indexSetWithIndex_(row - 1), False
        )
    else:
        _lv_apply_row_options(lv, row - 1, options)
    answer({"ok": True, "value": 1})


def the_list_next(number, start, mode=""):
    """Return the next matching 1-based row strictly after `start`, or 0."""
    lv = state["list_views"].get(number)
    if lv is None:
        answer({"ok": False, "error": "%d is not a list view" % number})
        return
    mode_low = str(mode or "").strip().lower()
    if mode_low in ("c", "checked"):
        answer({"ok": True, "value": 0})
        return
    for idx in _lv_selected_indices(lv):
        one_based = idx + 1
        if one_based > start:
            answer({"ok": True, "value": one_based})
            return
    answer({"ok": True, "value": 0})


# --- TreeView ops (NSOutlineView) ---------------------------------------

def the_tree_add(number, text, parent, options):
    """Add an item to a TreeView and return its integer id."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    item_id = tv["next"]
    tv["next"] += 1
    node = TreeNode.alloc().initWithItemId_text_(item_id, text)
    parent_entry = tv["by_id"].get(parent) if parent else None
    if parent_entry is not None:
        parent_entry["node"].children.append(node)
        actual_parent = parent
    else:
        tv["roots"].append(node)
        actual_parent = 0
    opts_low = options.lower()
    tv["by_id"][item_id] = {
        "text": text,
        "parent": actual_parent,
        "node": node,
        "order": item_id,
        "expanded": "expand" in opts_low,
        "checked": "check" in opts_low and "-check" not in opts_low,
        "bold": "bold" in opts_low and "-bold" not in opts_low,
    }
    tv["outline"].reloadData()
    if "expand" in opts_low:
        tv["outline"].expandItem_(node)
    if "select" in opts_low:
        tv["selected"] = item_id
        row = tv["outline"].rowForItem_(node)
        if row >= 0:
            tv["outline"].selectRowIndexes_byExtendingSelection_(
                NSIndexSet.indexSetWithIndex_(row), False
            )
    answer({"ok": True, "value": item_id})


def the_tree_count(number):
    """Return total number of items in a TreeView."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    answer({"ok": True, "value": len(tv["by_id"])})


def the_tree_text(number, item_id):
    """Return the text of a TreeView item, or empty string."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    entry = tv["by_id"].get(item_id)
    answer({"ok": True, "value": entry["text"] if entry else ""})


def the_tree_relation(number, item_id, relation):
    """Return parent, child, next, or prev item id in a TreeView."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    by_id = tv["by_id"]
    entry = by_id.get(item_id)
    if entry is None:
        answer({"ok": True, "value": 0})
        return
    if relation == "parent":
        answer({"ok": True, "value": entry["parent"]})
        return
    if relation == "child":
        children = sorted(
            (other for other in by_id.values() if other["parent"] == item_id),
            key=lambda held: held["order"],
        )
        answer({"ok": True, "value": children[0]["order"] if children else 0})
        return
    siblings = sorted(
        (other for other in by_id.values() if other["parent"] == entry["parent"]),
        key=lambda held: held["order"],
    )
    places = [other["order"] for other in siblings]
    at = places.index(item_id)
    if relation == "next" and at + 1 < len(places):
        answer({"ok": True, "value": places[at + 1]})
        return
    if relation == "prev" and at > 0:
        answer({"ok": True, "value": places[at - 1]})
        return
    if relation == "next":
        roots = sorted(
            (other for other in by_id.values() if other["parent"] == 0),
            key=lambda held: held["order"],
        )
        for other in roots:
            if other["order"] > item_id:
                answer({"ok": True, "value": other["order"]})
                return
    answer({"ok": True, "value": 0})


def the_tree_selection(number):
    """Return the selected item id of a TreeView, or 0."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    row = tv["outline"].selectedRow()
    if row >= 0:
        item = tv["outline"].itemAtRow_(row)
        if item is not None:
            answer({"ok": True, "value": item.item_id})
            return
    selected = tv["selected"]
    answer({"ok": True, "value": selected if selected in tv["by_id"] else 0})


def the_tree_modify(number, item_id, options, text=None):
    """Select, expand, and/or rename an item in a TreeView."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    entry = tv["by_id"].get(item_id)
    if entry is None:
        answer({"ok": False, "error": "there is no item %d" % item_id})
        return
    node = entry["node"]
    if text is not None:
        entry["text"] = text
        node.text = text
        tv["outline"].reloadItem_(node)
    opts_low = options.lower()
    if "-expand" in opts_low:
        tv["outline"].collapseItem_(node)
        entry["expanded"] = False
    elif "expand" in opts_low:
        tv["outline"].expandItem_(node)
        entry["expanded"] = True
    if "-check" in opts_low:
        entry["checked"] = False
    elif "check" in opts_low:
        entry["checked"] = True
    if "-bold" in opts_low:
        entry["bold"] = False
    elif "bold" in opts_low:
        entry["bold"] = True
    if "select" in opts_low:
        tv["selected"] = item_id
        row = tv["outline"].rowForItem_(node)
        if row >= 0:
            tv["outline"].selectRowIndexes_byExtendingSelection_(
                NSIndexSet.indexSetWithIndex_(row), False
            )
    answer({"ok": True, "value": item_id})


def the_tree_get(number, item_id, attr):
    """Query Expand/Check/Bold state of a TreeView item."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    entry = tv["by_id"].get(item_id)
    if entry is None:
        answer({"ok": True, "value": 0})
        return
    ch = str(attr or "").strip().lower()[:1]
    matched = (
        entry.get("expanded", False)
        if ch == "e"
        else entry.get("checked", False)
        if ch == "c"
        else entry.get("bold", False)
        if ch == "b"
        else False
    )
    answer({"ok": True, "value": 1 if matched else 0})


def _remove_tree_subtree(tv, item_id):
    """Remove `item_id` and all its descendants from `tv['by_id']`."""
    children = [cid for cid, e in list(tv["by_id"].items()) if e["parent"] == item_id]
    for cid in children:
        _remove_tree_subtree(tv, cid)
    tv["by_id"].pop(item_id, None)


def the_tree_delete(number, item_id):
    """Delete an item (and its subtree) from a TreeView."""
    tv = state["tree_views"].get(number)
    if tv is None:
        answer({"ok": False, "error": "%d is not a tree view" % number})
        return
    entry = tv["by_id"].get(item_id)
    if entry is None:
        answer({"ok": True, "value": 1})
        return
    node = entry["node"]
    parent_entry = tv["by_id"].get(entry["parent"])
    if parent_entry is not None:
        parent_entry["node"].children = [
            c for c in parent_entry["node"].children if c is not node
        ]
    else:
        tv["roots"][:] = [r for r in tv["roots"] if r is not node]
    _remove_tree_subtree(tv, item_id)
    if tv["selected"] not in tv["by_id"]:
        tv["selected"] = 0
    tv["outline"].reloadData()
    answer({"ok": True, "value": 1})


# --- Second value, tooltip, and menu bar --------------------------------

def the_second_value(number, setting):
    """Read or write the independent secondary value slot (Hotkey/Link)."""
    held = state["second_values"]
    if setting is None:
        answer({"ok": True, "value": held.get(number, "")})
        return
    held[number] = setting
    answer({"ok": True, "value": setting})


def the_tooltip(text, x, y):
    """Show a floating borderless tooltip panel, or hide it when `text` is empty."""
    if state["tooltip"] is not None:
        state["tooltip"].orderOut_(None)
        state["tooltip"].close()
        state["tooltip"] = None
    if text == "":
        answer({"ok": True, "value": 0})
        return
    state["tip_no"] += 1
    lines = text.split("\n")
    width = max(80, max(len(line) for line in lines) * 8 + 16)
    height = max(24, len(lines) * 18 + 10)
    screen_h = primary_screen_height()
    bottom = screen_h - y - height
    panel = NSPanel.alloc().initWithContentRect_styleMask_backing_defer_(
        NSMakeRect(x, bottom, width, height),
        NSWindowStyleMaskBorderless,
        NSBackingStoreBuffered,
        False,
    )
    panel.setLevel_(NSFloatingWindowLevel)
    panel.setReleasedWhenClosed_(False)
    label = NSTextField.alloc().initWithFrame_(NSMakeRect(6, 4, width - 12, height - 8))
    label.setStringValue_(text)
    label.setEditable_(False)
    label.setBezeled_(False)
    label.setDrawsBackground_(False)
    panel.contentView().addSubview_(label)
    panel.orderFront_(None)
    state["tooltip"] = panel
    answer({"ok": True, "value": state["tip_no"]})


def the_menu_bar(items):
    """Attach a menu bar to the application (`Gui.Menu :=`)."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window to put a menu bar on"})
        return
    main_menu = NSMenu.alloc().init()
    script_menu_item = NSMenuItem.alloc().initWithTitle_action_keyEquivalent_("Script", None, "")
    script_submenu = NSMenu.alloc().initWithTitle_("Script")
    recorded = []
    for entry in items:
        name = entry[0]
        checked = bool(entry[1]) if len(entry) > 1 else False
        enabled = bool(entry[2]) if len(entry) > 2 else True
        callback = entry[3] if len(entry) > 3 and entry[3] else name
        item = NSMenuItem.alloc().initWithTitle_action_keyEquivalent_(
            ("✓ " + name) if checked else name, None, ""
        )
        item.setEnabled_(enabled)
        if len(entry) > 3:
            item.setTarget_(the_target_of(lambda cb=callback: an_event("menu:%s" % cb)))
            item.setAction_("clicked:")
        script_submenu.addItem_(item)
        recorded.append((item, callback if len(entry) > 3 else None))
    script_menu_item.setSubmenu_(script_submenu)
    main_menu.addItem_(script_menu_item)
    NSApp.setMainMenu_(main_menu)
    state["menubar"] = main_menu
    state["menubar_items"] = recorded
    answer({"ok": True})


def the_menu_choose(index):
    """Programmatically trigger a 0-based menu bar item."""
    recorded = state.get("menubar_items") or []
    if state.get("menubar") is None:
        answer({"ok": False, "error": "there is no menu bar"})
        return
    if index < 0 or index >= len(recorded):
        answer({"ok": False, "error": "there is no item %d on the menu bar" % index})
        return
    _item, callback = recorded[index]
    if callback is not None:
        an_event("menu:%s" % callback)
    answer({"ok": True})


def the_scale():
    """Return the main display backing scale factor (`A_ScreenDPI` = 96 * scale)."""
    try:
        screen = NSScreen.mainScreen()
        factor = screen.backingScaleFactor() if screen is not None else 1
        answer({"ok": True, "value": int(factor) if factor else 1})
    except Exception:
        answer({"ok": True, "value": 1})


def the_font_applies(control):
    """Apply the window's active NSFont (from `Gui.SetFont`) to a control."""
    font = state.get("font")
    if font is None:
        return
    try:
        if hasattr(control, "setFont_"):
            control.setFont_(font)
    except Exception:
        pass


def _build_nsfont(options, name):
    """Build an NSFont from AHK `SetFont` options/family name, or None to reset."""
    options = str(options or "")
    name = str(name or "").strip()
    if not options.strip() and not name:
        return None
    size = 13.0
    bold = False
    for token in options.split():
        low = token.lower()
        if low.startswith("s") and low[1:].isdigit():
            size = float(low[1:])
        elif low == "bold":
            bold = True
        elif low == "norm":
            bold = False
    font = None
    try:
        if name:
            font = NSFont.fontWithName_size_(name, size)
        if font is None:
            font = (
                NSFont.boldSystemFontOfSize_(size)
                if bold
                else NSFont.systemFontOfSize_(size)
            )
    except Exception:
        font = None
    return font


def the_font(options, name):
    """Set the current font for subsequent controls (`Gui.SetFont`)."""
    state["font"] = _build_nsfont(options, name)
    answer({"ok": True})


def the_control_font(number, options, name):
    """Apply an NSFont to a specific control (`Gui.Control.SetFont`)."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    font = _build_nsfont(options, name) or NSFont.systemFontOfSize_(13.0)
    try:
        if hasattr(control, "setFont_"):
            control.setFont_(font)
    except Exception:
        pass
    answer({"ok": True})


def the_back_color(color):
    """Set the window background color (`Gui.BackColor`)."""
    window = state.get("window")
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    parsed = _parse_nscolor(color)
    state["back_color"] = parsed
    try:
        window.setBackgroundColor_(parsed if parsed is not None else NSColor.windowBackgroundColor())
    except Exception:
        pass
    answer({"ok": True})


def the_margin(mx, my):
    """Set container margins/spacing on the window's stack box (`Gui.MarginX`/`Y`)."""
    box = state.get("box")
    if box is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if mx is not None:
        state["margin_x"] = max(0, int(mx))
    if my is not None:
        val = max(0, int(my))
        state["margin_y"] = val
        try:
            box.setSpacing_(val)
        except Exception:
            pass
    the_window_grows()
    answer({"ok": True})


def the_snapshot():
    """Return current window title, visibility, rect, and controls for debugger snapshot."""
    window = state.get("window")
    if window is None:
        answer({"ok": True, "title": "", "visible": False, "rect": [0, 0, 0, 0], "controls": []})
        return
    rect = the_place_of_the_window() or [0, 0, 0, 0]
    controls = []
    for held, kind, control in state["controls"]:
        controls.append({
            "id": held,
            "kind": kind,
            "classnn": the_classnn_of(held) or ("%s%d" % (the_class_of(kind), held)),
            "text": the_text_of_a_control(held, kind, control),
        })
    answer({
        "ok": True,
        "title": window.title() or "",
        "visible": bool(window.isVisible()),
        "rect": rect,
        "controls": controls,
    })


def the_font_handle():
    """Return a stable non-zero font handle for the current window (`Gui.FontHandle`)."""
    window = state["window"]
    if window is None:
        answer({"ok": True, "handle": 0})
        return
    try:
        description = str(NSFont.systemFontOfSize_(13.0).fontName())
    except Exception:
        description = "default"
    handle = ((id(window) ^ hash(description)) & 0x7FFF_FFFF_FFFF) or 1
    answer({"ok": True, "handle": handle})


def the_set_cue(control_name, cue):
    """Set placeholder text on a field (`SetCue`)."""
    target = str(control_name).lower()
    for number, _kind, control in state["controls"]:
        if (the_classnn_of(number) or "").lower() == target or str(number) == target:
            try:
                control.setPlaceholderString_(cue)
            except Exception:
                pass
            state.setdefault("cues", {})[target] = cue
            answer({"ok": True})
            return
    state.setdefault("cues", {})[target] = cue
    answer({"ok": True})


def the_on_message(target, message, callback, on):
    """Register or unregister a window/control message handler."""
    handlers = state.setdefault("message_handlers", {})
    key = "%s:%s" % (str(target).lower(), int(message))
    if on and callback:
        handlers[key] = callback
    else:
        handlers.pop(key, None)
    answer({"ok": True})


def the_watch(path):
    """Start writing GUI/menu events to `path`."""
    state["events"] = path
    answer({"ok": True})


def the_menu_popup(items, wait):
    """Show a popup menu."""
    menu = NSMenu.alloc().init()
    for entry in items:
        name = entry[0]
        checked = bool(entry[1]) if len(entry) > 1 else False
        enabled = bool(entry[2]) if len(entry) > 2 else True
        callback = entry[3] if len(entry) > 3 and entry[3] else name
        item = NSMenuItem.alloc().initWithTitle_action_keyEquivalent_(
            ("✓ " + name) if checked else name, None, ""
        )
        item.setEnabled_(enabled)
        item.setTarget_(the_target_of(lambda cb=callback: an_event("menu:%s" % cb)))
        item.setAction_("clicked:")
        menu.addItem_(item)
    state["popup_menu"] = menu
    try:
        if state["window"] is not None:
            menu.popUpContextMenu_withEvent_forWindow_(None, None, state["window"])
        else:
            menu.popUpContextMenu_withEvent_forWindow_(None, None, None)
    except Exception:
        menu.popUpMenuPositioningItem_atLocation_inView_(None, (0, 0), None)
    answer({"ok": True, "wait": bool(wait)})


def the_box_of_a_message(command):
    """Show a modal `NSAlert` with AHK buttons, default button, alert style, and icon."""
    alert = NSAlert.alloc().init()
    text = command.get("text", "")
    title = command.get("title", "")
    if title:
        alert.setMessageText_(title)
        alert.setInformativeText_(text)
    else:
        alert.setMessageText_(text)

    style = command.get("style", "")
    if style == "critical":
        alert.setAlertStyle_(NSAlertStyleCritical)
    elif style == "warning":
        alert.setAlertStyle_(NSAlertStyleWarning)
    else:
        alert.setAlertStyle_(NSAlertStyleInformational)

    names = command.get("buttons") or ["OK"]
    # AppKit places the first added button at the right and subsequent buttons
    # to its left; reversing matches Windows button order left-to-right.
    for name in reversed(names):
        alert.addButtonWithTitle_(name)

    default = command.get("default", "")
    for button in alert.buttons():
        label = button.title()
        if default and label == default:
            button.setKeyEquivalent_("\r")
        elif button.keyEquivalent() == "\r":
            button.setKeyEquivalent_("")

    icon = command.get("icon", "")
    custom_icon = None
    if icon:
        custom_icon = NSImage.alloc().initWithContentsOfFile_(icon)
    if custom_icon is not None:
        alert.setIcon_(custom_icon)
    elif style in ("critical", "warning"):
        caution = NSImage.imageNamed_(NSImageNameCaution)
        if caution is not None:
            alert.setIcon_(caution)
    elif style in ("info", "question"):
        info_img = NSImage.imageNamed_(NSImageNameInfo)
        if info_img is not None:
            alert.setIcon_(info_img)

    NSApp.activateIgnoringOtherApps_(True)
    which = alert.runModal()
    buttons = alert.buttons()
    # AppKit returns `NSAlertFirstButtonReturn + index` (1000, 1001, 1002, ...).
    index = int(which) - int(NSAlertFirstButtonReturn)
    if 0 <= index < len(buttons):
        name = buttons[index].title()
    else:
        name = "OK"
    answer({"ok": True, "button": name})


def run_on_loop(what):
    """Dispatch `what` onto the AppKit main operation queue."""
    NSOperationQueue.mainQueue().addOperationWithBlock_(what)


def handle(command):
    """Execute one command on the AppKit main thread."""
    op = command.get("op", "")
    if op == "window":
        the_window(command.get("title", "ahk-gui"))
    elif op == "message":
        the_box_of_a_message(command)
    elif op == "show":
        the_show()
    elif op == "show-opts":
        the_show_opts(
            command.get("x"),
            command.get("y"),
            command.get("w"),
            command.get("h"),
            command.get("hide", False),
            command.get("mode", ""),
            command.get("centered", [False, False]),
        )
    elif op == "hide":
        the_hide()
    elif op == "destroy":
        the_destroy()
    elif op == "title":
        the_title(command.get("set"))
    elif op == "add":
        the_control(command.get("kind", ""), command.get("text", ""), command)
    elif op == "value":
        the_value(command.get("id", 0), command.get("text"))
    elif op == "flag":
        the_flag(command.get("id", 0), command.get("name", ""), command.get("on"))
    elif op == "checked":
        the_checked(command.get("id", 0), command.get("on"), command.get("value"))
    elif op == "state":
        the_state_of(
            command.get("classnn", ""),
            command.get("what", "visible"),
            command.get("on", True),
        )
    elif op == "visibility":
        the_state_of(command.get("classnn", ""), "visible", command.get("on", True))
    elif op == "controls":
        the_controls()
    elif op == "geometry":
        the_geometry()
    elif op == "all-text":
        the_text_of_all()
    elif op == "resolve":
        the_number_named(command.get("classnn", ""))
    elif op == "classnn":
        the_classnn_of_a_control(command.get("id", 0))
    elif op == "focused":
        the_focused()
    elif op == "focus":
        the_focus(command.get("id", 0))
    elif op == "size":
        the_size(command.get("id", 0), command.get("w", -1), command.get("h", -1))
    elif op == "window-move":
        the_window_is_moved(
            command.get("x"),
            command.get("y"),
            command.get("w"),
            command.get("h"),
        )
    elif op == "option":
        the_option(command.get("name", ""), command.get("on", True))
    elif op == "opacity":
        the_opacity(command.get("on"))
    elif op == "paste":
        the_paste(command.get("id", 0), command.get("text", ""))
    elif op == "region":
        the_region(command.get("spec"))
    elif op == "trans-color":
        the_trans_color(command.get("color", ""))
    elif op == "caret":
        the_caret()
    elif op == "cursor":
        the_cursor(command.get("id", 0))
    elif op == "selection":
        the_selection(command.get("id", 0))
    elif op == "lines":
        the_lines(command.get("id", 0))
    elif op == "control-pos":
        the_control_pos(command.get("id", 0))
    elif op == "set-cue":
        the_set_cue(command.get("control", ""), command.get("text", ""))
    elif op == "font":
        the_font(command.get("options", ""), command.get("name", ""))
    elif op == "control-font":
        the_control_font(
            command.get("id", 0),
            command.get("options", ""),
            command.get("name", ""),
        )
    elif op == "back-color":
        the_back_color(command.get("color", ""))
    elif op == "margin":
        the_margin(command.get("x"), command.get("y"))
    elif op == "snapshot":
        the_snapshot()
    elif op == "font-handle":
        the_font_handle()
    elif op == "on-message":
        the_on_message(
            command.get("target", ""),
            command.get("message", 0),
            command.get("callback", ""),
            command.get("on", True),
        )
    elif op == "watch":
        the_watch(command.get("path", ""))
    elif op == "scale":
        the_scale()
    elif op == "status-text":
        the_status_text()
    elif op == "combo-items":
        the_combo_items(command.get("id", 0))
    elif op == "combo-add":
        the_combo_add(command.get("id", 0), command.get("text", ""))
    elif op == "combo-select":
        the_combo_select(
            command.get("id", 0),
            command.get("wanted", ""),
            command.get("by_text", False),
        )
    elif op == "combo-choice":
        the_combo_choice(command.get("id", 0))
    elif op == "combo-delete":
        the_combo_delete(command.get("id", 0), command.get("wanted", ""))
    elif op == "combo-find":
        the_combo_find(command.get("id", 0), command.get("text", ""))
    elif op == "combo-dropdown":
        the_combo_dropdown(command.get("id", 0), command.get("show", True))
    elif op == "control-items":
        the_combo_items(command.get("id", 0))
    elif op == "control-choice":
        the_control_choice(command.get("id", 0))
    elif op == "control-choices":
        the_control_choices(command.get("id", 0))
    elif op == "control-select":
        the_control_select(command.get("id", 0), int(command.get("index", 0) or 0))
    elif op == "list-add":
        the_list_add(
            command.get("id", 0),
            command.get("cells", []),
            command.get("options", ""),
        )
    elif op == "list-count":
        the_list_count(command.get("id", 0))
    elif op == "list-col-count":
        the_list_col_count(command.get("id", 0))
    elif op == "list-insert-col":
        the_list_insert_col(
            command.get("id", 0),
            command.get("col", 1),
            command.get("options", ""),
            command.get("title"),
        )
    elif op == "list-modify-col":
        the_list_modify_col(
            command.get("id", 0),
            command.get("col", 0),
            command.get("options", ""),
            command.get("title"),
        )
    elif op == "list-delete-col":
        the_list_delete_col(command.get("id", 0), command.get("col", 0))
    elif op == "list-delete":
        the_list_delete(command.get("id", 0), command.get("row", 0))
    elif op == "list-text":
        the_list_text(command.get("id", 0), command.get("row", 0), command.get("col", 0))
    elif op == "list-content":
        the_list_content(command.get("id", 0), command.get("selected", False))
    elif op == "list-modify":
        the_list_modify(
            command.get("id", 0),
            command.get("row", 0),
            command.get("cells", []),
            command.get("options"),
        )
    elif op == "list-insert":
        the_list_insert(
            command.get("id", 0),
            command.get("row", 1),
            command.get("cells", []),
            command.get("options", ""),
        )
    elif op == "list-next":
        the_list_next(
            command.get("id", 0),
            command.get("start", 0),
            command.get("mode", ""),
        )
    elif op == "tree-add":
        the_tree_add(
            command.get("id", 0),
            command.get("text", ""),
            command.get("parent", 0),
            command.get("options", ""),
        )
    elif op == "tree-count":
        the_tree_count(command.get("id", 0))
    elif op == "tree-text":
        the_tree_text(command.get("id", 0), command.get("item", 0))
    elif op == "tree-relation":
        the_tree_relation(
            command.get("id", 0),
            command.get("item", 0),
            command.get("relation", ""),
        )
    elif op == "tree-selection":
        the_tree_selection(command.get("id", 0))
    elif op == "tree-modify":
        the_tree_modify(
            command.get("id", 0),
            command.get("item", 0),
            command.get("options", ""),
            command.get("text"),
        )
    elif op == "tree-delete":
        the_tree_delete(command.get("id", 0), command.get("item", 0))
    elif op == "tree-get":
        the_tree_get(
            command.get("id", 0),
            command.get("item", 0),
            command.get("attr", ""),
        )
    elif op == "second-value":
        the_second_value(command.get("id", 0), command.get("text"))
    elif op == "tooltip":
        the_tooltip(command.get("text", ""), command.get("x", 0), command.get("y", 0))
    elif op == "menu-bar":
        the_menu_bar(command.get("items", []))
    elif op == "menu-choose":
        the_menu_choose(command.get("index", 0))
    elif op == "menu-popup":
        the_menu_popup(command.get("items", []), command.get("wait", False))
    elif op == "quit":
        answer({"ok": True})
        NSApp.terminate_(None)
    else:
        answer({"ok": False, "error": "%s is not a command of the helper" % op})


def read_the_pipe():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            command = json.loads(line)
        except ValueError:
            answer({"ok": False, "error": "the command is not JSON"})
            continue
        run_on_loop(lambda command=command: handle(command))
    # Input closed: runner exited, so terminate the AppKit loop cleanly.
    run_on_loop(lambda: NSApp.terminate_(None))


if __name__ == "__main__":
    application = NSApplication.sharedApplication()
    application.setActivationPolicy_(NSApplicationActivationPolicyRegular)
    threading.Thread(target=read_the_pipe, daemon=True).start()
    NSApp.run()
