# Platform guide: FreeBSD

> **Related pages:** [Platforms overview](../platforms.md) · [Install on FreeBSD](../installs/freebsd-install.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · [Desktop backend (X11)](../design/desktop-backend.md) · [Capability grid](../capabilities.md)

## FreeBSD

FreeBSD is the other host the crate names, and it is the X11 backend and
nothing else: it has no `/dev/uinput`, and the desktop of the lab box
cannot exist on it — but the desktop of a FreeBSD is not the lab box. It
is the X11 one (`crates/ahk-box/src/lib.rs:82`), and the keyboard and the
pointer of that one are XTEST, the same calls of Xlib that a Linux with
an X server uses. `desktop_kind` answers `x11` by default on this machine
(`crates/ahk-box/src/freebsd/mod.rs`), and the runner falls back to the
lab box only when the symbols of Xlib do not resolve.

`DllCall` works: the loader of the crate has a branch for a FreeBSD
(`crates/ahk-box/src/native.rs`), the trampoline is the System V one —
the same ABI a Linux has — and `dlopen` and `dlsym` live in the libc of
the machine, so no `libdl` is needed. A call that names no library finds
its function in every image the process has loaded, the same way a Mac
does it, and a call that names one resolves it by its extension and by
its `lib` prefix.

The memory of the process is `/proc/self/mem`, and the procfs of a
FreeBSD is an optional mount: without it, the read says why it cannot
read.

The hotkeys of a FreeBSD are the keys of the X server: the tree grabs
the key on the root window with `XGrabKey`, and XInput2 (`libXi.so.6`
`XI_RawKey*`/`XI_RawButton*`) carries hotstrings and the hook keybindings
(`*`, `~`, `$`, `a & b`, `<^`/`>^`), while `XGrabKeyboard` carries the
selective `InputHook` with `VisibleText`/`VisibleNonText` and `KeyOpt("S")`.
No one of them refuses for lack of a mechanism.

The monitors of a FreeBSD are the ones of the RandR extension of the
server: the library of the X11 of a FreeBSD has the API of the version 1.4
of the extension, and the tree reads the monitors with it.

The tree builds for it (`x86_64-unknown-freebsd` is one of the targets
of the lab box); the release workflow builds no asset for it.

The desktop of a FreeBSD is **separate** from the one of a Mac, and the
two share only a few primitives of the data layer: the table of processes
out of `ps`, the layout of a BSD `sockaddr` and the number of
`O_NONBLOCK`. The whole of the sharing is `crates/ahk-box/src/bsd.rs`,
and each of the two machines names what it takes from it -- the FreeBSD
in `crates/ahk-box/src/freebsd/`, the Mac in `crates/ahk-box/src/macos/`.
The two can be un-united by deleting that one file and giving each
machine its own copy; the desktop of neither one depends on the sharing.

---

---

> **Related pages:** [Platforms overview](../platforms.md) · [Install on FreeBSD](../installs/freebsd-install.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · [Desktop backend (X11)](../design/desktop-backend.md) · [Capability grid](../capabilities.md)
