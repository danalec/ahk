# The compatibility plan of the capability grid

> **Status: executed, and merged into `master`.** The work of the plan is in
> the tree: the `InputHook` capture work, the macOS CoreGraphics `CGEventTap`
> hotstrings and `InputHook`, and the Windows `WH_KEYBOARD_LL` hotstrings and
> the `Pic`/`DropDownList`/`Tab2`/`Tab3` GUI control aliases.
>
> The macOS native-call work is in the tree as well. The record of it is the
> [analysis and the rationale](../internal/dllcall-macos-report.md) and the
> [acceptance criteria](../internal/dllcall-macos-implementation-prompt.md), and the
> measurements of the FreeBSD and of the macOS are in
> [`freebsd-macos-audit.md`](../freebsd-macos-audit.md).
>
> The section [What landed](#8-what-landed) is the order the work went in.

---

## 1. Why this plan exists

The grid in [`capabilities.md`](../capabilities.md) was first built with one
`windows` row, so `WinGetTitle` and `WinSetTitle` shared a status. Three
things were measured afterwards and changed the plan:

1. **The tree already behaves three ways with a window.** The v2 builtins read
   any window (`windows()`, `window_text(&id)`), change the script's own
   window (`the_window_of_the_script()` + `gui_*`), or change another program's
   window (`move_window(&WindowInfo)`, `set_window_title(&WindowInfo)` — which
   `crates/ahk/src/v1/windows.rs` uses throughout, and the v2 setters
   `WinSetStyle`/`WinSetTransColor`/`WinSetAlwaysOnTop` also use).
2. **`WinGetCapability` was broken on every backend.** The canonical list is
   eight names (`crates/ahk/src/builtins.rs:14577`); Windows returns English
   phrases (`crates/ahk-box/src/windows/desktop.rs:2574`), the Lab returns
   snake_case tokens (`crates/ahk-box/src/desktop.rs:2367`), X11 delegates to
   the Lab (`crates/ahk-box/src/x11.rs:3842`). A test masks it with a fake that
   returns the canonical names, so the suite passes while
   `WinGetCapability("WindowList")` answered `0` on Windows (measured). It is
   fixed now: every backend returns the canonical eight, each the subset it
   really carries (§6.2).
3. **macOS and FreeBSD were scored from prose, not from code.** The audits
   behind this plan found the prose stale in both directions (see §5).
4. **Wayland was green in the capability table but two defects hid it.**
   `wayland_windows()` filled `pid: 0` (`crates/ahk-box/src/desktop.rs:7437`),
   and both compositor-IPC helpers bailed when `window.pid == 0`
   (`desktop.rs:4664` and `:4704`) — so the Hyprland/Sway move and pin paths
   were **unreachable**, and a foreign `WinMove` always refused. FreeBSD's
   keyboard and pointer are XTEST (that part of the grid is right), and its
   hotkeys now use `XGrabKey` with XInput2 hotstrings and `XGrabKeyboard`
   `InputHook`, while `key_is_down` falls back to `XQueryKeymap` so
   `GetKeyState` answers correctly. Both defects are closed (§5).

The audits are therefore part of the plan: a cell is green only after the
defect that hides it is fixed, and §5 lists those defects.

Two decisions were taken with them:

- **Full means "carried by the backend".** This is how `docs/pending.md` already
  counts (`lab`: 0 of 349 gaps). A host whose compositor or tool cannot answer
  gets the reason at run time; that is a **caveat in the Notes**, not a lower
  status. This is what makes Wayland 100% green.
- **The seam and the setter fixes are written down in §6** with acceptance
  criteria, and they are in the tree.

---

## 2. The status rule

| The status | The meaning |
|---|---|
| 🟢 Full | the backend implements the capability; a host that lacks a protocol, tool or permission answers the reason at run time, and the caveat is in the Notes |
| 🟡 Partial | the backend implements a part of the capability, and a named part refuses on that host |
| 🟠 Planned | the backend does not implement the capability, and there is a named mechanism and work item |
| 🔴 Unsupported | no mechanism exists on that host |
| ⚪ Unknown | no measurement covers it |

The generator must assert that **every Wayland cell is 🟢** (the agreed
intent), and that **every non-🟢 cell has a roadmap entry** in §5.

---

## 3. The layout: three window rows

Replace the `windows` capability with three, routed by the path the name
takes:

| key | The name goes through | Examples |
|---|---|---|
| `windows_read` | `windows()`, `window_text(&id)`, `window_geometry`, `window_style`, `Control*` getters | `WinGetTitle`, `WinGetText`, `WinGetPos`, `WinExist`, `ControlGetText` |
| `windows_own` | `the_window_of_the_script()` + `gui_*` | v2 `WinMove`, `WinSetTitle`, `WinActivate`, `WinShow`/`WinHide`, `ControlMove`, `StatusBarGetText` |
| `windows_foreign` | `move_window(&window)`, `set_window_title(&window)`, `set_always_on_top(&window)` | all v1 mutators, `WinSetStyle`/`ExStyle`, `WinSetTransColor`/`Transparent`, `WinSetAlwaysOnTop` |

`caps_of` and `statuses_of` gain a `dialect` parameter: the v1 mutators go
through the foreign methods, the v2 mutators are mixed (see §6, item 3).
The existing unclassified-name gate forces a decision for every name.

---

## 4. The target grid

Under the status rule of §2, and with the macOS and the FreeBSD cells
verified against the code:

| Capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|
| Keyboard | 🟢 | 🟢 | 🟢 | 🟢 Accessibility | 🟢 XTEST |
| Pointer | 🟢 | 🟢 | 🟢 | 🟢 CoreGraphics + AppKit `NSCursor` (`currentSystemCursor`) | 🟢 XTEST + XFixes |
| Screen and monitors | 🟢 | 🟢 | 🟢 | 🟢 the size comes from CoreGraphics | 🟢 the RandR of the server |
| `windows_read` | 🟢 | 🟢 | 🟢 | 🟢 the listing of CoreGraphics, the text and the controls of the Accessibility | 🟢 |
| `windows_own` | 🟢 | 🟢 | 🟢 | 🟢 `ahk-gui-mac.py` (64/64 ops, 0 refused) | 🟢 GTK helper (`python3.X` discovery + PyGObject) |
| `windows_foreign` | 🟢 | 🟢 | 🟢 | 🟢 Accessibility (move, size, title, raise, close, minimize, maximize, restore, hide, show) | 🟢 |
| Clipboard | 🟢 | 🟢 | 🟢 | 🟢 text; all-formats partial | 🟢 X11 selections |
| Sound | 🟢 | 🟢 | 🟢 | 🟢 CoreAudio multi-device (`vmvc`/`volm`/`mute`) + AppleScript fallback + `afplay` | 🟢 native base `/usr/sbin/mixer` (master & mic volume/mute); playback via `paplay`/`pw-play`/`play`/`aplay` |
| Dialogs | 🟢 | 🟢 | 🟢 | 🟢 `NSAlert` `MsgBox` with script & option icons (`16`/`32`/`48`/`64`) + `osascript` (including folder save/name via `choose file name`) | 🟢 `zenity` / `notify-send` from ports |
| Hotkeys | 🟢 | 🟢 `evdev` + `uinput` selective capture & XI2 fallback | 🟢 `evdev` + `uinput` selective capture + shared watcher | 🟢 Carbon + `CGEventTap` (hotkeys, hotstrings, hook keybindings, selective `InputHook`) | 🟢 `XGrabKey` + XInput2 (`libXi.so.6`) hotstrings, hook keybindings & `XGrabKeyboard` selective `InputHook` |
| GUI and menus | 🟢 | 🟢 | 🟢 | 🟢 `ahk-gui-mac.py` (64/64 ops, 0 refused) | 🟢 GTK helper (`python3.X` discovery + PyGObject) |
| Object model | 🟢 | 🟢 | 🟢 | 🟢 native COM shims + AppleScript (`NSAppleScript`, `ComObjQuery` sub-targets, `ComObjConnect`) | 🟢 native COM shims + session D-Bus (`dbus-send`/`dbus-monitor`) |
| Messaging | 🟢 | 🟢 | 🟢 | 🟢 script window queue + Win32 message translation (`WM_CLOSE`/`WM_QUIT`/`WM_ACTIVATE`/`WM_SYSCOMMAND`/`WM_CHAR`) | 🟢 X11 ClientMessage |
| Process memory | 🟢 | 🟢 | 🟢 | 🟢 `mach_vm_read_overwrite` | 🟢 `/proc/self/mem`, and the reason when the procfs is not mounted |
| Native calls | 🟢 | 🟢 | 🟢 | 🟢 dlopen | 🟢 dlopen |
| Registry | 🟢 | 🟢 | 🟢 | 🟢 file store | 🟢 file store |
| Files / processes / network / pictures / timers / machine | 🟢 | 🟢 | 🟢 | 🟢 | 🟢 |
| The drives | 🟢 | 🟢 | 🟢 | 🟢 `getfsstat` + `diskutil` (space, list, label, serial, eject, retract, rename, APFS lock/unlock) | 🟢 `mount` + `sysctl`/`glabel`/`geom`/`tunefs`/`cdcontrol` + `CDIOCPREVENT`/`CDIOCALLOW` |

Wayland is green in every row by the §2 rule; the compositor caveats live in
the Notes (a compositor that publishes no protocol for another program's
window answers the reason instead of the change).

---

## 5. The roadmap

Each row was a capability cell that was not 🟢, the work that turned it green,
and where the work went. Every row is **done** now. All of it runs on the branch `feat/macos-bsd-native`.

The section is a checklist now: every row is **done** or **open**, and the
state is the state of the tree, not the state that the plan hoped for. The
evidence of a row that is done is a measurement on the machine that
measures, or a build of the target.

| Host | Cell | State | The work | The evidence |
|---|---|---|---|---|
| FreeBSD | `native` | **done** | six `cfg` widenings, no new assembly: the `x86_64` SysV trampoline is the same ABI (`native.rs:276`), `RTLD_DEFAULT` is `-2` as on macOS (`:691`), `dlopen`/`dlsym` live in libc so **no `libdl`**, and `standard_symbol` needs a FreeBSD arm (`:729-747`) | the loader is `cfg(any(linux, macos))` at `native.rs:671`; `SUPPORTED` excludes FreeBSD at `:573-586`; measured on the box: `libc.so.7-strlen=5`, and the bare name of a function works |
| FreeBSD | `hotkeys` | **done** | implement `XGrabKey`/`XUngrabKey` and match `XKeyEvent` in the existing X event loop (`x11.rs:6061`) | measured on the box: `hotkey=the-hotkey-fired` |
| FreeBSD | (bug) `GetKeyState` | **done** | `key_is_down` falls back to `XQueryKeymap` when the watcher has no device | measured on the box: `keystate-ctrl=1` |
| FreeBSD | (bug) monitors | **done** | the monitors and the primary come from the RandR of the server, with the API of the version 1.4 when the library has not the one of the 1.5 | measured on the box: `monitors=1`, `monitor-1=0,0,1280,1024`, `primary=1` |
| FreeBSD | `memory` | **done** | the read goes through procfs and says why when the procfs is not mounted, and the write answers the contract of the trait when the bytes were not written | measured on the box: `numget-address=287454020`, `numget-after-put=1432778632`, and `numget-bad-address` answers "the memory at the address was not read". The procfs of the box is mounted now (`procfs /proc procfs rw 0 0` in `/etc/fstab`), and the requirement of a host is in [the audit](../freebsd-macos-audit.md#2.1) |
| Wayland | (bug) `pid = 0` | **done** | the pid is keyed on the toplevel of the compositor, out of the listing of the compositor (`hyprctl`/`swaymsg`), matched by the application and the title | the matching is unit-tested |
| Wayland | `windows_read` | **done** (the cell is 🟢) | the listing carries the pid; it carries no exe and no text, and the notes of the capability say so | the protocol gives no pid (`wayland/linux.rs:610-712`) |
| Wayland | `windows_foreign` | **done** (the cell is 🟢) | the compositor that publishes no protocol for the window of another program answers the reason instead of the change, and the notes of the capability say so | `desktop.rs:4657-4728` |
| Wayland | (bug) `set_window_region` own Gui | **done** | the shape of the window of the script refused with the reason -- the helper draws the frame and has no shape of its own -- instead of storing a shape that nobody would draw | the field `gui_region` is gone; the field was only written |
| macOS | `process memory` | **done** | `mach_vm_read_overwrite`/`mach_vm_write` on `mach_task_self()`; the memory of another process needs `task_for_pid` (root or the debugger entitlement), and the notes of the capability say so | `macos/ffi.rs`; the two darwin targets are clippy-clean |
| macOS | `windows_foreign` | **done** | `AXUIElementSetAttributeValue` (`AXPosition`, `AXSize`, `AXTitle`) and `AXUIElementPerformAction` (`AXRaise`, the close and the zoom button); the always on top, the alpha and the shape refuse, and the notes say why | `macos/accessibility.rs`; type-checked for the two darwin targets, **not run** |
| macOS | `windows_read` | **done** | the pid comes from the listing of CoreGraphics, `window_exists` from the same listing, and the text and the controls from the children of the Accessibility | the class and the numbering of the controls are unit-tested; **not run** |
| macOS | `dialogs` | **done** | the save picker through `osascript` `choose file name` with the path in POSIX, and the `MsgBox` through the helper of the window (an `NSAlert`), with the icon of the script | the shape of the script is unit-tested; **not run**. The folder save/name picker works through `choose file name`. The button that makes a new folder is a button of the chooser of the system, and it is answered. The filter of the files and the place that the pickers start in are carried. The `NSAlert` carries the icon of the script and the custom/option icons (`16`/`32`/`48`/`64`) |
| macOS | `hotkeys` | **done** | hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, BackSpace undo, Unicode layouts), keyboard-hook keybindings (`*`, `~`, `$`, `Up`, `a & b`, `<^`/`>^`), and live `InputHook` (`MacInputHook`, `VisibleText`/`VisibleNonText`/`KeyOpt("S")` suppression) via CoreGraphics `CGEventTap` (`CGEventKeyboardGetUnicodeString`), with synthetic `CGEventPost` tagging so `Send` never re-triggers hotstrings; Carbon `RegisterEventHotKey` handles standard key chords | `macos/hotkeys.rs` (`macos::hotkeys::tests` 6/6 passing on all hosts); live Mac Accessibility run pending a macOS host |
| macOS | `object model` | **done** | a `MacObject` in the `ComThing` list that renders the AppleScript the way `com_member` renders `busctl` | the shape of the script is unit-tested; **not run**. `ComObjQuery` gives the sub-target of an object and `ComObjConnect` connects a handler, so the cell is 🟢 Full |
| macOS | `messaging` | **done** | the queue of the window of the script and the broadcast queue carry the events, and the Win32 messages are translated (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SYSCOMMAND`, `WM_CHAR` via Accessibility & `CGEventPostToPid`) | `crates/ahk-box/src/macos/tools.rs`; the cell is 🟢 Full |
| macOS | `gui` / `windows_own` | **done** | a helper of PyObjC that speaks the **same JSON-lines protocol** as the GTK helper, shipped in the release archive | `helper/ahk-gui-mac.py`; the syntax is checked and the shape of every answer was read against the runtime; **not run**. The helper carries all 64 ops with 0 refused, including the tables, the trees, the bar of the menu of the window, the tooltip, the second value and the caret of an edit; `scripts/check-the-helpers.py` confirms it, and the cells are 🟢 Full |

Defects found on the way, to fix with the roadmap (not capability gaps):

- `screen_size` on macOS answered **pixels**, not points, so a Retina Mac
  disagreed with the monitor geometry (`desktop.rs:712-760` vs
  `macos/screen.rs:215`). **Done**: the size of the screen of a Mac comes
  from CoreGraphics, the same place as the monitors, so the two agree.
- `carries_the_gui()` answered `true` on macOS because
  `box_tools_are_near()` was a stub that returned `Ok(())`
  (`desktop.rs:2361-2364`, `7824-7826`). **Done**: the check asks for the
  program that draws the windows of the script, and it names the places
  where it looked when it is not there.
- `window_capabilities()` on the Lab claimed `exe`, `state`, `always_on_top`,
  `activate`, `close`, `minimize`, `maximize` (`desktop.rs:2367-2376`), which
  do not all hold on macOS. **Done**: the list of a Mac is the one of the
  Accessibility -- `WindowList`, `WindowActivate`, `WindowMinimize` and
  `WindowClose`.

---

## 6. The Rust work

The section was deferred, and it is a checklist now: every item is done,
and the number of each one is the number that was measured, not the one
that was written before the work.

### 6.1 The seam — `WindowsRead` + `WindowsChange` — done

- [x] `crates/ahk/src/desktop/mod.rs`: the `Windows` trait is **193 methods**
  (the plan said 180; the trait grew). It is split into `WindowsRead`
  (**87 queries**) and `WindowsChange` (**106 writes** — the 7 dual
  getter/setters, `v1_gui_value`, `v1_gui_flag`, `v1_gui_title`,
  `gui_second_value`, `gui_value`, `gui_flag` and `gui_title`, go to the
  change, because writing is what they do when they are given the value).
  `window_capabilities()` goes to the reading.
- [x] `pub trait Windows: WindowsRead + WindowsChange {}` is an **empty
  marker**, so `Desktop` and the public name survive. **No blanket impl** —
  the 47 explicit impls stay, and they are the ones that carry the methods.
- [x] 47 impl sites: 3 backends (Lab `desktop.rs`, X11 `x11.rs`, Windows
  `windows/desktop.rs`, which aliases the trait), 17 non-empty fakes and
  the empty markers. Each one is now three: the marker, the reading and
  the change.
- [x] No generic `T: Windows` bound and no `dyn Windows` exists, so the
  call sites do not change: a generic caller finds the method through the
  bound, and a caller of a concrete type imports the trait of the method.
  The call that names the trait (`Windows::windows(self)`) names the trait
  of the method after the split.
- [x] A throwaway brace-aware codemod did the move, and `cargo check` pointed
  at every missed site (E0407/E0277).
- [x] `scripts/dump-desktop-gaps.py` still prints `the sum of the gaps: 0`
  for each backend, and it enumerates the two new traits: 87 methods of the
  reading and 106 of the change.

**Acceptance:** `cargo clippy --workspace --all-targets -- -D warnings` green;
`cargo test --workspace` green apart from the race of §6.4; the gap script
reenumerates the two new traits.

### 6.2 `WinGetCapability` — done

- [x] Every backend returns the canonical 8 names
  (`AlwaysOnTopGet`, `AlwaysOnTopSet`, `WindowEnabledGet`, `ControlEnabledGet`,
  `WindowList`, `WindowActivate`, `WindowMinimize`, `WindowClose`), each the
  subset it really carries; X11 gets its own list instead of the Lab's.
- [x] A unit test per backend asserts `window_capabilities() ⊆ THE_WINDOW_CAPABILITIES`
  (this is the test that would have caught today's bug).
- [x] A runner test in `crates/ahk-cli/tests/runner.rs` (ks dialect) asserts
  `WindowList` and `AlwaysOnTopGet` are `1` on Windows.
- [x] Documented the 8 names in `docs/dialects/ahk-ks-dialect.md`. The ks surface TSV is left
  alone (adding the row moves the counts — separate change).

### 6.3 The three fixable v2 setters — done

`crates/ahk/src/builtins.rs`: branch with `the_script_owns_the_window`, else
resolve with the existing `the_target_of_a_window` (`:18365`) and call the
foreign method.

| Handler | Line | Foreign call |
|---|---|---|
| `win_set_title` | 17456 | `set_window_title(&window, …)` |
| `win_move` | 18798 | `move_window(&window, …)`, keeping the omitted-parameter logic |
| `win_activate` | 17595 | `activate_window(&window)` |

`WinMinimize`/`WinMaximize`/`WinRestore`, `WinShow`/`WinHide`, `ControlMove`
and `StatusBarGetText` have no foreign trait method and stay own-window-only;
their doc comments must say so. On Wayland the foreign path then answers the
compositor's reason instead of "Target window not found.".

**Acceptance:** runner tests for the own-window paths; a manual probe on
Windows (Notepad → `WinSetTitle` → close) for the foreign path.

### 6.4 The race of the mode of the titles — done

The suite is green in parallel. The defect was not the mode alone: the
state of the settings lives in a static (`crates/ahk/src/settings.rs`),
the runtime wrote the defaults of its dialect when it was made, and the
cases of the tree run scripts in threads. A case that set the mode of the
matching of the titles and another case that made a runtime changed the
mode of the first, and the case that asked the mode of the titles saw the
mode of the other one.

The fix keeps the design of the tree and makes the tree keep it: **the
tree runs one script at a time**, and the turn of that one is in the
library and not in the tests.

- `settings::the_turn_of_the_script()` is the turn of the scripts of a
  process. It is a `Mutex` where the crate has the standard library, and
  a spin where it has not.
- `Runtime::run` and `Runtime::run_the_function` take the turn, and they
  write the defaults of the dialect of the run **inside** it. The defaults
  are not written when the runtime is made any more: a runtime that is
  made and never run changes nothing.
- the cases of the crate that read the settings without running a script
  take the same turn, so a case and a script that run at the same time
  wait for each other.

**Measured.** Before the fix (on the tree before the seam of §6.1, commit
`8f9958c3`): the cases of `crates/ahk/tests/language.rs` failed five
times of six runs. After the fix: none of eight runs, the cases of
`crates/ahk/tests/builtins.rs` none of six runs, and the whole suite of
the workspace none of three runs. The suite is slower -- the scripts of
a binary run one at a time -- and it is green.

---

## 7. Documentation corrections -- done

- [x] `crates/ahk/reference/ahk_platforms.py` -- the facts behind the grid repeat
  four stale claims: FreeBSD keyboard/pointer `Unsupported` (they are XTEST),
  FreeBSD GUI `Unsupported` ("no GTK helper"; `gui.rs` has no `cfg` gate and
  needs only `python3` + PyGObject), `DllCall` "refuses on macOS/FreeBSD"
  (macOS works), and FreeBSD hotkeys "no `/dev/input`" (the reason string is
  "this is not Linux", and there is no `XGrabKey`).
- [x] `docs/platforms.md`: the FreeBSD section says the keyboard, the pointer and
  the hotkeys refuse "because there is no `/dev/uinput`". That is true of the
  **lab box**; FreeBSD runs the **X11 backend**, whose keyboard is XTEST
  (`crates/ahk-box/src/x11.rs:1852`) and whose hotkeys still fall back to the
  Linux watcher. Correct the sentence and point at the grid. The page also
  cites `lib.rs:56` for the X11 gate; the gate is `lib.rs:80`.
- [x] `docs/design/desktop-backend.md`: "the fifteen capability traits" becomes sixteen
  after the seam, and its "platforms, side by side" table has a stale Windows
  column; reconcile with `platforms.md`. **Done**: the count is seventeen (the
  seam made one trait two), and the table carries the three rows of the windows
  and the cells of the FreeBSD and of the Mac.
- [x] `docs/README.md`: the capability page description ("twenty-one capabilities")
  follows the final count; the plan itself becomes `compatibility.md` when it is
  executed, and the deferred section becomes its checklist. **Done**: the count
  is twenty-three, and section 6 is the checklist.
- [x] The pages that name a Mac and said that it refuses: the reference of
  `DllCall` in the thirteen languages (the native call of a Mac works), the
  `desktop-backend.md` (the GUI, the object model and the memory of a Mac are
  carried), the `pending.md` (the row of the Mac), the `ahk-ks-dialect.md` (the
  list of the capabilities is per desktop, and the Mac carries the activate, the
  minimize and the close), and the two pages of the `DllCall` of a Mac (the
  analysis and the plan are done, and the files say so).

## 8. What landed

The whole of it, in this order, on `master`:

1. §4 and §3 — the facts and the three rows.
2. §5 — the roadmap: the macOS half first (the native-call work of
   [`dllcall-macos-implementation-prompt.md`](../internal/dllcall-macos-implementation-prompt.md)),
   the FreeBSD half after it.
3. §7 — the doc fixes, and the regeneration of `docs/capabilities*.md`.
4. §6 — the Rust work, last, because it is the widest.

Every row of the roadmap is done, and the state of each one is in
[pending.md](../pending.md) — the map of what is open and what is closed.

## 9. Verification of the executed plan

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --target i686-pc-windows-msvc
cargo clippy --workspace --all-targets --target i686-pc-windows-msvc -- -D warnings
cargo build -p ahk --no-default-features --target x86_64-unknown-none
python scripts/dump-desktop-gaps.py          # expect 0 gaps per backend
python scripts/gen-capability-matrix.py      # write the pages
python scripts/gen-capability-matrix.py --check
```

Plus the runner probes: `WinGetCapability` in the ks dialect, and
`WinGetTitle`/`WinSetTitle` on the script's own window and on a foreign one.
