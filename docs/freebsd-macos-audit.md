# The audit of the FreeBSD and the macOS cells of the grid

> **Status: measured against the code and against the machines.**
> This is what the two hosts do today, and what a run on them proved.
>
> **Nothing of a Mac was run.** The tree has no Mac to run on, and the
> modules of the macOS say so themselves (`macos/hotkeys.rs:33-39`). A
> compile proves that the code is well formed; it does not prove that the
> Accessibility of a Mac answers what the code asks of it.

---

## 1. The machines

| The machine | What it is |
|---|---|
| FreeBSD lab VM | FreeBSD 15.1-RELEASE-p5 (`x86_64`) on KVM/libvirt (`virsh start FreeBSD`), with the Rust toolchain, X11 libraries (`libX11.so.6`, `libXext.so.6`, `libXtst.so.6`, `libXrandr.so.2`), `Xvfb`, and `procfs` mounted (`procfs /proc procfs rw 0 0` in `/etc/fstab`) |
| CachyOS lab VM | CachyOS Linux (`x86_64`) on KVM/libvirt with the Rust toolchain and `Xvfb` |

The measurements run through `scripts/probe-vm-run.py`: the probe is copied
to the machine that measures, the tree is compiled there with **its own**
toolchain (a binary of Windows does not run on a FreeBSD), the probe runs
and the answer comes back in `target/probe-vm/`.

---

## 2. The FreeBSD, measured

| The question | The answer |
|---|---|
| a native call with no library | `bare-getpid=2212` — the C library of the machine is in every process |
| a native call with the name `libc` | `libc-strlen=5` — the name of a library of Unix carries the version, and the machine knows it |
| a native call with the name `libc.so.7` | `libc.so.7-strlen=5` |
| a library that is not there | `missing-lib=ERROR: Failed to load DLL.` |
| the memory of the process at an address | `numget-address=287454020` |
| a write at an address | `numput-address=…`, and `numget-after-put=1432778632` |
| an address that is not there | `numget-bad-address=ERROR: the memory at the address was not read.` — and the process is alive |
| a callback of eight arguments | `callback-eight=36` |
| the monitors | `monitors=1`, `monitor-1=0,0,1280,1024` |
| the monitor that is the primary | `primary=1` |
| a hotkey | `hotkey=the-hotkey-fired` — the grab on the root window took the key |
| the state of a key | `keystate-ctrl=1` |
| the capabilities of the windows | `capability-windowlist=1` |
| the table of the processes | `process-exist-script=yes`, `process-name-script=ahk`, `process-path-script=/tmp/ahk-tree/target/debug/ahk` -- and the table was **empty** before the fix (§2.2) |

What the FreeBSD carries today: the keyboard and the pointer are XTEST, the
native calls work, the hotkeys are the keys of the server of X11, the
monitors are the ones of the RandR extension, the table of the processes is
the one of the `ps` of the machine, and the memory of the process is
`/proc/self/mem`.

**What the FreeBSD carries too now:** the hotstrings and the selective
`InputHook` capture. The X server grabs keys, but XInput2 (`libXi.so.6`
`XI_RawKey*`/`XI_RawButton*`) reads the raw keys as text and the hook's
keybindings, and `XGrabKeyboard` with `XSendEvent` forwarding captures only
the keys that the `VisibleText`/`VisibleNonText` and `KeyOpt("S")` rules ask
for. None of them refuses for lack of a mechanism.

And the parts that need a program of a Linux: the **layout of the
keyboard** (`setxkbmap`), the **state of a lock key** (the LED of the
keyboard is under the `/sys/class/leds` of a Linux), the **dialog of the
box** (`zenity`), the **notification** (`notify-send`), the **file that
is opened with the program of the machine** (`xdg-open`), the **half of the
D-Bus** (`busctl`, a program of systemd), the **window of the script and
the GUI** (the helper is a program of Python with the GTK of the box, and
the machine of the measurement has the `python3.12` and not the name
`python3`, and it has no PyGObject), and the **DPI of the screen**, which
is asked of that same helper.

Each of them refuses now with the reason of the machine and not with the
error of a program that is not there, and the grid names each of them in
the cell that carries it.

**The space of a drive is carried.** The `df` of a FreeBSD answers the
space of a drive, and the `mount` of it publishes the table of the volumes
-- "/dev/vtbd0p3 on / (ufs, local, soft-updates)" -- and the type of the
volume comes from there. The label, the serial and the ejection of a drive
are read with the `lsblk`, the `eject` and the `udisksctl` of a Linux, and
a FreeBSD has none of them: those three refuse with the reason of the
machine, and the others answer.

### 2.1 The procfs of a FreeBSD is a mount that the tree needs

The memory of the process is read through `/proc/self/mem`, and the procfs
of a FreeBSD is **not mounted by default**. A machine without it answers
the read with the reason of the machine ("the memory of the process is
read through /proc/self/mem, and this machine has no /proc"), and the
script sees a failure where the tree has the capability.

The requirement of the host, then, is one line in `/etc/fstab` and a
mount:

```
procfs /proc procfs rw 0 0
```

```sh
mount -t procfs procfs /proc
```

The box of the measurement has it now, and the read of the process
answers: `numget-bad-address` says "the memory at the address was not
read" — the refusal of the *address*, and not of the machine.

**WHY the tree does not mount it itself:** the mount is a privilege of the
root, and the script of a user is not the root. The tree says why it
cannot read, and the machine says how to give it the mount.

### 2.2 The three defects that a run on the machine found

**The form of the `ps` of a FreeBSD is not the form of a Linux.** The tree
asked the table of the processes with `ps -ww -o pid=,ppid=,comm=`, and the
`ps` of a FreeBSD takes one keyword per `-o`: the list with commas is a
header of a column for it. The answer was the header `,ppid=,comm=` and a
column of pids, and the table of the tree came out **empty** -- and a
desktop that has no processes says so with the reason and never answers
zero for a question it cannot ask (`desktop/mod.rs`, the contract of the
processes). The `ProcessExist` of the machine answered `0` for every
process, the `ProcessGetName` and the `ProcessGetPath` said that the
process is not there, and the `init` of the machine was not there either.

The form of a FreeBSD is one keyword per `-o`, and the tree asks it that
way now:

```
ps -ww -o pid= -o ppid= -o comm=
```

**The name of the library of the cursor was the name of no library.** The
tree opened `libXfixes.so.6`, and the soname of the XFixes is
`libXfixes.so.3` -- in the X.Org of a Linux and in the ports of a FreeBSD.
The name with the six is of a library that no machine of the lab has, and
the shape of the pointer refused on both with the reason of a library that
was not there.

**And the structure of the image of the cursor was a word long.** The
`cursor_serial` of the `XFixesCursorImage` is a `CARD32`, and the mirror
of the tree had it as a number of eight bytes: the pixels and the atom of
the structure were read from the wrong place, and the name of the cursor
with them.

What the two machines answer now:

| The question | The answer |
|---|---|
| the table of the processes | `process-exist-script=yes`, `process-name-script=ahk`, `process-path-script=/tmp/ahk-tree/target/debug/ahk` |
| the shape of the pointer | `cursor-shape=no-name` -- the XFixes is there and the server has no name for the cursor of the pointer, and the call refuses with that reason |

**The path of a program is the link of the `/proc`.** The `comm` of the `ps`
of the BSDs is the *name* of the executable, and the contract asks for the
path of it. A Mac has the `proc_pidpath` of the C library, and a FreeBSD
has the `exe` of its `/proc` -- the same mount that the memory of the
process needs (§2.1), and the same link that a Linux has.

### 2.3 The Windows, measured

The Windows measurement runs on the owner's machine: the runner
of the tree is a binary of Windows, and the runner answers a box of a
message with OK without showing it, so no window of a measurement stays on
the desktop.

| The question | The answer |
|---|---|
| the eight names of `WinGetCapability` | `WindowList=1`, `AlwaysOnTopGet=1`, `AlwaysOnTopSet=1`, `WindowEnabledGet=1`, `ControlEnabledGet=1`, `WindowActivate=1`, `WindowMinimize=1`, `WindowClose=1` — and every one of them was `0` before the fix |
| the close of a window of another program | `winclose-of-a-foreign-window=OK`, and the window is gone (`notepad-still-there=0`) |
| the minimize and the restore | `winminimize=OK`, `minimized=1` (the bit `WS_MINIMIZE` is there), `winrestore=OK` |

---

## 3. Four defects that a run on a machine finds and a compile does not

**The mirror of `XKeyEvent` was a word short.** The header of Xlib has
`int x, y; int x_root, y_root; unsigned int state;` — the two fields of the
root are between the place of the pointer and the state of the modifiers.
The mirror of the tree did not have them, so it read the place of the
pointer as the state: the state of a key came as `640` and the keycode as
`514`, and no grab of a hotkey could ever match. The offsets are now 80 and
84, and the `assert!`s of the tree pin them.

**A call with no library fell on a FreeBSD and not on a Linux.** The
`RTLD_DEFAULT` of a Linux is the `NULL` -- the global scope of the process --
and the one of a Mac and of a FreeBSD is the `-2`. With the value of a Mac
on a Linux, the `dlsym` took a handle that is not a handle, and the tree
went down.

**The library of RandR of a FreeBSD has the API of the version 1.4 and not
the one of the version 1.5.** The one of a Linux has the two. The tree
asked for the six functions and refused the monitors; now it uses the API
of the version 1.5 when it is there, and the one of the version 1.4 when
it is not -- and the shape of the monitor is the same in the two.

**`A_OSType` of a FreeBSD was `UNKNOWN`.** The tree knew only the Windows,
the Mac and the Linux. The answer of a machine is its name.

---

## 4. The measurement that was wrong

The first probe of the hotkeys said `SILENT`, and the tree was right: the
probe used a fat arrow (`(*) => fired := "fired"`), and a fat arrow **takes
the variables by value** -- the write of it does not reach the variable of
the script. The measurement had to be changed, not the tree.

That is the rule of the port: **a probe that answers what it does not
measure lies with the mouth of the tree**, and the first thing to confirm
is the probe.

---

## 5. The macOS, and what a Mac still needs

The macOS desktop is the CoreGraphics and the Accessibility of
ApplicationServices. What the code carries today:

| The area | What it is |
|---|---|
| the windows of the session | `CGWindowListCopyWindowInfo` lists them, and the pid of each is in the listing (`macos/windows.rs:128`) |
| the read of a window | the Accessibility reads the title of the window of the focus (`macos/windows.rs:457-515`), and the children of a window are the text and the controls of it (`macos/accessibility.rs`); the name of the file of the program of a window comes from the kernel (`proc_pidpath`), so the criterion of the executable answers on a Mac as it does on a Linux |
| the write of a window of another program | `AXPosition` and `AXSize` write the place and the size, `AXTitle` writes the title, `AXRaise` brings the window to the front, `AXMinimized` restores, `AXHidden` hides/shows the application, and `AXPress` closes/minimizes/zooms (`macos/accessibility.rs`) |
| the memory of the process | `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process (`native.rs`, the module of the memory) |
| the boxes | the helper of the window draws the box of a message (an `NSAlert`) with the icon of the script and v1/v2 option icon styles (`16`/`32`/`48`/`64`), honors `AHK_MSGBOX_OK` in headless CI, waits without a 5-second timeout, and falls back to `osascript` if PyObjC is absent; `osascript` answers input boxes, open/save file pickers, folder open pickers, folder save/name via `choose file name`, and notifications (`macos/dialogs.rs`) |
| the hotkeys, hotstrings and `InputHook` | `RegisterEventHotKey` of Carbon for standard key chords, plus CoreGraphics `CGEventTap` (`CGEventKeyboardGetUnicodeString`) for hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, BackSpace undo, Unicode layouts), keyboard-hook keybindings (`*`, `~`, `$`, `Up`, `a & b`, `<^`/`>^`), and live `InputHook` keyboard/mouse events with per-key suppression (`macos/hotkeys.rs`) |
| the object model | native COM shims (`Scripting.Dictionary`, `WScript.Shell`, `FileSystemObject`, `WinHttp`/`MSXML2`, `ADODB.Stream`) plus `NSAppleScript` application automation with `ComObjQuery` sub-target scoping (`tell application "X" to tell <target> to ...`) and `ComObjConnect` (`macos/applescript.rs`) |
| the messaging | script window & broadcast queue plus native Win32 message translation for foreign macOS windows (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SETFOCUS`, `WM_SYSCOMMAND` `SC_MINIMIZE`/`SC_MAXIMIZE`/`SC_RESTORE`/`SC_CLOSE`, `WM_CHAR` via `CGEventPostToPid`, and `WM_USER`/`WM_APP`) |
| the GUI | the PyObjC AppKit helper (`helper/ahk-gui-mac.py`), shipped in the release; `scripts/check-the-helpers.py` verifies **64/64 ops carried, 0 refused** (window, common controls, `ListView` via `NSTableView`, `TreeView` via `NSOutlineView`, `Tab`, `Slider`/`Progress`/`UpDown`/`DateTime`, menu bar + popup menus, tooltips, edit caret/cursor, second values, and combo/list selection & dropdown) |
| the shape of the pointer | queried natively from AppKit `NSCursor` (`currentSystemCursor`, falling back to `currentCursor`) via `objc_msgSend` (`macos/desktop.rs`) |
| the keyboard layout | Carbon `TISCopyCurrentKeyboardInputSource` + `TISGetInputSourceProperty(kTISPropertyInputSourceID)` (`macos/desktop.rs`) |
| the drives of the machine | space (`df` + `getfsstat`), drive list, label, serial/UUID, optical status, eject, retract, rename, and APFS lock/unlock (`diskutil apfs lockVolume`/`unlockVolume` with `unmount`/`mount` fallback) (`desktop.rs`, `drives.rs`, `macos/tools.rs`) |
| the bus of the accessibility | the bus is a thing of a Linux session; a Mac has the Accessibility of the machine, and the questions that need the bus (the visibility and the state of a control of another program, the items of a list, the window under the pointer) refuse with that reason |
| the sound of the machine | CoreAudio multi-device volume (`kAudioHardwareServiceDeviceProperty_VirtualMainVolume` / `kAudioDevicePropertyVolumeScalar`) and mute (`kAudioDevicePropertyMute`) for both default and non-default output/input devices (`macos/sound.rs`), with AppleScript fallback on the default device and audio playback via `afplay` |

What a Mac still needs, and what the plan of the compatibility says of it:

| The area | The work |
|---|---|
| the always on top, the alpha and the shape of a window | the Accessibility has no attribute of that kind: the calls refuse with that reason |
| the save mode of a folder | closed: `DirSelect` option bit `2` (editable name / save path) routes to `choose file name` (`macos/dialogs.rs::choose_a_name`), returning the POSIX path |
| the icon of the options of the `MsgBox` | closed: the box is drawn by the helper of the window, and the icon of the box is the icon of the script -- the icon that the script gives to the tray, and the tray of the session of a Mac is a thing of the session of the box |
| the interface of the object of the AppleScript | closed: `ComObjQuery` gives the sub-target of an application and `ComObjConnect` connects a handler to it (`macos/applescript.rs`) |

**None of the macOS path was run.** There is no Mac on the lab: the two
darwin targets are type-checked and clippy-clean, the shape of the script
of the AppleScript and of the box of a message is unit-tested, and a Mac
would have to show the rest -- the Accessibility permission given to the
runner, the window found by its title, the place and the size written by
the application, the buttons pressed, the children read with their roles,
the path of the place named by the save panel, the name of the button of
the box, the Automation permission of the application asked by the object
model, the helper drawing the window, and the tap of the keyboard seeing
the characters of a hotstring and the key of a wildcard.

**The cells of the macOS are what the code does, and not what a Mac
answered.** The whole column of the macOS is a promise that a Mac has not
kept yet -- the sound of it, the space of a drive and the shape of the
pointer -- and the first run of a Mac is what proves it. The line that says it is here so
that nobody reads a green cell as a measurement.

**The shapes are the shapes of the SDK.** The declarations of the macOS are
written by hand, and a shape that is a word off reads the wrong place: the
`cursor_serial` of the `XFixesCursorImage` of a Linux is a `CARD32`, and
the mirror of the tree had it as a number of eight bytes -- the name of
the cursor came from the wrong place with it. The shapes of the macOS
were checked against the headers of the SDK: the `struct statfs` of the XNU
(`bsd/sys/mount.h`) has the `f_fssubtype` that the tree declares, the
names of it are of sixteen and of a thousand and twenty-four bytes, and the
size of the structure is the 2168 that the tree asserts; the `CGRect` is
thirty-two bytes, the `EventHotKeyID` and the `EventTypeSpec` are eight,
and the `AudioObjectPropertyAddress` is twelve.

### 5.1 What a Mac did not carry, and what would carry it

The list is here so that the next reader does not look for it again. Each
line was a part that a Mac did not carry, with what would carry it and what
would prove it; most of them are closed now and say so.

| The part | What a Mac does | What would carry it | What would prove it |
|---|---|---|---|
| the icon of the options of the `MsgBox` (16/32/48/64) | **closed**: mapped to `NSAlertStyleCritical`/`Warning`/`Informational` + standard caution/info icons when no custom script icon is set (`macos/tools.rs`, `ahk-gui-mac.py`) | implemented | a macOS run showing critical/warning/info alerts |
| the name of a monitor | the name is the empty text, and CoreGraphics publishes no friendly name | `NSScreen.localizedName` of AppKit | a run that asks for the name of the first monitor |
| the state of the zoom of a window | `WinGetMinMax` answers the state of minimize; zoom is answered as neither | Accessibility does not publish zoom state | a run that zooms a window and asks for the state |
| the shape of the pointer | **closed**: queried natively from AppKit `NSCursor` (`currentSystemCursor`, falling back to `currentCursor`) via `objc_msgSend` (`macos/desktop.rs`) | implemented | a run that asks for the cursor shape |
| the layout of the keyboard | **closed**: Carbon `TISCopyCurrentKeyboardInputSource` (`macos/desktop.rs`, `macos/ffi.rs`) | implemented | a run that asks for `keyboard_layout_name` |
| the bus of the accessibility | questions requiring Linux AT-SPI D-Bus refuse with the macOS reason | macOS Accessibility already answers text/roles/controls for native apps | a run querying external app controls |
| the mute of the microphone | **closed**: CoreAudio `kAudioDevicePropertyMute` on input scope (`macos/sound.rs`) | implemented | a run toggling `SoundSetMute(..., "Microphone")` |
| the label, the serial and the ejection of a drive | **closed**: `diskutil info`, `diskutil list`, `diskutil eject`, `diskutil rename` (`desktop.rs`, `drives.rs`, `macos/tools.rs`) | implemented | a run querying `DriveGetLabel`/`DriveGetSerial`/`DriveGetList` |

**The points and the pixels.** The space of the screen, of the windows and
of the pointer of a Mac is in **points**, and the contract of the traits
says pixels. The choice of the tree is deliberate and self-consistent
(`macos/screen.rs`): the capture of the screen takes the region in points
and gives the pixels of the device, and the picture is put back in the
space of the screen. Settling it is a decision of the owner of the
contract, and not a change of the code.

**The instrument does not count a Mac.** `scripts/dump-desktop-gaps.py`
reads the source with a regex, and the body of a Mac is inside a
`#[cfg]` arm -- the arm that a Mac takes and the one it does not are the
same method of the Lab. The instrument would have to read the arms and
know which one a Mac takes, and the arms of the tree carry the text of
the reason inside them: a reader that counts the arms by the text would
count the arms of the other hosts as well. The row of the macOS in
`pending.md` says "native" for that reason -- it is a row that says that
the machine is not counted, and not a row that says that it has no gap.

What the macOS carries and what it does not is in the table above, and
the gaps of the tree are in the grid of the capabilities, where each
cell names the part that refuses.

---

## 6. The grid, and what a change has to touch

The grid is a reading of two facts and a rule (`scripts/gen-capability-matrix.py`):
the names of the surface (`crates/ahk/reference/*.surface.tsv`), the facts
(`crates/ahk/reference/ahk_platforms.py`) and the areas
(`scripts/surface_areas.py`). A name inherits the weakest status of the
capabilities it needs.

**A change in the Rust moves nothing in the grid.** It moves something when
the status of the capability is edited in `ahk_platforms.py` and the pages
are written again:

```sh
python scripts/gen-capability-matrix.py            # writes the three pages
python scripts/gen-capability-matrix.py --check    # the drift gate
```

The other instrument is a measurement of the code:
`scripts/dump-desktop-gaps.py` parses the traits and the backends and says
what each backend does not carry. It has no `macos` row and no `freebsd`
row: a Mac lives inside the `lab` files behind a `cfg`, and a FreeBSD lives
inside the `x11` files.
