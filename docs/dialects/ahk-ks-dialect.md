# The `ks`: the extensions of KeySharp

The `ks` is not a dialect of its own: it is the **v2** with two things
beside it -- the mechanisms of the [v2.1](ahk-v2.1-dialect.md), and the
extensions of [KeySharp](https://github.com/Firoc/KeySharp).

```sh
echo 'FileAppend "hello from ks", "*"' | ahk --dialect=ks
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

The surface of the `ks` is the surface of the v2 (843 names) with **170
more**:

| | names |
|---|---|
| classes | 19 |
| functions | 32 |
| methods | 75 |
| variables | 44 |

```sh
ahk --surface --dialect=ks
ahk --surface --dialect=ks --json
```

The whole surface of the `ks` is 1019 entries. On the Windows host every
one answers with a value; on a box without the primitive the
Windows-shaped names refuse with the reason the machine cannot give one,
and none is pending.

## The table of the surface

`crates/ahk/reference/ahk-ks.surface.tsv` is the contract of the
extensions, the way the table of the v2 is the contract of the v2. It
carries the **178 names of KeySharp that need neither Windows, nor .NET,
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

## The ones of KeySharp v0.0.0.19

The release v0.0.0.19 of KeySharp added the names this section carries,
measured on its source and on the rows its `docs/capabilities.json`
added:

- **The `Timer` of the timers.** `A_Timers` answers the objects of the
  class `Timer` in the shape of the release: `Callback` (the callable
  passed to `SetTimer`), `Period` (the configured milliseconds, negative
  when it runs once), `Priority`, `RealThread`, `Elapsed` (milliseconds
  since the callback last started, unset before the first execution),
  `InProgress` and `EndReason` (empty while enabled, `Stopped` when the
  timer is taken away, `Completed` when a timer of one run ran). The same
  timer answers the same object, and a timer that is over keeps its
  object with the reason of its end. The old `Function` and `Last` are
  gone, the way the release replaced them.
- **The `IsExited` of the process.** `ScriptProcess.IsExited` answers the
  same fact as `HasExited`: the release makes `ScriptProcess` inherit it
  from the `Script` class.
- **The `ClearDebug` of the debug tab.** It empties the debug tab of the
  main window; this runner has none, the way a headless run of KeySharp
  has none, and the call answers the empty text.
- **The `A_DebuggerName` of the debugger.** The name the attached DBGp
  debugger gave itself; this runtime carries no DBGp session, so the
  answer is the empty text, the one KeySharp answers when none is
  attached.
- **The module context.** `A_ThisModule` answers the canonical module
  object of the active execution context -- the module whose body or
  function runs, and `__Main` when none does. `A_Modules` answers the map
  of every module object to its qualified name, the module objects being
  the keys. A module object enumerates the names it declares, in name
  order, without what it imports (`for Name [, Value] in ModuleObject`),
  and `Module.Import(ModuleName)` loads a module while the script runs
  and answers its shared object: the runner resolves the name the way the
  `#Import` of the load does, a module already loaded is not read twice,
  and a name no file answers is refused with "Module not found".
- **The messaging of the scripts.** The `Script` class is a running
  script bound to its original process -- never a later process that
  reuses its PID. The objects come from `Script.Running` (the snapshot of
  the running scripts, oldest first, including this one) and from
  `RunScript`, whose `ScriptProcess` is one too. `Script.OnMessage(
  Callback [, AddRemove])` registers the callback that answers a message
  (`1` appends, `-1` prepends, `0` removes); the callbacks run in their
  order and the first nonempty reply answers, the empty text passing the
  message to the next. `Script.Callbacks` is the snapshot of the active
  registrations. `s.Send(Data [, Timeout := 5000])` sends text or the bytes
  of a `Buffer` and waits for the reply, serving the events of the script
  meanwhile; it raises `TimeoutError` when the timeout runs out and
  `TargetError` when the original process ended. `s.Post(Data)` sends
  without waiting and answers a `Task` carrying the reply; `s.Exit()` asks
  the original process to exit with the reason `Close` (which its `OnExit`
  callbacks can refuse) and answers a `Task` that settles when that
  process ends. `Await(Task)` waits and answers the result, or throws the
  failure as a catchable `Error`; the `Task` reads `Status`, `IsPending`,
  `IsSucceeded`, `IsFailed`, `Result`, `Error` and `Wait`. `s.PID`,
  `s.Name`, `s.FullPath` and `s.IsExited` read the identity of the original
  process. Each script listens on a local socket named by its PID in a
  per-user folder as its auto-execute section starts; a request carries
  the start ticks of the process it means, so a reused PID is never the
  target.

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
| `ScriptProcess.ExitCode` | the handle of the process: `GetExitCodeProcess` on Windows, the field 52 of the zombie `/proc/<pid>/stat` on Unix |
| `ScriptProcess.ExitTime` | the handle of the process: `GetProcessTimes` on Windows, and the moment the tree saw the exit on Unix, in the local time |
| `Script.Running` / `Script.Send` | the local socket of each script: a Unix-domain socket on Linux, a named pipe whose DACL grants the current user alone on Windows (`crates/ahk-box/src/script_endpoint.rs`) |
| `Script.IsExited` / the start ticks | `/proc/<pid>/stat` (the raw start time of the kernel) on Linux, `GetProcessTimes` on Windows |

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
control and brings a window to the front. A Mac has the Accessibility of
ApplicationServices, and it carries the activate, the minimize and the
close of a window of another program; the always on top of a window is
not carried by any host of the tree, and the answer says so. The Windows
desktop carries all of them, and the close
of a window of another program is the `WM_CLOSE` of `user32`: the program
that owns the window is the one that closes it.

## The audit

The audit of the KeySharp surface was written under
`egm-review/keysharp-audit/` -- the plan, the scorecard and the frozen
files of the surface of KeySharp. The question of the scorecard is the
one the parity test of this tree asks
(`crates/ahk/tests/surface.rs`,
`every_name_of_the_surface_of_the_ks_is_carried`): every name of the
table is carried with a value, in the `ks` or in the v1, and the answer
of the round of v0.0.0.19 is:

```
The carried: 178 of 178 = 100.0 % of the platform-neutral Keysharp surface surpassed.
```

The denominator is the 178 rows of the table of this tree; the count is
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
process that is not ours is known, and the two facts of its exit -- the
code and the moment -- are kept by the machine for as long as an object
of the process exists.

**The code of the exit and the moment of it are carried.** The object of
a `ScriptProcess` keeps the handle of the process from the moment it is
constructed, and the machine answers the two facts through the handle
after the process has left. Measured on the Windows host and on the
CachyOS box, on the tree of this round, on a process of each that the
runner did **not** start (`cmd /c ping -n 3 127.0.0.1 >nul & exit 7`
started by the shell of the host, pid 63852; `sh -c 'sleep 0.8; exit 7'`
started by the shell of the box, pid 127992), each read twice from the
object made while it ran: `ExitCode` = 7 both times, and `ExitTime` =
`20261203202356` on the one and `20261203172417` on the other, the moment
of the machine on the Windows and the moment the tree saw the exit on the
box. The object keeps the answers and does not ask the machine again
(`WaitForSingleObject`, `GetExitCodeProcess` and `GetProcessTimes` on
Windows; the pid and `/proc` on the Unix). What an object made **after** the
process left answers depends on what the machine still keeps. Measured on
Windows, on the tree of this round: a `cmd /c exit 7` whose object of the
process is still alive answers `HasExited` = 1, `ExitCode` = 7 and the
moment of the read for `ExitTime`, because the machine answers the code
for as long as it has the object; a pid that the machine no longer knows
answers `HasExited` = 1, the code `unset` -- the value KeySharp reads for a
code the machine does not have, the empty text in a concatenation -- and
the moment of the read for `ExitTime`, because the machine kept no moment
of that exit. Measured on the box: a `sh -c 'sleep 0.8; exit 7'` that its
parent has not reaped answers `1|7|20261204145536` twice, the code of the
field 52 of its `stat` and the moment the tree saw the exit; a process the
parent reaped before the read answers the code `unset`, and the whole
concatenation is the empty text.

**The field 52 of `/proc/<pid>/stat` is the wait status, and not the
code.** The first run on the box answered **1792**, which is `7 << 8`: the
kernel writes the status of the wait there, and a normal exit is the code
in the high byte. The tree decodes it (`the_exit_code_of`,
`crates/ahk-box/src/desktop.rs`); a process that a signal killed answers
`128 + the signal`, which is what the shell of the box reports. The two
answers are therefore the machine's own on both hosts, and the residue
that is the kernel's and not the tree's is the process that the parent
reaps before anything of the tree looks at it.

**The mail is carried.** `Mail` sends the message through the transfer
agent of the box (`sendmail -t`) and through SMTP on Windows, and a server
that does not answer is the failure of the machine, not a name of the
dialect that the tree does not carry.

**The ones of v0.0.0.19 that are not carried yet.** The release added
subsystems this tree does not have, and the rule of the table keeps them
out until they answer:

- The `using` statement: it calls the `__Delete` of each listed object
  when the body is left; the parser of the tree does not read the word.
- `CoordWindow`: a pseudo-thread coordinate scope of the GUI; the GUI of
  the tree keeps no scope stack.
- The `/Debug` DBGp debugger and `--attach`: a debugger session of the
  runner, with breakpoints and stepping; `A_DebuggerName` answers the
  empty text of a run with none attached.
- `DotNet.Format`, `DotNet.RegExMatch`, `DotNet.RegExReplace` and the
  `Clr` family: they need the .NET runtime, and the tree has none -- the
  audit leaves them out of the platform-neutral denominator.
- `Clipboard.Callbacks`, `Input.Callbacks`, `Audio.Callbacks`,
  `Monitor.Callbacks`: snapshots of the device-change callback
  registries; the tree keeps no registry of the device callbacks.

`RegCreateKey` and `Object.Clone` of the release are already carried: the
first is a name of the v2 the tree answers, and the second is the `Clone`
of the `Object`, the `Array` and the `Map` of the v2.

**The messaging of the scripts is carried** on Windows and on Linux: the
`Script` class, the `Task` of the `Post` and the `Exit`, and `Await` (the
section above). What is left of it: the `Then`, `WhenAll`, `WhenAny` and
`Create` of the `Task` (the tree keeps no async runtime to chain
continuations on), and the endpoint on macOS and FreeBSD (the start ticks
of a process are not read there yet, so the names refuse with the reason).
The
`Script.IsExited` of a plain `Script` reads the start ticks of the PID, the
way KeySharp does: while a handle keeps the PID queryable the ticks do not
change, and the `Exit` task settles on the state of the process instead,
which says the exit even then.
