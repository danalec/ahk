# Platform guide: macOS

> **Related pages:** [Platforms overview](../platforms.md) · [Install on macOS](../installs/macos-install.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · [macOS DllCall report](../internal/dllcall-macos-report.md) · [Capability grid](../capabilities.md)

## macOS

macOS is a host the tree compiles for, the release workflow builds
assets for, and a host where the desktop is fully carried -- all 23
capabilities answer:

- the files, the network (`curl`) and the machine (`getuid`,
  `gethostname` -- the Unix branch of `crates/ahk-box/src/sys.rs:46-157`)
  work, and so do the folders of the machine (`~/Library/Application
  Support`, `/Applications`, the agents of the user -- the table of
  `crates/ahk-box/src/machine.rs:286-325`);
- the **clipboard** is `pbpaste` and `pbcopy`, the **screen** is
  `screencapture`, the **dialogs** are the scripts of the system
  (`osascript`: the box of a text, the pickers of the open mode, the
  pickers of the save mode of a file and the notification), the **play of
  a sound** is `afplay`, and the **opening of a file** is `open`
  (`crates/ahk-box/src/macos/dialogs.rs` and the branches of
  `crates/ahk-box/src/desktop.rs`);
- the **native calls** work: the loader is the `dlopen` of the machine
  (`crates/ahk-box/src/native.rs:674-742`) and the trampoline is written
  by hand for the two ABIs of the Mac -- the x86-64 of the System V and
  the AArch64 of Apple (`native.rs:276` and `native.rs:408`). The ARM of
  a Mac is the only machine of the tree on which the AArch64 trampoline
  runs; the gate builds the binary on the runner of the Intel, and the
  native run of it is left to a machine of the arm;
- the **keyboard and the pointer** are the events of CoreGraphics, made by
  the tree and posted at the stream of the machine
  (`crates/ahk-box/src/macos/desktop.rs`, over the declarations of
  `macos/ffi.rs` and the table of virtual keys of `macos/keys.rs`). A
  process without the Accessibility permission refuses with that reason,
  and the keys and buttons it held are released when the run ends. The
  size of the screen and the monitors come from CoreGraphics, and the
  capture is the `screencapture` of the system;
- the windows of the session come from `CGWindowListCopyWindowInfo`,
  and the focus from the Accessibility (`macos/windows.rs`); **hotkeys**
  are the `RegisterEventHotKey` of Carbon on a thread of their own,
  **hotstrings** (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, BackSpace undo,
  Unicode layouts) and live **`InputHook`** (keyboard + mouse events and
  `VisibleText`/`VisibleNonText`/`KeyOpt("S")` suppression) run on
  CoreGraphics `CGEventTap` threads reading `CGEventKeyboardGetUnicodeString`
  while skipping synthetic `CGEventPost` events (`macos/hotkeys.rs`).
  A process that the person did not allow to post
  events or read the screen refuses with the name of the permission,
  and the keys, buttons and hotkeys it held are released when the run
  ends;
- the **sound** is CoreAudio for the names of the devices and the
  AppleScript for the mixer (`macos/sound.rs`): the master -- the output
  of the machine -- has a volume and a mute, and the microphone -- its
  input -- has a volume and no mute that the system tells. The
  `SoundGet` and the `SoundSet` of the v1 ask the two of them, and the
  `SoundGetVolume` of the v2 asks the device and the component and
  answers the `Master`. The multi-device volume (`vmvc`/`volm`) and the
  mute (`mute`) cover a device that is not the one of the system, with
  the AppleScript as the fallback; the play of a file is the `afplay` of
  the system;
- the **Accessibility carries the windows of another program**
  (`macos/accessibility.rs`): the children of a window are the text and
  the controls of it, the writing of the place and of the size is
  `AXPosition` and `AXSize`, the title is `AXTitle`, the bringing to
  the front is `AXRaise`, and the closing and the minimizing are the
  pressing of the button of the close and of the button of the zoom.
  The always on top, the alpha and the shape of a window refuse, because
  the Accessibility has no attribute of that kind, and they say so;
- the **object model of a Mac is the AppleScript of an application**
  (`macos/applescript.rs`): the object is an application, the member is
  rendered as `tell application "X" to ...` and run with `NSAppleScript`.
  `ComObjQuery` gives the sub-target of an object and `ComObjConnect`
  connects a handler to it;
- the **memory of the process** is read and written with the calls of
  the Mach (`mach_vm_read_overwrite` and `mach_vm_write` on the task of
  the process); the memory of another process needs the right of the
  debugger;
- the **GUI of the script and its menus** are the helper of a Mac, a
  program of PyObjC that speaks the protocol of the helper of the box
  (`crates/ahk-box/helper/ahk-gui-mac.py`). It draws the window, the
  common controls, the lists of choices, the popup menu and the file of
  the events; the tables, the trees, the bar of the menu of the window,
  the tooltip and the second value are carried too -- 64/64 ops, 0
  refused;
- the **messaging** is the queue of the window of the script and the
  broadcast queue, plus the translation of the Win32 messages
  (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SYSCOMMAND`, `WM_CHAR` via
  Accessibility & `CGEventPostToPid`).

None of the macOS path was run: there is no Mac on the lab. The two
darwin targets are type-checked and clippy-clean, the shape of the
script of the AppleScript and of the box of a message is unit-tested, and
a Mac would have to show the rest.

Like the FreeBSD of the previous section, a Mac takes its data-layer
primitives from `crates/ahk-box/src/bsd.rs` -- the table of processes out
of `ps`, the BSD layout of a `sockaddr`, the number of `O_NONBLOCK` -- and
names them from its own module. The two desktops share nothing else, and
the macOS half of the sharing is one file that can be removed without
touching the FreeBSD half.

The floor of the machine is named by the build
(`MACOSX_DEPLOYMENT_TARGET`): the Intel of the binary goes back to the
High Sierra (10.13) and the ARM of a Mac starts at Big Sur (11.0). The
floor is **measured** on the binary itself, the way the floor of the
Windows XP is measured on the import table of the PE: the load commands
of the Mach-O say which version of the system the binary asks for, and
the libraries it links say which machine it needs
(`scripts/macos/floor.sh`, and the gate of the tree).

The assets of the release workflow are `x86_64-macos` (built on
`macos-15-intel`), `aarch64-macos` (built on the runner of the Intel by
cross-compilation) and `universal2-macos` (the two of them in one file,
made with the `lipo` of the SDK). The runner of the arm is scarce and its
queue cancels the job, so the release does not ask for it: the two
architectures are built on the runner of the Intel, and the queue cannot
take the archive away.

**The binary of the release is not signed.** It is signed *ad-hoc* by the
toolchain, which is what the ARM of a Mac asks for, and it is not
notarized: a person who downloads it has to remove the quarantine of it
before it runs.

```sh
xattr -dr com.apple.quarantine ahk
```

The signing with the identity of a developer and the notarization are
the work of a separate task, and they need the certificate of the
Apple Developer Program.

---

---

> **Related pages:** [Platforms overview](../platforms.md) · [Install on macOS](../installs/macos-install.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · [macOS DllCall report](../internal/dllcall-macos-report.md) · [Capability grid](../capabilities.md)
