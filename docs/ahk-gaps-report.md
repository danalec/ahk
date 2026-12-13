# What is missing in the v1 and in the v2

> **Measured.** The state of the tree is the one, on top of
> the head of the branch `master`, with the runner built by
> `cargo build --release -p ahk-cli` (`target/release/ahk.exe`). The numbers
> come from the tree itself: `ahk --surface --dialect=v1` and
> `ahk --surface --dialect=v2`, and the comparisons are
> `egm-review/run_all_comparisons.py`, which runs the script in the binary of
> the dialect and in the tree, and puts the two answers side by side. The
> loads of the v1 are measured by `scripts/sweep-v1-loads.py`.

> **Current state.** The reference binary is **v2.0.33** (the version
> the v2 dialect targets). The committed differential harness
> (`scripts/differential.py`, default `--engines real,rust`) measures
> **119/119 MATCH, 0 gaps, 0 errors** against real v2.0.33; Keysharp is an
> optional third opinion, not the default. The **Windows backend** carries
> every one of the 349 methods of the desktop whose body in the trait
> refuses: the shortcut and the trash are behind the macro of the files, and
> the state of a joystick and the flag of the timers are carried now. The
> hook of the input is carried too: the low-level hook of the machine
> (`SetWindowsHookExW` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL`).
> The **Linux backend**
> gained its own equivalents where Windows has none: the object model of the
> session is **D-Bus** (`DBusObject`, not COM), messaging/events are X11
> client-messages and the event queue, `read_memory` is `/proc/self/mem`, and
> the GUI/menus, lock lights, cursor, work area and wheel are carried. See
> [the desktop backend](design/desktop-backend.md) and the v2 quirks the tree does not
> reproduce in `egm-review/reports/v2-quirks.md`.

This report has two parts: the **names** (what the surface of each dialect
carries) and the **behaviour** (what the tree does with the scripts that the
binary accepts). The names are counted by the tree; the behaviour is measured
against the binaries — the v1.1.37.02 and the v2.0.33.

## The summary

| | The v2 | The v1 |
|---|---|---|
| The names of the surface | 843 | 474 |
| Answer with a value | 843 | 474 |
| Refused with a reason | 0 | 0 |
| Pending (not carried yet) | 0 | 0 |
| The refusals that are not the machine's | 0 | 0 |
| The behaviour that differs from the binary | 0 measured | 0 measured |

The two dialects are close to done. What is left is small and is written
down here with the evidence that says it is missing.

## 1. The names

### 1.1 No name of the surface is refused for lack of implementation

The `ObjBindMethod` was the last name of the surface of either dialect whose
refusal was not the machine's, and it is carried now: the tree binds the
method of an object, and the value of it is of the class `BoundFunc`. The
name of the method is not checked when the binding is made -- the
`ObjBindMethod(t, "Nope")` is made, and the call of it fails -- and the call
of the value calls the method with the object as its `this`.

No name of either surface refuses with *"this runtime does not carry that
name yet."* any more, and the pending table of the two dialects holds the
header that explains them and no name.
### 1.2 The refusals that are the right answer

Every refusal of the tree is the machine's, not the tree's. The table below is
measured on the tree itself: the state of every name of the
two surfaces, with the reason that the state carries.

| The reason | The v2 | The v1 |
|---|---|---|
| *this is a name of Windows, and this desktop is not Windows.* | 0 | 0 |
| *this desktop does not know the address of the network of the machine.* (`A_IPAddress1`) | 0 | 0 |
| *this name is about Windows, and this machine is not.* (`A_OSType`) | 0 | 0 |
| *this runtime runs one script in one thread, and it cannot start another.* (`Thread`) | 0 | 0 |
| **the total of the refusals of the surface** | **0** | **0** |

The ninety-seven refusals that the v1 carried are gone. They were the
ninety-four names of Windows -- the COM (`ComObjCreate`, `ComObjGet` and the
rest of them), the windows of Win32 and their controls (`WinGet`,
`ControlGetText`, `Menu`), the registry (`RegRead`), the drives (`Drive`),
the sound of Windows (`SoundGet`), the tray (`TrayTip`), the shortcut and
the recycle bin of Windows (`FileCreateShortcut`, `FileRecycle`), the process
of Windows (`Process`), the message loop (`OnMessage`, `PostMessage`) and
the GUI of Win32 (`Gui`, `Progress`, `StatusBarGetText`) -- and the three
that are about the machine (`A_IPAddress1`, `A_OSType` and `Thread`).

The reason they are gone is that the machine of the measurement is Windows:
the host is `MINGW64_NT-10.0-26300`, the CLI picks the `WindowsDesktop`, and
the tree talks to the real APIs. The names of Windows are carried as
adapters of the v2 runtime and of the desktop of the box, with the shape of
the v1: the `Output` parameter of the v1 becomes a reference, the answer of
the v2 is written into it, and the failure of the v1 is a note and not a
stop of the script.

Two of them are still refused at the run, and the refusal says why:

- the `RegisterCallback` is carried at the load and refuses at the run: the
  tree does not manufacture machine code, and a callback of the machine
  needs a callable address;
- the `Thread, Interrupt` wants a second thread, and this runtime runs one
  script in one thread.

The rule of the plan is the one of `docs/dialects/ahk-v1-dialect.md` §7: *no name that
the dialect does and that the box can do should be in the refusal for lack of
implementation*. The table above is that rule checked: no refusal is for lack
of implementation. The names that the box *can* do -- the windows of X11, the
sound of PulseAudio, the processes of the box, the folders of the box -- are
the ones of the v2 that the tree already carries, and the v1 names of the
same families are carried the same way. That is a work of features and
not a work of defects: no script of the v1 is refused for a reason that the
tree could answer.

The two dialects have no pending name: the tables
(`crates/ahk/reference/ahk-v2.0.33.pending.tsv` and
`ahk-v1.1.37.02.pending.tsv`) hold the header that explains them and no name.

### 1.3 What the numbers of the surface do not say

The surface counts the *names*. Some of the names answer and their call does
not — this is written out in `docs/v2-capability-report.md`:

- The classes of the windows (`Gui`, `Gui.Control`, `Gui.ListView`,
  `Gui.StatusBar`, `Menu`) answer on Windows; on the Linux box they are
  carried through the GTK helper of the window, so the call is made and
  drawn there too (see `docs/design/desktop-backend.md`).
- The `ComObject` and the `ComValue` are the COM of Windows; on the Linux
  box the object model of the session is D-Bus (`DBusObject`), and the
  parts with no D-Bus equivalent refuse with the reason.
- The `BoundFunc`, the `Closure` and the `RegExMatchInfo` are classes that the
  runtime makes and a script may not make: the call answers *"Invalid base."*.

## 2. The behaviour

Detailed behavioural differences measured against the official v2 and v1 binaries live in [reports/gaps-behaviour.md](reports/gaps-behaviour.md).

## 3. The order of the work

The historical closing log and ordered work breakdown live in [reports/gaps-work-order.md](reports/gaps-work-order.md).
