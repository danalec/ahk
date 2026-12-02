#!/usr/bin/python3
"""The window of a script, drawn by AppKit, driven over a pipe.

This is the helper of a Mac, and it speaks the same protocol as the one of
the box (`ahk-gui.py`, which is written with GTK): one line of JSON in, one
line of JSON out.

    in   {"op": "window", "title": "ahk-gui-probe"}
    out  {"ok": true}

Why a helper at all: the language crate does no I/O and holds no toolkit, so
the window is made here, by a program of its own, and the runner talks to it
over the standard input and output. The same reasons as the one of the box,
and the same rules: the pipe is read on a thread of its own and every
command is handed back to the loop of the toolkit, because a window made
off the main thread does not map.

WHY pyobjc and not a binding of the runner: the tree reaches the desktop by
running the tools of the machine, and a toolkit is the same kind of thing.

The toolkit of a Mac is the AppKit of the Foundation, and the places of the
screen are counted from the top left -- the same way the Accessibility and
the CoreGraphics of the machine count them -- while the AppKit counts them
from the bottom left. The conversion is here, in `the_place_of_the_window`.
"""

import json
import sys
import threading

import objc
from AppKit import (
    NSApp,
    NSApplication,
    NSApplicationActivationPolicyRegular,
    NSBackingStoreBuffered,
    NSBezelStyleRounded,
    NSButton,
    NSButtonTypeSwitch,
    NSControlStateValueOff,
    NSControlStateValueOn,
    NSFloatingWindowLevel,
    NSFont,
    NSMakeRect,
    NSNormalWindowLevel,
    NSPopUpButton,
    NSStackView,
    NSTextField,
    NSUserInterfaceLayoutOrientationVertical,
    NSViewHeightSizable,
    NSViewWidthSizable,
    NSWindow,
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
}

# The height of a control of the window, and the space between them.
THE_HEIGHT = 24
THE_GAP = 6
THE_MARGIN = 12
THE_WIDTH = 320


def answer(what):
    """Write one line of JSON on the output of the helper."""
    sys.stdout.write(json.dumps(what) + "\n")
    sys.stdout.flush()


def an_event(name):
    """Write one event, if a watch has been asked for.

    The events are the opposite of the questions of the pipe: the helper
    speaks first, at a moment the runtime is not waiting. They go to the
    file that the runtime named with the `watch`, one event per line.
    """
    path = state.get("events")
    if not path:
        return
    try:
        with open(path, "a", encoding="utf-8") as handle:
            handle.write(name + "\n")
    except OSError:
        # An event that cannot be written is not worth stopping the window for.
        pass


class TheTarget(NSObject):
    """The target of a button, which writes the event of the click.

    WHY a class of its own: the AppKit calls the action of a button with
    the selector of it, and the selector is a name of the runtime of
    Objective-C. A class of Python is a class of it.
    """

    def initWithCallback_(self, callback):
        self = objc.super(TheTarget, self).init()
        if self is None:
            return None
        self.callback = callback
        return self

    def clicked_(self, sender):
        self.callback()


def the_target_of(callback):
    """A target that calls the function when the button is clicked."""
    target = TheTarget.alloc().initWithCallback_(callback)
    # The target is kept here: the AppKit keeps only a pointer to it.
    state["targets"].append(target)
    return target


def the_class_of(kind):
    """The class that names a control in v2.

    Measured on the binary of v2.0.19: a `Text` control is a **`Static`**
    to v2 -- `WinGetControls` of a window with a label, an edit and a button
    answers `Static1`, `Edit1` and `Button1` -- and the other kinds are
    named as they are.
    """
    if kind == "Text":
        return "Static"
    if kind in ("DropDownList", "ComboBox", "ListBox"):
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
    if kind == "Pic":
        return "Static"
    if kind == "Tab":
        return "SysTabControl32"
    return kind


def the_classnn_of(number):
    """The class and number that names a control.

    The class is v2's (`Static` for a label) and the number is counted
    **within that class**, which is what v2 does: a label, an edit and a
    button are `Static1`, `Edit1` and `Button1`.
    """
    seen = {}
    for held, kind, _control in state["controls"]:
        held_class = the_class_of(kind)
        seen[held_class] = seen.get(held_class, 0) + 1
        if held == number:
            return "%s%d" % (held_class, seen[held_class])
    return None


def the_control_of(number):
    """The control with this number, and its kind."""
    for held, kind, control in state["controls"]:
        if held == number:
            return kind, control
    return None, None


def the_text_of_a_control(number, kind, control):
    """The text a control shows, whatever its kind.

    A field has a text of its own, a button has a title, and a list of
    choices has the item that is chosen.
    """
    if kind in ("Button", "CheckBox"):
        return control.title()
    if kind in ("DropDownList", "ComboBox", "ListBox"):
        index = control.indexOfSelectedItem()
        if index < 0:
            return ""
        return control.itemAtIndex_(index).title()
    if kind == "Pic":
        return state.get("pic_paths", {}).get(number, "")
    return control.stringValue()


def the_window(title):
    """Make the window, or replace the one that is there. On the main thread.

    **It is not shown.** Measured on the binary of v2.0.19: `Gui()` makes
    the window and does not show it -- a script may add to it, set its
    title and read it back before anything is on the screen -- and `Show()`
    is what puts it there.
    """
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
    answer({"ok": True})


def the_window_grows():
    """Make the window tall enough for the controls that it holds.

    WHY: the stack of the controls does not grow the window of the AppKit
    by itself, and a control that is out of the window is a control that
    the person cannot see.
    """
    window = state["window"]
    if window is None:
        return
    height = THE_MARGIN * 2 + len(state["controls"]) * (THE_HEIGHT + THE_GAP)
    frame = window.frame()
    window.setFrame_display_(
        NSMakeRect(frame.origin.x, frame.origin.y, frame.size.width, max(height, 60)),
        True,
    )
    state["box"].setFrame_(
        NSMakeRect(
            THE_MARGIN,
            THE_MARGIN,
            max(frame.size.width - THE_MARGIN * 2, 40),
            max(height - THE_MARGIN * 2, 20),
        )
    )


def the_show():
    """Put the window on the screen. `Show()` of v2 answers the empty text."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window to show"})
        return
    NSApp.activateIgnoringOtherApps_(True)
    state["window"].makeKeyAndOrderFront_(None)
    answer({"ok": True})


def the_hide():
    """Take the window off the screen. `Hide` of v2, which answers nothing."""
    if state["window"] is not None:
        state["window"].orderOut_(None)
    answer({"ok": True})


def the_destroy():
    """Take the window away. `Destroy` of v2 answers the empty text."""
    if state["window"] is not None:
        state["window"].close()
    state["window"] = None
    state["box"] = None
    state["controls"] = []
    state["next_id"] = 1
    answer({"ok": True})


def the_title(setting):
    """Read the title of the window, or write it. `Title` of v2 is both."""
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if setting is not None:
        state["window"].setTitle_(setting)
    answer({"ok": True, "title": state["window"].title()})


def the_control(kind, text):
    """Add a control to the window, and give it the number that names it.

    The number is the `Hwnd` the script will see. This desktop has no
    window handles -- a window here is a toplevel of the machine and a node
    of the tree of the Accessibility -- so the runtime numbers its **own**
    controls as it makes them, which is honest because the window is the
    runtime's own. The same number is the `ClassNN` of the control: `Edit1`
    and `Button2` are the first of each kind, in the order of `Add`.
    """
    if state["box"] is None:
        answer({"ok": False, "error": "there is no window to add a control to"})
        return
    if kind == "Edit":
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(True)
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
    elif kind == "StatusBar":
        # A status bar of v2 is a row of text; this tree carries one part,
        # the text the control was made with.
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
    elif kind in ("DropDownList", "DDL", "ComboBox", "ListBox"):
        if kind == "DDL":
            kind = "DropDownList"
        control = NSPopUpButton.alloc().initWithFrame_(
            NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT)
        )
        for item in text.split("\n"):
            if item:
                control.addItemWithTitle_(item)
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
        # A Pic is a Static that shows an image. Its `Value` and its `Text`
        # are the path of the file, and the image itself is not drawn here.
        kind = "Pic"
        control = NSTextField.alloc().initWithFrame_(NSMakeRect(0, 0, THE_WIDTH, THE_HEIGHT))
        control.setStringValue_(text)
        control.setEditable_(False)
        control.setBezeled_(False)
        control.setDrawsBackground_(False)
        state.setdefault("pic_paths", {})[state["next_id"]] = text
    else:
        answer({"ok": False, "error": "%s is not a kind of control" % kind})
        return
    number = state["next_id"]
    state["next_id"] += 1
    state["controls"].append((number, kind, control))
    state["box"].addArrangedSubview_(control)
    the_window_grows()
    if kind == "Button":
        control.setTarget_(the_target_of(lambda n=number: an_event("click:%d" % n)))
        control.setAction_("clicked:")
    # The class and number of v2: `Edit1` is the first edit, `Button1` the
    # first button, whatever the order of the Add calls.
    same_kind = sum(1 for _n, k, _c in state["controls"] if k == kind)
    answer({"ok": True, "id": number, "classnn": "%s%d" % (the_class_of(kind), same_kind)})


def the_controls():
    """The class and number of every control of the window, one per line.

    `WinGetControls` of v2, which answers an array of them.
    """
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
    """The text of every control of the window, each followed by a line break.

    `WinGetText` of v2, for the script's own window.
    """
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    parts = []
    for number, kind, control in state["controls"]:
        parts.append(the_text_of_a_control(number, kind, control))
        parts.append("\n")
    answer({"ok": True, "value": "".join(parts)})


def the_value(number, text):
    """Read the text of a control, or write it. `Value` of v2 is both."""
    kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if text is None:
        answer({"ok": True, "value": the_text_of_a_control(number, kind, control)})
        return
    if kind in ("DropDownList", "ComboBox", "ListBox"):
        # Setting `Value` of a ComboBox chooses an item by its index.
        try:
            index = int(text)
        except ValueError:
            index = 0
        control.selectItemAtIndex_(index - 1 if 0 < index <= control.numberOfItems() else -1)
    elif kind in ("Button", "CheckBox"):
        control.setTitle_(text)
    else:
        control.setStringValue_(text)
    answer({"ok": True, "value": text})


def the_flag(number, name, setting):
    """Read a flag of a control, or write it. `Enabled` and `Visible` of v2.

    These are the calls of the window itself, and not of the accessibility
    layer: the window is the runtime's own, so nothing is being asked of a
    program that does not answer.
    """
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if name == "enabled":
        if setting is not None:
            control.setEnabled_(bool(setting))
        answer({"ok": True, "value": 1 if control.isEnabled() else 0})
    elif name == "visible":
        if setting is not None:
            control.setHidden_(not setting)
        answer({"ok": True, "value": 0 if control.isHidden() else 1})
    else:
        answer({"ok": False, "error": "%s is not a flag of a control" % name})


def the_checked(number, setting):
    """Whether a check box is ticked, or tick it."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if setting is not None:
        control.setState_(NSControlStateValueOn if setting else NSControlStateValueOff)
    answer({"ok": True, "value": 1 if control.state() == NSControlStateValueOn else 0})


def the_state_of(classnn, what, on):
    """Set a state of a control named by its class and number.

    `ControlShow`/`Hide` for the visibility and `ControlSetEnabled` for
    the sensitivity.
    """
    wanted = classnn.strip().lower()
    for number, _kind, control in state["controls"]:
        if (the_classnn_of(number) or "").lower() != wanted:
            continue
        if what == "enabled":
            control.setEnabled_(bool(on))
        else:
            control.setHidden_(not on)
        answer({"ok": True})
        return
    answer({"ok": False, "error": "there is no control named %s" % classnn})


def the_number_named(classnn):
    """The number that names a control of the window, from its class and number.

    `ControlGetHwnd` of v2: the handle of a control, which is the number
    this helper gives it and the one an event about it carries.
    """
    wanted = classnn.strip().lower()
    for number, _kind, _control in state["controls"]:
        if (the_classnn_of(number) or "").lower() == wanted:
            answer({"ok": True, "value": number})
            return
    answer({"ok": False, "error": "there is no control named %s" % classnn})


def the_classnn_of_a_control(number):
    """The class and number that names a control, from the number of it."""
    name = the_classnn_of(number)
    if name is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    answer({"ok": True, "value": name})


def the_focused():
    """Which control of the window has the focus, as its class and number.

    `ControlGetFocus` of v2, for a window of the script's own.
    """
    if state["window"] is None:
        answer({"ok": False, "error": "there is no window"})
        return
    held = state["window"].firstResponder()
    for number, kind, control in state["controls"]:
        if control is held:
            answer({"ok": True, "value": the_classnn_of(number)})
            return
    answer({"ok": True, "value": ""})


def the_focus(number):
    """Put the focus on a control of the window. `Focus` of v2."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if state["window"] is not None:
        state["window"].makeKeyAndOrderFront_(None)
    state["window"].makeFirstResponder_(control)
    answer({"ok": True, "value": 1})


def the_size(number, width, height):
    """The size of a control. The place is not this: a column of the window
    has none."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    if width > 0:
        control.setFrameSize_(NSMakeRect(0, 0, width, height).size)
    answer({"ok": True, "value": [width, height]})


def the_place_of_the_window():
    """The place and the size of the window, on the screen.

    WHY the conversion: the AppKit counts the places of the screen from the
    bottom left, and the machine counts them from the top left -- the same
    way the Accessibility and the CoreGraphics of it do. The answer is in
    the way of the machine.
    """
    window = state["window"]
    if window is None:
        return None
    frame = window.frame()
    screen = window.screen() if hasattr(window, "screen") else None
    if screen is None:
        screen = NSScreen_mainScreen()
    origin = screen.frame().origin
    height = screen.frame().size.height
    # The AppKit counts from the bottom left, and the machine from the top.
    top = height - (origin.y + frame.size.height)
    return [origin.x + frame.origin.x, top, frame.size.width, frame.size.height]


def NSScreen_mainScreen():
    """The main screen of the machine, the one with the menu bar."""
    from AppKit import NSScreen

    return NSScreen.mainScreen()


def the_window_is_moved(x, y, width, height):
    """Put the window at a place of the screen, and give it a size."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    screen = NSScreen_mainScreen()
    screen_height = screen.frame().size.height
    # The place of the machine is counted from the top left.
    bottom = screen_height - y - height
    window.setFrame_display_(NSMakeRect(x, bottom, width, height), True)
    answer({"ok": True})


def the_geometry():
    """The place and the size of the window, on the screen.

    `GetPos` of v2. The place is the one of the machine, counted from the
    top left, and not the one of the toolkit.
    """
    place = the_place_of_the_window()
    if place is None:
        answer({"ok": False, "error": "there is no window"})
        return
    answer({"ok": True, "value": place})


def the_option(name, on):
    """Apply one option of the window, for the ones the toolkit honours."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    low = name.lower()
    if low == "alwaysontop":
        # A window above the others is a window of a level of its own.
        window.setLevel_(NSFloatingWindowLevel if on else NSNormalWindowLevel)
    elif low == "resize":
        style = window.styleMask()
        if on:
            style |= NSWindowStyleMaskResizable
        else:
            style &= ~NSWindowStyleMaskResizable
        window.setStyleMask_(style)
    elif low == "caption":
        style = window.styleMask()
        if on:
            style |= NSWindowStyleMaskTitled
        else:
            style &= ~NSWindowStyleMaskTitled
        window.setStyleMask_(style)
    elif low == "disabled":
        # A window of the AppKit has no state of "disabled": what it can do
        # is to refuse the mouse and to give the key to another one.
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
    else:
        answer({"ok": False, "error": "%s is not an option of the window" % name})
        return
    answer({"ok": True})


def the_opacity(setting):
    """The opacity of the window, or set it. `WinSetTransparent` of v2 counts
    0-255 and the toolkit counts 0.0-1.0, so the answer is the scale v2 uses."""
    window = state["window"]
    if window is None:
        answer({"ok": False, "error": "there is no window"})
        return
    if setting is not None:
        window.setAlphaValue_(max(0.0, min(1.0, setting / 255.0)))
    answer({"ok": True, "value": int(round(window.alphaValue() * 255))})


def the_paste(number, text):
    """Write a text into a control, at the place of the caret."""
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


def _the_caret_of(control):
    """The place of the caret in a field, in characters."""
    try:
        editor = control.currentEditor()
        if editor is None:
            return len(control.stringValue())
        return editor.selectedRange().location
    except Exception:
        return len(control.stringValue())


def the_caret():
    """Where the caret of the text is, in the client coordinates of the window.

    `CaretGetPos` of v2. With nothing that holds a caret it answers nothing.
    """
    window = state["window"]
    if window is None:
        answer({"ok": True, "value": None})
        return
    held = window.firstResponder()
    if held is None or not hasattr(held, "currentEditor"):
        answer({"ok": True, "value": None})
        return
    try:
        editor = held.currentEditor()
        if editor is None:
            answer({"ok": True, "value": None})
            return
        place = editor.selectedRange().location
        origin = held.convertPoint_toView_(editor.selectedRect().origin, window.contentView())
        answer({"ok": True, "value": {"x": int(origin.x), "y": int(origin.y)}})
    except Exception:
        answer({"ok": True, "value": None})


def the_selection(number):
    """The text that is selected in a control."""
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
    """The number of lines of the text of a control."""
    _kind, control = the_control_of(number)
    if control is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    text = control.stringValue()
    answer({"ok": True, "value": len(text.split("\n")) if text else 0})


def the_control_pos(number):
    """The place and the size of a control, relative to the window's client area.

    `ControlGetPos` of v2 answers the four numbers.
    """
    _kind, control = the_control_of(number)
    if control is None or state["window"] is None:
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    frame = control.convertRect_toView_(control.frame(), state["window"].contentView())
    answer(
        {
            "ok": True,
            "x": int(frame.origin.x),
            "y": int(frame.origin.y),
            "w": int(frame.size.width),
            "h": int(frame.size.height),
        }
    )


def the_combo_items(number):
    """The items of a list of choices, one per line."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    items = [control.itemAtIndex_(index).title() for index in range(control.numberOfItems())]
    answer({"ok": True, "value": "\n".join(items), "count": len(items)})


def the_combo_add(number, text):
    """Add an item to a list of choices."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    control.addItemWithTitle_(text)
    answer({"ok": True})


def the_combo_select(number, wanted, by_text):
    """Choose an item of a list of choices, by its number or by its text."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    index = -1
    if by_text:
        for at in range(control.numberOfItems()):
            if control.itemAtIndex_(at).title() == wanted:
                index = at
                break
    else:
        try:
            index = int(wanted) - 1
        except ValueError:
            index = -1
    control.selectItemAtIndex_(index)
    answer({"ok": True, "value": index + 1})


def the_combo_choice(number):
    """The chosen item of a list of choices, as its text and its 1-based index.

    `ControlGetChoice` reads the text, and `Value`/`Text` of the control read
    these two. With nothing chosen the index is 0 and the text is empty.
    """
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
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
    """The chosen item of a list-shaped control, as its 1-based number."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": True, "index": 0})
        return
    index = control.indexOfSelectedItem()
    answer({"ok": True, "index": 0 if index < 0 else index + 1})


def the_combo_delete(number, wanted):
    """Take an item out of a list of choices."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    for at in range(control.numberOfItems()):
        if control.itemAtIndex_(at).title() == wanted:
            control.removeItemAtIndex_(at)
            answer({"ok": True})
            return
    answer({"ok": False, "error": "there is no item named %s" % wanted})


def the_combo_find(number, text):
    """The number of the item of a list of choices with this text."""
    kind, control = the_control_of(number)
    if control is None or kind not in ("DropDownList", "ComboBox", "ListBox"):
        answer({"ok": False, "error": "there is no control with the number %d" % number})
        return
    for at in range(control.numberOfItems()):
        if control.itemAtIndex_(at).title() == text:
            answer({"ok": True, "value": at + 1})
            return
    answer({"ok": True, "value": 0})


def the_status_text():
    """The text of the status bar of the window."""
    for _number, kind, control in state["controls"]:
        if kind == "StatusBar":
            answer({"ok": True, "value": control.stringValue()})
            return
    answer({"ok": True, "value": ""})


def the_scale():
    """The scale factor of the output. `A_ScreenDPI` is 96 times this."""
    try:
        screen = NSScreen_mainScreen()
        factor = screen.backingScaleFactor()
        answer({"ok": True, "value": int(factor) if factor else 1})
    except Exception:
        answer({"ok": True, "value": 1})


def the_font_handle():
    """A stable number for the font of the window (v2.1 `Gui.FontHandle`)."""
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
    """Set the placeholder text of a field (v2.1 `SetCue`)."""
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
    """Register or unregister a window/control message handler (v2.1)."""
    handlers = state.setdefault("message_handlers", {})
    key = "%s:%s" % (str(target).lower(), int(message))
    if on and callback:
        handlers[key] = callback
    else:
        handlers.pop(key, None)
    answer({"ok": True})


def the_watch(path):
    """Start writing the events of the window to a file."""
    state["events"] = path
    answer({"ok": True})


def the_menu_popup(items, wait):
    """Show a popup menu (modeless by default in v2.1, blocking with `wait`)."""
    from AppKit import NSMenu, NSMenuItem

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
        # The AppKit wants an event to place the menu, and a helper that has
        # none puts the menu in the middle of the screen.
        menu.popUpMenuPositioningItem_atLocation_inView_(None, (0, 0), None)
    answer({"ok": True, "wait": bool(wait)})


def run_on_loop(what):
    """Hand the work back to the loop of the toolkit.

    The window of the AppKit belongs to the main thread, and a window made
    off the main thread does not map: that is the whole reason for this.
    """
    NSOperationQueue.mainQueue().addOperationWithBlock_(what)


def the_not_carried(op, what):
    """The answer of an operation that the toolkit of a Mac does not have."""
    answer(
        {
            "ok": False,
            "error": "%s is not carried by the helper of a Mac: %s" % (op, what),
        }
    )


def handle(command):
    op = command.get("op", "")
    if op == "window":
        run_on_loop(lambda: the_window(command.get("title", "ahk-gui")))
    elif op == "show":
        run_on_loop(the_show)
    elif op == "hide":
        run_on_loop(the_hide)
    elif op == "destroy":
        run_on_loop(the_destroy)
    elif op == "title":
        run_on_loop(lambda: the_title(command.get("set")))
    elif op == "add":
        run_on_loop(
            lambda: the_control(command.get("kind", ""), command.get("text", ""))
        )
    elif op == "value":
        run_on_loop(lambda: the_value(command.get("id", 0), command.get("text")))
    elif op == "flag":
        run_on_loop(
            lambda: the_flag(
                command.get("id", 0), command.get("name", ""), command.get("on")
            )
        )
    elif op == "checked":
        run_on_loop(lambda: the_checked(command.get("id", 0), command.get("on")))
    elif op == "state":
        run_on_loop(
            lambda: the_state_of(
                command.get("classnn", ""),
                command.get("what", "visible"),
                command.get("on", True),
            )
        )
    elif op == "visibility":
        run_on_loop(
            lambda: the_state_of(
                command.get("classnn", ""), "visible", command.get("on", True)
            )
        )
    elif op == "controls":
        run_on_loop(the_controls)
    elif op == "geometry":
        run_on_loop(the_geometry)
    elif op == "all-text":
        run_on_loop(the_text_of_all)
    elif op == "resolve":
        run_on_loop(lambda: the_number_named(command.get("classnn", "")))
    elif op == "classnn":
        run_on_loop(lambda: the_classnn_of_a_control(command.get("id", 0)))
    elif op == "focused":
        run_on_loop(the_focused)
    elif op == "focus":
        run_on_loop(lambda: the_focus(command.get("id", 0)))
    elif op == "size":
        run_on_loop(
            lambda: the_size(
                command.get("id", 0), command.get("w", -1), command.get("h", -1)
            )
        )
    elif op == "window-move":
        run_on_loop(
            lambda: the_window_is_moved(
                command.get("x", 0),
                command.get("y", 0),
                command.get("w", 0),
                command.get("h", 0),
            )
        )
    elif op == "option":
        run_on_loop(
            lambda: the_option(command.get("name", ""), command.get("on", True))
        )
    elif op == "opacity":
        run_on_loop(lambda: the_opacity(command.get("on")))
    elif op == "paste":
        run_on_loop(
            lambda: the_paste(command.get("id", 0), command.get("text", ""))
        )
    elif op == "caret":
        run_on_loop(the_caret)
    elif op == "selection":
        run_on_loop(lambda: the_selection(command.get("id", 0)))
    elif op == "lines":
        run_on_loop(lambda: the_lines(command.get("id", 0)))
    elif op == "control-pos":
        run_on_loop(lambda: the_control_pos(command.get("id", 0)))
    elif op == "set-cue":
        run_on_loop(
            lambda: the_set_cue(
                command.get("control", ""), command.get("text", "")
            )
        )
    elif op == "font-handle":
        run_on_loop(the_font_handle)
    elif op == "on-message":
        run_on_loop(
            lambda: the_on_message(
                command.get("target", ""),
                command.get("message", 0),
                command.get("callback", ""),
                command.get("on", True),
            )
        )
    elif op == "watch":
        run_on_loop(lambda: the_watch(command.get("path", "")))
    elif op == "scale":
        run_on_loop(the_scale)
    elif op == "status-text":
        run_on_loop(the_status_text)
    elif op == "combo-items":
        run_on_loop(lambda: the_combo_items(command.get("id", 0)))
    elif op == "combo-add":
        run_on_loop(lambda: the_combo_add(command.get("id", 0), command.get("text", "")))
    elif op == "combo-select":
        run_on_loop(
            lambda: the_combo_select(
                command.get("id", 0),
                command.get("wanted", ""),
                command.get("by_text", False),
            )
        )
    elif op == "combo-choice":
        run_on_loop(lambda: the_combo_choice(command.get("id", 0)))
    elif op == "combo-delete":
        run_on_loop(
            lambda: the_combo_delete(command.get("id", 0), command.get("wanted", ""))
        )
    elif op == "combo-find":
        run_on_loop(lambda: the_combo_find(command.get("id", 0), command.get("text", "")))
    elif op == "control-items":
        run_on_loop(lambda: the_combo_items(command.get("id", 0)))
    elif op == "control-choice":
        run_on_loop(lambda: the_control_choice(command.get("id", 0)))
    elif op == "menu-popup":
        run_on_loop(
            lambda: the_menu_popup(command.get("items", []), command.get("wait", False))
        )
    elif op == "quit":
        answer({"ok": True})
        NSApp.terminate_(None)
    elif op in ("list-add", "list-count", "list-text", "list-content", "list-modify", "list-next"):
        the_not_carried(op, "the AppKit has no table that the runtime can fill")
    elif op in (
        "tree-add",
        "tree-count",
        "tree-text",
        "tree-relation",
        "tree-selection",
        "tree-modify",
        "tree-delete",
    ):
        the_not_carried(op, "the AppKit has no tree that the runtime can fill")
    elif op == "menu-bar":
        the_not_carried(
            op, "the menu of a program of a Mac belongs to the application and not to its window"
        )
    elif op == "menu-choose":
        the_not_carried(op, "there is no menu bar of the window to choose from")
    elif op == "second-value":
        the_not_carried(op, "the AppKit has no control with two values")
    elif op == "tooltip":
        the_not_carried(op, "the helper of a Mac draws no tooltip of its own")
    elif op == "combo-dropdown":
        the_not_carried(op, "the list of choices of the AppKit opens with the click of the person")
    elif op == "control-select":
        the_not_carried(op, "the list of choices of the AppKit is chosen with the click of the person")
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
    # The input closed: the runner is gone, so the window goes with it.
    NSOperationQueue.mainQueue().addOperationWithBlock_(lambda: NSApp.terminate_(None))


if __name__ == "__main__":
    # The application of the helper is a program of the screen: without the
    # policy of a regular application the window does not take the focus.
    application = NSApplication.sharedApplication()
    application.setActivationPolicy_(NSApplicationActivationPolicyRegular)
    threading.Thread(target=read_the_pipe, daemon=True).start()
    NSApp.run()
