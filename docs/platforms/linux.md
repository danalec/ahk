# Platform guide: Linux

> **Related pages:** [Platforms overview](../platforms.md) · [Install on Linux](../installs/linux-install.md) · [Desktop backend](../design/desktop-backend.md) · [Wayland window enumeration](../wayland-toplevel-enumeration.md) · [Capability grid](../capabilities.md)

## Linux

Linux is the platform the tree was written for. The backend drives the
machine with devices of its own and with the tools of the session, and
both paths are measured in `docs/design/desktop-backend.md`.

### Wayland

The default path (`LabDesktop`).

- The keyboard and the pointer are **uinput devices of its own**: the
  crate opens `/dev/uinput`, which is group-writable by `input`
  (`crates/ahk-box/src/keyboard.rs:24,125,311`,
  `crates/ahk-box/src/pointer.rs:17,188,539`). The user has to be in
  the `input` group, and the answer without it says so.
- The screen is read with `grim`, and the size of the screen is read
  from a capture (`crates/ahk-box/src/desktop.rs:402-424`).
- The windows of the session are asked of the compositor, with the
  protocols `ext_foreign_toplevel_list_v1` and
  `zcosmic_toplevel_info_v1` (`crates/ahk-box/src/wayland/linux.rs:27-34`).
  A compositor that publishes neither is answered with the reason.
- The clipboard is `wl-paste` and `wl-copy`
  (`crates/ahk-box/src/desktop.rs:758-780`).

### X11

The second path, additive: nothing in `desktop.rs` changes when it is
chosen. The caller selects it with `AHK_DESKTOP=x11` and asks
`ahk_box::x11_available()` first
(`crates/ahk-box/src/lib.rs:64-73`, `crates/ahk-cli/src/main.rs:144-152`).

- No X11 library is linked at build time: `libX11.so.6` and
  `libXtst.so.6` are `dlopen`ed at runtime and the symbols are looked
  up by name (`crates/ahk-box/src/x11.rs:16,48-53`). A machine without
  them is answered with the reason, and the runner falls back to the
  uinput path.
- The keyboard and the pointer go through XTEST; the screen is read
  with `XGetImage`; the clipboard is `xclip` or `xsel`
  (`x11.rs:2229`).

### What Linux asks of the machine

The backend shells out to the tools of the session rather than linking
them. The list, with where each is called:

| Tool | For |
|---|---|
| `grim` | the capture of the screen |
| `wl-paste`, `wl-copy` | the clipboard of a Wayland session |
| `xclip`, `xsel` | the clipboard of an X11 session |
| `pactl`, `paplay` | the volume, the mute, the sound |
| `zenity` | the input box, the file and folder pickers |
| `notify-send` | the notification of the tray |
| `df`, `lsblk`, `udisksctl`, `eject`, `e2label`, `mlabel`, `ntfslabel` | the drives, their labels, their ejection |
| `busctl` | the accessibility bus (AT-SPI) |
| `python3` | the GUI helper, with a GTK toolkit |
| `curl` | the download of a file |
| `sh` | every command that is a shell line |

The GUI of the tree is a Python program with a toolkit
(`crates/ahk-box/src/gui.rs:83`): a window of the tree is a window of
`python3`, and a host without Python has no window.

### The state of the keyboard

The state of the keyboard is the state of the machine, and not the state of
a backend. The `GetKeyState` of the v2 answers whether a key is down right
now, and the answer of the official counts the key that the script injected:
measured on the binary of the v2.0.33, `Send "{F13 down}"` and then
`GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well. The tree
answers the same in the two backends of Linux, and each of them reads the
half of the state that it is the one to read:

| The half of the state | The lab (the box of a Wayland session) | The X11 |
|---|---|---|
| the key that a person pressed | the device of the kernel, through the watcher of the box | the same: the compositor of a Wayland session keeps the physical keyboard, and the X server does not see it |
| the key that the script holds down | the keys that the device of the tree holds: the device is a device of its own, and the watcher reads another one | the keys that the tree holds: XTEST does not touch the state of the server |
| the key that the script released when it ended | the device of the tree releases it | the tree sends the key up before the connection goes away |

**The keymap of the X server is not the truth about the keyboard.** The
`XQueryKeymap` answers the bitmap of the keycodes that the server says are
down, and the keymap does not move when XTEST presses a key: measured on
the box with `scripts/probe-x-xtest.py`, the bitmap that the server answers
is the same before, during and after the press of F1. The keys that the
server holds are the ones that it received as real events, and those are
not always the keys that are down: the box carries one key that the
compositor forwarded to an X client and never let go of, and the keyboard of
the kernel says that the key is up. The tree reads the keyboard of the
kernel first, and falls back to the keymap of the server only when the
keyboard cannot be read.

**The X11 backend knows every key that AutoHotkey names.** The keysym of
X11 is the table of the runtime and the spelling of X11, and a key that the
keyboard of the server does not have is refused with the reason of the
machine: `Send "{F13 down}"` is refused with "the X server has no keycode
for the keysym "F13" (it is not on this keyboard)", and not with the
refusal of the tree.

**The key that the script holds is released when the script ends.** The
official does it, and the tree does the same in the two backends of Linux:
measured on the binary of the v2.0.33, the script that sends `{F13 down}`
and ends leaves the key up -- the next script asks `GetKeyState("F13")` and
the answer is 0. The harness `scripts/keyboard-probes/keyboard-probes.sh`
runs the three probes of the state under the two backends of the box and
puts the answers side by side:

```
=== x11 ===
  state : before=0|held=1|after=0|
  hold  : held=1|
  check : after=0|
=== lab ===
  state : before=0|held=1|after=0|
  hold  : held=1|
  check : after=0|
```

### The paths of a Unix machine

The paths of a Unix machine are cut at the slash. The `SplitPath` of the v2
and the `A_ScriptDir` follow the separator of the machine that runs the
tree: the official only runs on Windows, where the separator of a file is
the backslash -- measured on the binary of the v2.0.33, the `SplitPath
"C:/tmp/a.txt"` puts the whole tail in the name -- and the paths of a Unix
machine are cut at the slash. A drive is a thing of Windows, and the paths
of a Unix machine have none. The names of the script follow: the
`A_ScriptName` of a script of a Unix machine is the name of the file, and
not the whole path.

### The region of a window

The region of a window, on the X11, comes from the SHAPE extension of the
server: the window receives the region, and the region is read back from
the server before the change is declared. Measured on the box with a
process of its own, which is the only proof independent of the tree: the
`WinSet, Region, 10-20 w100 h60` of a window of the tree leaves the shape
"10,20 95x14" (cut by the window of 105x34), and the `WinSet, Region, , <the
window>` takes the region away.

---

---

> **Related pages:** [Platforms overview](../platforms.md) · [Install on Linux](../installs/linux-install.md) · [Desktop backend](../design/desktop-backend.md) · [Wayland window enumeration](../wayland-toplevel-enumeration.md) · [Capability grid](../capabilities.md)
