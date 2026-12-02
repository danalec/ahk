# The `ks`: the extensions of KeySharp

The `ks` is not a dialect of its own: it is the **v2** with two things
beside it -- the mechanisms of the [v2.1](ahk-v2.1-dialect.md), and the
extensions of [KeySharp](https://github.com/Firoc/KeySharp).

```sh
echo 'Msg "hello from ks"' | ahk --dialect=ks
```

| Flag | What it carries |
|---|---|
| `--dialect=v2` | the v2 -- the default |
| `--dialect=v1` | the v1 |
| `--dialect=v2.1` | the v2 with the mechanisms of the v2.1 |
| `--dialect=ks` | the v2 with the mechanisms of the v2.1 **and** the extensions of KeySharp |
| `--dialect=ks20` | the extensions of KeySharp without the mechanisms of the v2.1 |

The two switches are apart from each other: `ks20` is the KeySharp on
the v2 as it is, and `ks` is the KeySharp on the v2.1.

## The surface

The surface of the `ks` is the surface of the v2 (843 names) with **130
more**:

| | names |
|---|---|
| classes | 16 |
| functions | 30 |
| methods | 43 |
| variables | 41 |

```sh
ahk --surface --dialect=ks
ahk --surface --dialect=ks --json
```

The whole surface of the `ks` is 979 entries. On the Windows host every
one answers with a value; on a box without the primitive the
Windows-shaped names refuse with the reason the machine cannot give one,
and none is pending.

## The table of the surface

`crates/ahk/reference/ahk-ks.surface.tsv` is the contract of the
extensions, the way the table of the v2 is the contract of the v2. It
carries the **138 names of KeySharp that need neither Windows, nor .NET,
nor a GUI** -- the denominator of the audit -- with the kind of each one
and the class a member belongs to.

The names are written by the logic of the audit itself, out of the frozen
files of `egm-review/keysharp-audit/surface/`, minus the ones that need
Windows, or .NET, or a GUI, and minus the ones that are names of the v2
(those are parity, and the table of the v2 has them).

The table is read when the tests are compiled, and the parity test asks
the tree about every name of it: a name the tree stops carrying fails
the build of a test and not a run of a script. The question is asked of
the tree and not of one dialect -- three of the names (`A_Args`,
`EnvUpdate` and `IsSet`) are names of the v1, and the tree carries them
in the v1, which is the dialect that has them.

## What the extensions are, by family

- **The process of a script.** `RunScript` starts a script and answers a
  `ScriptProcess`: `HasExited`, `ExitCode`, `ExitTime`, `Kill`, `StdOut`,
  `StdErr`, `StdIn`. The state of a process is the machine's: `/proc` on
  Linux, `OpenProcess` on Windows. The moment of the exit is the moment
  of the wait, written the way KeySharp writes a moment.
- **The pointers.** `ObjCreateWithDataPtr`, `ObjGetDataPtr`,
  `ObjGetDataSize`, `ObjSetDataPtr`, and the `Struct` class with its
  `At` -- a view of the memory of the machine at a place, of a type that
  is asked for.
- **The typed numbers.** `Int8`, `UInt8`, `Int16`, `UInt16`, `Int32`,
  `UInt32`, `Int64`, `IntPtr`, `Float32`, `Float64`.
- **The machine.** `Mail` sends a message through an SMTP server;
  `GetKeyboardLayout` answers the keymap of the session; `GetKeyInfo`
  answers the state of a key; `ClipCursor` confines the pointer;
  `WinFromPoint` answers the window at a place; `ShowDebug` and
  `OutputDebugLine` write to the log of the machine.
- **The arrays and the maps.** `Join`, `IndexOf`, `FindIndex`, `Filter`,
  `Contains`, `Remove`, `StartsWith`, `EndsWith`, `ToString` -- the
  methods that take a collection and answer another one.
- **The threads and the hotkeys.** `A_RealThread` and the `Thread` class
  (`Id`, `IsActive`, `Kind`, `Priority`, `AllowTimers`, `Paused`), the
  `Hotkey` class with its `BeforeHotkeys` and `Enabled`, and the
  settings of the hotstrings (`A_DefaultHotstringEndChars` and the
  rest).
- **The errors of the mode.** `ArgumentError` and `UnsupportedError`,
  beside the tree of the errors of the v2.

## The machine behind them

A name of the `ks` is carried when the tree answers it, and the answer
comes from the machine:

| Name | What answers it |
|---|---|
| `Mail` | the SMTP server, through `curl` |
| `GetKeyboardLayout` | the keymap of the X server, read with `setxkbmap` |
| `ClipCursor` | X11: a grab of the pointer confined to an InputOnly window of the rect (`XGrabPointer`); elsewhere the clamp of the coordinates the pointer sends |
| `WinFromPoint` | the X server, with `XTranslateCoordinates` |
| `ScriptProcess.HasExited` | `/proc/<pid>/stat`, or `OpenProcess` on Windows |
| `ScriptProcess.ExitTime` | the moment of the wait, in the local time |

On X11 the confinement of the pointer is a real grab: `XGrabPointer`
confines it to an InputOnly window of the rect, and no rect lets it go
(`XUngrabPointer`). On the uinput pointer of the Wayland box there is no
grab to take, so the confinement is the clamp of the coordinates the
tree's pointer sends -- the way KeySharp clamps the events of the mouse
in its hook.

## The capabilities of the windows

`WinGetCapability` asks the desktop what it can do with the windows of the
session, and the names are eight:

| The name | What it asks |
|---|---|
| `AlwaysOnTopGet` | the state of a window above the others |
| `AlwaysOnTopSet` | the change of that state |
| `WindowEnabledGet` | the state of a window that is enabled |
| `ControlEnabledGet` | the state of a control that is enabled |
| `WindowList` | the list of the windows of the session |
| `WindowActivate` | the bring of a window to the front |
| `WindowMinimize` | the minimize of a window |
| `WindowClose` | the close of a window |

The answer is `1` for the names the desktop of the machine carries and `0`
for the others. A name that is not one of the eight is refused with
"WinGetCapability: <name> is not one of the capabilities of the tree.".

The list is per desktop and not per machine: the desktop of a session of
windows carries more of the names than the lab box does, because the
Accessibility of the session is the way a Linux reads the state of a
control and brings a window to the front, and a Mac has no bus of that
kind in this tree. The Windows desktop carries all of them, and the close
of a window of another program is the `WM_CLOSE` of `user32`: the program
that owns the window is the one that closes it.

## The audit

The audit of the KeySharp surface is under `egm-review/keysharp-audit/`
-- the plan, the scorecard and the frozen files of the surface of
KeySharp. The scorecard answers one question:

```
python egm-review/keysharp-audit/score.py
```

```
The carried: 138 of 138 = 100.0 % of the platform-neutral Keysharp surface surpassed.
```

The denominator is the 138 names of the table of this tree; the count is
what the tree answers with a value, in either dialect. A name the tree
carries only as a refusal is not carried: it is a name the tree knows
and does not do.

## What is not carried

The names that need a platform answer on the platform that has it and
refuse with the reason elsewhere. On the Windows host the whole surface
answers. On the Linux box the GUI and the menus are carried through the
GTK helper, and the object model of the session is D-Bus (`DBusObject`),
so the window-shaped names are no longer a blanket refusal; what still
refuses is the part with no equivalent on the box (the COM dispatch by
index, the event sink, and the primitives the compositor does not
publish).

The gaps that are left are the ones of the machine: the state of a
process that is not ours is known but its exit code is not, the moment
of the exit of a process that is not ours is not kept by the kernel, and
the mail needs a server that answers.
