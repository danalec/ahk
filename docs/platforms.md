# The platforms

What runs where, what each platform gives and what it refuses, and the
floor of each. The measurements of this page were taken on the Windows
host of the tree and on the XP guest of the lab, and they are the ones
the claims below rest on.

The other document of the pair is
[`desktop-backend.md`](design/desktop-backend.md): it says what each capability
*answers*, this one says where the tree *runs* and what the floor of a
build is.

## Platform & installation portal

| Operating system | Install guide | Platform details | Capabilities & deep dives |
|---|---|---|---|
| **Windows** (10/11 x64, 11 ARM64, 32-bit, XP/7) | [windows-install.md](installs/windows-install.md) | [platforms/windows.md](platforms/windows.md) | [windows-backend.md](windows-backend.md), [windows-legacy.md](windows-legacy.md) |
| **Linux** (Wayland & X11, `.deb`, `.rpm`, AUR) | [linux-install.md](installs/linux-install.md) | [platforms/linux.md](platforms/linux.md) | [desktop-backend.md](design/desktop-backend.md), [wayland-toplevel-enumeration.md](wayland-toplevel-enumeration.md) |
| **macOS** (Apple Silicon, Intel, Universal2) | [macos-install.md](installs/macos-install.md) | [platforms/macos.md](platforms/macos.md) | [freebsd-macos-audit.md](freebsd-macos-audit.md), [dllcall-macos-report.md](internal/dllcall-macos-report.md) |
| **FreeBSD** (native X11) | [freebsd-install.md](installs/freebsd-install.md) | [platforms/freebsd.md](platforms/freebsd.md) | [freebsd-macos-audit.md](freebsd-macos-audit.md) |
| **Embedded / `no_std`** | [install.md#verify-checksums--build-from-source](install.md#verify-checksums--build-from-source) | [The language crate is portable](#the-language-crate-is-portable) | [capabilities.md](capabilities.md) |


## The four crates

| Crate | `std` | What it is | Where it runs |
|---|---|---|---|
| `ahk` | optional -- it is `no_std` without the default feature | the language: lexer, AST, parser, runtime, the built-in table, the class library | anywhere Rust builds: a microcontroller, a WASM host, a 32-bit Windows, a Linux box, a FreeBSD box |
| `ahk-box` | required | the desktop backend: the uinput keyboard, the absolute pointer, `grim` captures, the Wayland toplevel enumeration, an X11 path, the Windows desktop of `user32`/`gdi32`/`advapi32`, the files, the native calls | Linux; FreeBSD for the X11 path; macOS for the CoreGraphics, the Accessibility and the helper of a Mac; Windows for the `windows` module; on every other host it compiles and refuses, with the reason |
| `ahk-cli` | required | the runner: a script on stdin, a report on stdout | wherever `std` runs |
| `ahk-dll` | required | embeddable AutoHotkey_H `cdylib` and COM server (`v1`, `v2-shape`, and `mini` profiles) | wherever `std` builds (Windows C ABI / COM exports; host `cdylib` elsewhere) |

The dependency runs one way: `ahk-cli` -> `ahk-box` -> `ahk`, and
`ahk-dll` -> `ahk`. The language crate knows nothing about the box: it is
handed a `Desktop` implementation, which is why the language can be tested
against a fake that records the calls.

---

## The map

The twenty-three capabilities of a desktop, and what each platform answers.
The cell says *how*, and the long form of the refusals is in
[`desktop-backend.md`](design/desktop-backend.md).

| Capability | Linux + Wayland | Linux + X11 | FreeBSD | macOS | Windows |
|---|---|---|---|---|---|
| Keyboard | uinput device with universal XKB layouts (`libxkbcommon.so.0` + built-in fallback) and ISO 14755 Unicode fallback | XTEST through Xlib + universal XKB layouts | XTEST + `XGetKeyboardControl` lock LEDs through Xlib + `setxkbmap` when installed | CoreGraphics events (`CGEventPost`, Accessibility) + Carbon TIS keyboard layout (`TISCopyCurrentKeyboardInputSource`) | `SendInput` and `WH_JOURNALPLAYBACK` (`SendPlay`) + `BlockInput` of user32 |
| Pointer | live compositor/XWayland cursor position & shape (Hyprland, GNOME Bridge/Eval, XFixes, PipeWire/XCursor opt-in, AT-SPI2 role fallback) + absolute uinput pointer | XTEST, honours the focus; XFixes cursor shape | XTEST, honours the focus; XFixes cursor shape | CoreGraphics events (`CGEventPost`, Accessibility) + AppKit `NSCursor` (`currentSystemCursor`) cursor shape | `SendInput` of user32 |
| Screen | `grim`, `spectacle`, `gnome-screenshot`, `xdg-desktop-portal`, or `import` (with in-process PNG crop) | `XGetImage`, `XDisplayWidth`/`XDisplayWidthMM` DPI, and RandR through Xlib | `XGetImage`, `XDisplayWidth`/`XDisplayWidthMM` DPI, and RandR through Xlib | `screencapture`; size, DPI, and monitors from CoreGraphics | `BitBlt` and `GetDIBits` |
| The reading of a window | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` + `zwlr_foreign_toplevel_management_unstable_v1` + compositor IPC (Hyprland, Sway, Niri, KWin, GNOME Bridge/Eval, XWayland) + `/proc`/`.desktop` PID & exe correlation + AT-SPI2 controls/caret/styles (plus optional `AHK_OCR_TEXT=1` OCR fallback) | the Xlib toplevel list + ICCCM `WM_HINTS` + AT-SPI2 controls | the Xlib toplevel list | `CGWindowListCopyWindowInfo` for listing/pid (`proc_pidpath` exe) + Accessibility (`AXChildren`) for text and controls | `EnumWindows` and the criteria of user32 |
| The window of the script | the GTK helper of the window (including Cairo/RGBA `WinSetRegion`, `WinSetTransColor`, click-through, and synthetic control handles) + StatusNotifierItem tray helper | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper (`python3` or versioned `python3.X` such as `python3.12` + PyGObject/GTK3) | the PyObjC AppKit helper (`ahk-gui-mac.py`, 65/65 tree ops carried (67 total), 0 refused) | the windows of user32 |
| The change of a window of another program | `zcosmic_toplevel_manager_v1` + `zwlr_foreign_toplevel_management_unstable_v1` + compositor IPC (Hyprland, Sway, Niri, KWin, GNOME Bridge `--install-gnome-bridge` / Eval) + XWayland (`libX11`/`libXext` opacity, above, title, borderless, XShape) + optional `AHK_WAYLAND_DRAG_MOVE=1`; compositors exposing none of those answer the reason | the Xlib toplevel list + the EWMH | the Xlib toplevel list + the EWMH | Accessibility (`AXPosition`, `AXSize`, `AXTitle`, `AXRaise`, `AXMinimized`, `AXHidden`, close/minimize/zoom buttons) | `EnumWindows` and the criteria of user32 |
| Clipboard | `wl-paste` / `wl-copy` | `xclip` or `xsel` | the selections of the X server | `pbpaste` / `pbcopy` | the clipboard of user32 |
| Sound | `pactl` for sink and source, `paplay` for playback | `pactl` for sink and source, `paplay` for playback | native FreeBSD base `/usr/sbin/mixer` for master & microphone volume/mute; `paplay`/`pw-play`/`play`/`aplay` for playback | CoreAudio multi-device volume (`vmvc`/`volm`) & mute (`mute`) with AppleScript fallback + `afplay` for playback | the endpoint volume of WASAPI (Vista); `PlaySoundW` for playback; on XP the mixer of winmm answers |
| Dialogs | `zenity` | `zenity` | `zenity` / `notify-send` from FreeBSD ports | `osascript` (input box, open/save file pickers, folder open picker, folder save/name via `choose file name`, notifications) + PyObjC `NSAlert` `MsgBox` with script & option icons (`16`/`32`/`48`/`64`, `osascript` fallback) | the `IFileDialog` of the shell (Vista); on XP the common dialogs of comdlg32 answer |
| Hotkeys | live `/dev/input/eventN` (`evdev`) hotkeys, hotstrings, and selective per-key `InputHook` capture (`EVIOCGRAB` + `/dev/uinput` pass-through + shared watcher) | `/dev/input/eventN` (`evdev`) + `uinput` selective capture, with X11 `XGrabKey` + XInput2 (`libXi.so.6`) + `XGrabKeyboard` fallback | X11 `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) hotstrings, hook hotkeys (`*`, `~`, `$`, `a & b`, `<^`/`>^`), and `XGrabKeyboard` selective `InputHook` | `RegisterEventHotKey` of Carbon for key chords; CoreGraphics `CGEventTap` (`CGEventKeyboardGetUnicodeString`) for hotstrings, hook keybindings, and live selective `InputHook` | `RegisterHotKey`, and the low-level hook (`SetWindowsHookExW` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL`) for `InputHook` and hotstrings |
| Processes | `sh -c` + `pidfd_open` `ProcessWaitClose` + `#SingleInstance` | `sh -c` + `pidfd_open` `ProcessWaitClose` + `#SingleInstance` | the table of processes with `ps`, and the path of a program via `/proc` | `sh -c` + `ps` + `proc_pidpath` | the processes of kernel32 |
| Files | the filesystem + `.desktop` `X-AHK-*` shortcut metadata | the filesystem + `.desktop` `X-AHK-*` shortcut metadata | the filesystem + `.desktop` shortcuts + `xdg-open` | the filesystem + `.desktop` shortcuts + `open` | the filesystem -- works |
| Network | `curl` | `curl` | `curl` | `curl` | `curl` -- works (Windows 10 1803 and later) |
| Native calls (`DllCall`) | `dlopen` / `dlsym` (`x86_64` + `aarch64`), `SIGSEGV`/`SIGBUS` guard, `errno` <-> `A_LastError` | `dlopen` / `dlsym` (`x86_64` + `aarch64`), `SIGSEGV`/`SIGBUS` guard, `errno` <-> `A_LastError` | `dlopen` / `dlsym` (`x86_64`), the name of a library resolved by its extension and its `lib` prefix | `dlopen` / `dlsym` -- works | `LoadLibraryW` / `GetProcAddress` -- works |
| Machine | the Linux machine | the Linux machine | the environment | the Unix machine | the environment (`USERNAME`, `COMPUTERNAME`) |
| Pictures | `png` + universal Linux capture | `png` + `XGetImage` | `png` | `png` | `png` for a file, the capture for the screen |
| Timers | modelled, not real | modelled | modelled | modelled | modelled |
| GUI and menus | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper (`python3` or versioned `python3.X` + PyGObject/GTK3) | the PyObjC AppKit helper (`ahk-gui-mac.py`, 65/65 tree ops carried (67 total), 0 refused) | the windows and menus of user32 |
| Object model | native Linux COM shims (`Scripting.Dictionary`, `WScript.Shell`, `FileSystemObject`, `WinHttp`/`MSXML2`, `ADODB.Stream`) + D-Bus (`busctl` / `dbus-send` fallback) | native Linux COM shims + D-Bus (`busctl` / `dbus-send` fallback) | native COM shims + session D-Bus (`dbus-send` / `dbus-monitor`) | native COM shims + AppleScript (`NSAppleScript`, `ComObjQuery` sub-target scoping, `ComObjConnect`) | COM (`ComObject`) |
| Messaging / events | script window & broadcast queue + Win32 message translation (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SYSCOMMAND`, `WM_CHAR`) + cross-script `$XDG_RUNTIME_DIR/ahk/<pid>.sock` IPC + XWayland `XSendEvent` | X11 ClientMessage (`XSendEvent`) + the event queue | the X11 way, if Xlib is there | script window & broadcast queue + Win32 message translation (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SYSCOMMAND`, `WM_CHAR` via Accessibility & `CGEventPostToPid`) | `SendMessage` / `PostMessage` / `OnMessage` |
| Memory of the process | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, and the procfs of a FreeBSD is a mount that the host needs (`procfs /proc procfs rw 0 0` in `/etc/fstab`) | `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process; the memory of another process needs the right of the debugger | `ReadProcessMemory` |
| The drives | `lsblk`, `eject`, `udisksctl`, `df` | `lsblk`, `eject`, `udisksctl`, `df` | `df` + `mount`, `sysctl kern.disks`, `glabel`, `geom disk list`, `tunefs`, `cdcontrol` + `CDIOCPREVENT`/`CDIOCALLOW` | `df` + `getfsstat` + `diskutil` (`list`, `info`, `rename`, `eject`, `apfs lockVolume`/`unlockVolume`, `unmount`/`mount`) | `DeviceIoControl` of the drive of Windows |
| The registry | the hives of `advapi32`, and the file store of the tree under `$XDG_CONFIG_HOME` (with the bridge of the Wine when there is one) | the same | the file store of the tree under `$XDG_CONFIG_HOME` | the file store of the tree under `~/Library/Application Support` | the hives of `advapi32` |

The refusals are the point of the design: a question the machine cannot
answer fails with the reason, and it never answers `false` and never
answers zero. So a script on a host that cannot do the thing says so,
and a client reads the reason out of `error` of the report.

The map answers how a capability is done. The question a script asks is
per name, and the answer is the grid of
[`capabilities.md`](capabilities.md): the same capability on each host,
and every name of the v2 with the capability it needs and the status it
inherits -- `capabilities-v1.md` is the same grid for the v1. The
generator is `scripts/gen-capability-matrix.py`, and a name whose status
no document measures is `Unknown` there rather than a guess.

Two lines of the table are worth reading twice, because they are gaps
and not refusals by design:

- **The registry is the registry of the machine on Windows** -- the
  hives of `advapi32` (`crates/ahk-box/src/windows/machine.rs`). On Linux,
  when `WINEPREFIX` is present (or `~/.wine`), `RegRead`/`RegWrite`/`RegDelete`/
  `Loop Reg` bridge directly to Wine's `user.reg`, `system.reg`, and
  `userdef.reg`; otherwise (and on macOS/FreeBSD) they use a file store under
  `$XDG_CONFIG_HOME` (`crates/ahk-box/src/registry.rs`) or
  `~/Library/Application Support`.
- **The GUI of the tree is a program of its own** -- the helper of
  `python3` (with automatic `python3.13`..`python3.9` fallback for FreeBSD)
  and a toolkit (`crates/ahk-box/src/gui.rs`). On macOS, the PyObjC AppKit
  helper (`crates/ahk-box/helper/ahk-gui-mac.py`) carries all 65 tree GUI ops
  (67 total ops known, 0 refused), including `ListView` (`NSTableView`), `TreeView`
  (`NSOutlineView`), `Tab`, `Slider`/`Progress`/`UpDown`/`DateTime`, menu
  bars, popup menus, tooltips, edit caret/cursor, and `NSAlert` `MsgBox`.

---

## The language crate is portable

The language crate does no I/O of its own, and it needs no operating
system at all. Turn the `std` feature off and the crate is
`#![no_std]` (`crates/ahk/src/lib.rs:1`): the whole of its `std` surface
is a handful of lines, each behind `#[cfg(feature = "std")]` -- the clock
(`SystemTime::now`, `thread::sleep`), the timezone (`env::var("TZ")` and
the TZif file), and the `std::error::Error` impls. The rest is `core`
and `alloc`.

The clock is the one thing the host has to supply: the `Clock` trait
(`crates/ahk/src/runtime.rs:1113-1129`) is where the time and the pause
come from, and `Runtime::with_clock` is the entry point of a host with
no `std`.

The targets that build, measured:

```sh
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
cargo build -p ahk --no-default-features --target x86_64-unknown-none
cargo build -p ahk --no-default-features --target i686-pc-windows-gnu
cargo build -p ahk --no-default-features --target i686-pc-windows-msvc
```

The last two are the interesting ones: a 32-bit Windows, where the
operating system of the machine may be much older than the Windows 10
the toolchain asks for -- see [Windows XP](platforms/windows.md#windows-xp).

---

## The targets

| Target | `ahk` (no_std) | `ahk-box` + `ahk-cli` | In the release workflow |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | yes | yes | yes, glibc 2.31 and later |
| `aarch64-unknown-linux-gnu` | yes | yes | yes, glibc 2.31 and later |
| `x86_64-pc-windows-msvc` | yes | yes | yes, Windows 10 and later |
| `aarch64-pc-windows-msvc` | yes | builds; the native call is refused, the trampoline of the machine is not written | yes -- `aarch64-windows`, Windows 11 on ARM, built on the runner of the ARM |
| `i686-pc-windows-msvc` | yes | builds, needs a Windows SDK | no |
| `i686-pc-windows-gnu` | yes | builds, needs the MinGW | no |
| `i686-win7-windows-gnu` | yes | builds: nightly, `-Z build-std`, the `std` patched for XP; the gate passes | yes -- `i686-windows-xp` |
| `x86_64-win7-windows-gnu` | yes | builds: the same, with the stub of `libgcc_eh`; the gate passes | yes -- `x86_64-windows-xp` |
| `x86_64-apple-darwin` | yes | yes | yes -- `x86_64-macos`, floor 10.13 |
| `aarch64-apple-darwin` | yes | yes | yes -- `aarch64-macos`, floor 11.0; cross-compiled on the runner of the Intel |
| `x86_64-unknown-freebsd` | yes | yes | no |
| `thumbv7em-none-eabihf` | yes | no | no |
| `x86_64-unknown-none` | yes | no | no |

The Linux assets are built inside a container and not on the runner of the
workflow, because glibc 2.31 is the floor the release notes promise and the
image of the runner (Ubuntu 24.04, glibc 2.39) would make a binary that does
not run on the older systems (`.github/workflows/release.yml:57-64`).

The image is `rust:1.98-slim-bullseye` -- the variants of bullseye of the
image of rust stop at 1.98, and the Docker Hub carries no
`1.100-slim-bullseye` -- and the toolchain the tree asks for is installed
inside it: the step reads the `rust-version` of the manifest and `rustup`
installs it before the build. The floor of glibc is the one of the image and
the floor of the toolchain is the one of the manifest, and a floor written in
two places is a floor that drifts. The two assets stopped building when the
floor of the workspace moved to 1.100, and the cargo of the image said so
(`rustc 1.98.0 is not supported by the following packages`, measured in the
run of the release of 0.8.0).

The floor is measured, not assumed: the asset of x86_64 built inside the image
asks for `GLIBC_2.30` at most (`readelf --dyn-syms`), and the toolchain of the
arm -- the `rustc` and the `cargo` of 1.100.1 -- asks for `GLIBC_2.17`, which
the glibc 2.31 of the image of the arm carries.

The assets of a Mac are built with the floor of the machine named by the
`MACOSX_DEPLOYMENT_TARGET` of the build, and the floor is measured on
the binary before the archive is made
(`scripts/macos/floor.sh`): the load commands of the Mach-O say which
version of the system the binary asks for, and the libraries it links say
which machine it needs -- a binary that links a library of a package
manager is a binary that runs on one machine and on no other.

---

## The gate

The gate of the tree builds on Ubuntu 24.04, on Windows 2022 and on macOS
15 of the Intel, and builds the language crate for the two bare-metal
targets beside them (`thumbv7em-none-eabihf` and `x86_64-unknown-none`).
It runs `clippy`, the suite, the parity of the surface of the three
dialects, and the checks of the documents (`.github/workflows/ci.yml`).

The target of the ARM of a Mac is cross-built and clippy-checked on the
runner of the Intel, the way the release builds the asset. The gate does
not ask for the runner of the arm: it is scarce, its queue cancels the
job, and a queue that cancels a job must not close the gate of the tree.
The run of the AArch64 trampoline on a real Mac is therefore not part of
the gate; the build still reads the code of the `target_arch = "aarch64"`.

The gate of the XP floor is the other one: `scripts/xp/gate.py` reads
the import table of a PE and fails when the binary asks for a symbol
the XP machine does not have -- or for a symbol nobody asked the
machine about. The authority is the measurement
(`scripts/xp/floor-xp-sp3.txt` and `scripts/xp/floor-xp-x64.txt`), not
a list of quotations: a floor that was not measured is a floor that is
guessed. The CI runs it over the two XP builds (the `windows-xp` job
of `.github/workflows/ci.yml`), through `scripts/xp/release.ps1`.

The gate of the floor of a Mac is `scripts/macos/floor.sh`, and the gate
runs it on the runner of the Intel, over the binary of the Intel and the
cross-built binary of the ARM.

The release workflow builds nine assets: `x86_64-windows`,
`aarch64-windows`, `x86_64-linux-gnu`, `aarch64-linux-gnu`,
`x86_64-macos`, `aarch64-macos`, `universal2-macos` (the two of the Mac in
one file), and the two of the XP floor, `i686-windows-xp` and
`x86_64-windows-xp`. The project is released (v0.9.11, tag `v0.9.11`); the
workflow builds the assets and a tag publishes them.

`aarch64-windows` is the Windows 11 of a machine with a processor of the ARM.
It is built on the runner of the ARM (`windows-11-arm`), natively, and the
binary links the C runtime into itself the way the one of the x86_64 does:
measured on the host of the tree, the binary built without the flag imports
`VCRUNTIME140.dll` and the `api-ms-win-crt-*` set, and the one built with it
imports the DLLs of the system alone. The smoke test of the Windows compares
the machine of the file before it runs: the header of the PE carries a word
(`8664` for the x86_64, `aa64` for the ARM64), and a binary that carries
another one is not the asset its name says -- the Windows 11 of the ARM runs
an x64 under its emulation, so running is not the proof there. What the
binary does not carry is the trampoline of the native call: the machine is
not one of the four the trampoline is written for (`native.rs`), and a
`DllCall` -- and a call to an address, which is how the COM calls -- is
refused there with "this desktop cannot make a native call on this
machine.".

The two assets of Linux carry a package of each family of Linux beside the
archive, and the packages are made out of the archive by
`scripts/release/pack-linux.sh`: `ahk-v<version>-<asset>.deb` for Debian,
Ubuntu and Linux Mint, and `ahk-v<version>-<asset>.rpm` for Fedora, RHEL and
its rebuilds, and openSUSE. The archive of Linux carries the helpers of the
window and of the tray under `helper/`, because the runner looks for them
beside the file it was started from (`the_helper_of_the_window`, in
`crates/ahk-box/src/desktop.rs`) and a `Gui` without them refuses with the
reason of a desktop that makes no window. The packages put the binary and
its `helper/` under `/usr/lib/ahk` (the deb) or `/usr/libexec/ahk` (the rpm),
and `/usr/bin/ahk` is a link to the binary. Similarly, the macOS release
archives (`universal2-macos`, `aarch64-macos`, and `x86_64-macos`) bundle
`helper/ahk-gui-mac.py` beside `ahk` so macOS `Gui`, `MsgBox`, and tray helpers
work out of the box. The dependencies of the two
packages say the floor of the binary (`glibc 2.31`), and both recommend what
the backend opens when a script asks for it: the libraries of X11 and
`libxkbcommon`, and Python with GTK for the helpers. The workflow installs
the deb with `apt` on the runner and on a Debian, and the rpm with `dnf` on
a Rocky Linux, before either is attached.
[linux-install.md](installs/linux-install.md) is the same thing for someone new: how to install
on Linux, step by step, on each distribution.
