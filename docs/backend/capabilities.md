# Desktop backend: input, screen, windows, clipboard, sound, files, hotkeys and GUI

> ← [Desktop backend overview](../design/desktop-backend.md) | Next: [Native calls, COM/D-Bus & memory](native-and-ipc.md)

## The keyboard

Two things go through the keyboard of the box: the text a script types,
and the keys it presses. Both go through a uinput device the crate
creates itself.

### Why a device of our own

`ydotool` was the obvious tool and it is broken in ways that are worse
than "not implemented":

- `ydotool type` needs the `ydotoald` daemon. On the box that daemon is
  gone, and `ydotool type` without it writes into a socket nobody is
  listening on and reports nothing -- a silent failure.
- `ydotool key "Return"` is a **silent no-op** on ydotool 1.x, which
  takes numeric keycodes and reads a name as zero. The command exits 0 and
  the screen does not change.
- `ydotool key 28` presses the key but releases it late enough that the
  compositor's auto-repeat fires: one call for the letter `u` produced
  about a hundred and thirty `u`s and left the key held.
- `ydotool key 30:1` -- ctrl+a -- is not understood at all. The suffix is
  ignored and the bare key repeats.

So the crate makes its own device: one uinput node that reports key
events, with an explicit keydown and an explicit keyup a few milliseconds
apart. The compositor's auto-repeat only fires while a key is *held*, and
this device never holds one.

### What the device declares, and why it matters

An event travels: the kernel reads the device, libinput turns it into a
description for the compositor, and the compositor hands the key to the
client. A device declares what it can do, and libinput builds its keymap
from that declaration. A wrong declaration is accepted by the kernel and
stops at the compositor.

- **The device declares the same 112 key codes as the physical keyboard
  of the box** -- from `KEY_ESC` to `KEY_MENU`, read out of
  `/proc/bus/input/devices`. A device that declares codes a real keyboard
  does not have makes libinput build a keymap it cannot use: the key
  events arrive and are reported with the key code `-1`, which a client
  cannot use.
- **The scan codes ride with the key events.** The device emits
  `EV_MSC`/`MSC_SCAN` before each key event and declares the `MSC_SCAN`
  bit in its capabilities.
- **The device announces the relative axes and the timestamp of the
  device it replaces.** They are announced for the same reason: libinput
  builds the keymap of a device from what the device says it can do.

The device is named `ahk keyboard` and declares the ydotool vendor and
product so that libinput classifies it the way it classifies the device
that used to work.

### The text path

`Send` types one key at a time, in the US layout. A character the layout
does not have fails the statement with the message the code gives --
`the keyboard of this box has no key for <character>` -- rather than being
typed as something else. A capital is the key with shift held down
around it, and that is why capitals work.

A newline and a tab have a key of their own, and the text path takes them.

### The chord

A key with a modifier is sent the way a keyboard sends it: the modifier
goes down, the key goes down, the key comes up, the modifier comes up.

Measured on the box: `ctrl+a` selected the text of a GTK field and the
next key replaced it, and the same chord selected the text of a field of
a Steam store window and a backspace deleted it. Modifiers do reach the
client. The note that once said otherwise was measured with the `ydotool`
device, whose suffix is ignored -- it was a property of that tool and not
of the box.

### The timings

| Constant | Value | Why |
| --- | --- | --- |
| `KEY_HOLD` | 20 ms | Long enough for the compositor to see the press, short enough that the auto-repeat never starts. |
| `KEY_GAP` | 20 ms | Between the release and the next press. A client coalesces a burst; without the gap a burst of backspaces is counted as a handful. |
| `ENUMERATION_WAIT` | 4 s | How long the compositor needs to notice the device. A key pressed before that lands on nothing. |

The enumeration wait is the one that surprises: the first `Send` of a run
takes four seconds, because the device was just created.

### On a host that is not Linux

The keyboard is a Linux uinput device, and on a host without one every
key action answers:

```
the keyboard: the keyboard is a Linux uinput device; this is not Linux
```

```pwsh
'Send "abc"' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":"the keyboard: the keyboard is a Linux uinput device; this is not Linux","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

The `the keyboard: ` prefix is the wrapper of the desktop around the
error of the device, so the reason names which primitive refused.

## The pointer

The pointer is a *second* uinput device, and it is absolute: it reports a
position in screen pixels, not a movement. It has to be a device of its
own, because libinput picks one role per device and the role with the
richer key bitmap wins -- one node cannot be both the keyboard and the
pointer.

ydotool's device is a *relative* mouse with a full keyboard key bitmap,
so libinput classifies it as a keyboard: the relative axes are ignored
and a click arrives and moves nothing. The absolute pointer announces
`INPUT_PROP_DIRECT` and absolute axes over the size of the screen, which
is how the device Sunshine creates on that box announces itself.

### Two timings that are not "a click with a sleep in it"

- **`PRESS_SETTLE` is 200 ms**, between the motion and the press. The
  compositor coalesces events into frames, and a motion and a press in
  the same batch arrive together -- the press is then applied at the
  pointer's *previous* position. Measured on the box with a 20 ms gap,
  the click landed hundreds of pixels away from where it was aimed.
- **`PRESS_HOLD` is 40 ms**: long enough for the compositor to see the
  press, short enough that the auto-repeat never starts.

The device announces itself as a plain pointer and not as a tablet:
adding the tool bits makes libinput classify the node as a tablet, and a
tablet's tip press does not activate anything -- not the compositor's own
decorations, not a client.

### The operations

| Operation | What the box does |
| --- | --- |
| `Click(x, y, button, count)` | Moves, settles, presses and releases, `count` times with 60 ms between the clicks. |
| `MouseMove(x, y)` | Moves the pointer and nothing else. |
| `MouseClickDrag` | Put a button down at one place, move, let it up. |
| `MouseGetPos` | Reads the position of the pointer this runtime drives, out of the kernel. |
| `SetMouseDelay` | Keeps the delay between two movements. |

`MouseGetPos` is the one to be careful with. It reads the position of the
pointer *this runtime drives*, and that is the only pointer on the box
whose place can be read at all: the physical mouse is a relative device,
so its position is not something the kernel can answer. When the kernel
will not answer -- the event node had not been opened to the group yet --
the desktop answers the position the runtime last put the pointer at, and
says so in a note:

```
the kernel did not say where the pointer is (<reason>); this is the position the runtime put it at
```

### On a host that is not Linux

The pointer is not there, and the first thing every pointer action does
is ask the screen how big it is, because the absolute axes have to be
told the range they cover. On a host without `grim` that is where the
action stops:

```pwsh
'Click 100, 200' | target\debug\ahk.exe
```

```json
{"elapsed_ms":64,"error":"grim failed: sh: line 0: grim: not found\n","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

The reason names the screen and not the pointer. That is the order of the
chain -- the pointer cannot exist without the size of the screen -- and it
is worth knowing that the failure of a click on such a host is reported
as a failure of `grim`.

## The screen

Everything the screen capability does goes through `grim`, which writes a
PNG, and the `png` crate, which reads it.

| Name | What the box does |
| --- | --- |
| `PixelGetColor(x, y)` | Captures a 1x1 region and reads the one pixel: `#rrggbb`. |
| `PixelSearch(...)` | Captures the region once and walks it for the first pixel of the colour. |
| `ImageSearch(...)` | Captures the region once and looks for the picture in it, with the variation and the transparent colour. |
| `Screenshot` | Captures a region into a file. |
| `LoadPicture` | Reads the file with the `png` crate. |
| `A_ScreenWidth`, `A_ScreenHeight` | Captures the whole screen once and reads the size out of the PNG header. |
| `SysGet` | The size of the screen, or the reason. |

A colour is `#rrggbb`, `#rgb` or `rrggbb`. A colour written as a number --
`0xFF0000` or the decimal `16711680` -- is not one, and the statement fails
with:

```
"16711680" is not a colour: write it as #rrggbb
```

The size of the screen is measured once and kept for the run. The scratch
files of a capture live under `/tmp` and are removed after they are read.

The two readings that make up the *focus check* are `PixelGetColor` and
`PixelSearch`: they are read from the frame the compositor draws, so they
work whatever window is in front, Wayland or not. That is why a script
that wants to know whether the right window is up should read a pixel of
it and not ask `WinActive`.

### On a host that is not Linux

`grim` is not there, and every one of the names above fails with the same
reason:

```pwsh
'x := A_ScreenWidth' | target\debug\ahk.exe
```

```json
{"elapsed_ms":61,"error":"grim failed: sh: line 0: grim: not found\n","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

`LoadPicture` is the exception in one respect: it reads the file with the
`png` crate and never touches the screen, so a missing file is not a
failure. v2 answers zero for a picture that could not be loaded, and so
does the box:

```json
{"ok":true,"output":[],"steps":[{"detail":"r = 0","elapsed_ms":0,"line":1,"ok":true,"op":"Assign"}],...}
```

## The windows

The box is a Wayland session, and the compositor is the one that knows
the windows. On that session the questions are answered by the
compositor, through two protocols; on an X11 session they are answered by
Xlib and XTEST.

### The Wayland path

The client speaks two protocols, both vendored as XML in
`crates/ahk-box/protocols/` and bound at build time by `wayland-scanner`:

- `ext_foreign_toplevel_list_v1` -- the portable one. It lists the
  toplevels and says what each of them is: the title, the application id,
  and an identifier that is stable while the window lives. This is enough
  to answer whether a window exists.
- `zcosmic_toplevel_info_v1` -- the one of COSMIC, which *extends* the
  listing. It gives a handle of its own for a handle of the listing, and
  that one carries the state of the window -- and the state says whether
  the window has the focus. This is what answers which window is active.

The correlation between the two is by the handle, so it is exact and not a
guess by title. The state arrives a frame late: the client waits up to
250 ms, five milliseconds at a time, and a window whose state did not
arrive leaves the question about the focus open -- the answer is the
reason, not a wrong window.

The full guide, with the Rust that does it, is
[the Wayland toplevel enumeration](../wayland-toplevel-enumeration.md).

### The accessibility bus

The bus of the accessibility of the session (`AT-SPI`, over D-Bus) carries
the tree of the nodes of the accessibility, and the tree asks it for the
windows of the other programs and for the controls of them. Measured on the
box with a window of `zenity` (the title "the probe window"):

| The question | Before | After |
|---|---|---|
| the window at the point (100, 100) | "this desktop cannot say which window is at a point" | the identifier of the window (6) and the title "the probe window" |
| the handles of the controls of the window | "this desktop cannot list the controls of a window" | thirteen handles (4096 to 4108) |
| the class of a control | "this desktop cannot name a control by its handle" | "generic1", "Static1", "Button1" -- the role of the node is the class of Windows |
| the texts of the controls of a window | refused | "hello control" and "OK" -- the `WinGetText` of the window answers them |
| the action that brings a window to the front | refused | the `WinActivate` answers without an error |

The call of a method of the bus by its place in the table answers too: the
`ComCall(6, o, "Int")` of the v2 (the object is the `org.freedesktop.DBus`
of the session) answers "83983c839a842cd99ffe7a75bc2c968c", and it is the
same answer that the call by the name of the method gives (`o.GetId()`).

The bus carries the texts and a few states, and not the geometry: the
styles, the transparency and the placement of a window of another program
are the bits of a window of Windows, and the compositor of a Wayland session
does not publish them. The tree answers those with the reason of the
platform.

### The matching of a title

The mode of v2 is the default one, 2: the title of the window has to
*contain* the text that was asked for, and the case matters --
"the window titles and text are case-sensitive". `SetTitleMatchMode` is
not carried, so the mode 2 is the one that is used.

The other three modes are the ones the trait carries -- starts with,
exactly, and a regular expression -- and a pattern that the engine of the
tree does not carry is a failure with the reason of the engine.

### A window that is not there is not a failure

The desktop answers `Active`, `NotActive`, `Absent` or `Unknown`:

- `Absent` is an answer and not a failure. `WinExist` answers 0 and
  `WinActive` answers 0.
- `Unknown` carries the reason. It is what a question the desktop cannot
  answer looks like, and the statement fails with it.

An empty title is `Unknown` too: the runtime resolves the window that the
script found last before it asks the desktop, and an empty title means that
that window has no title.

### On a host that is not Linux

The Wayland path is Linux-only, and on a host without a Wayland session
the questions fall to the X11 path, which asks `xprop`:

```pwsh
'WinExist("Untitled")' | target\debug\ahk.exe
```

```json
{"elapsed_ms":58,"error":"WinExist cannot answer: the X server on this box reports an empty client list (it is the rootless Xwayland of gamescope), and the compositor exposes no window list to D-Bus: a native Wayland window cannot be found this way. Use PixelSearch to check what is on the screen.","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

`WinActive` and `WinGetTitle` stop one step earlier, because the X11 path
has no display to ask at all:

```json
{"elapsed_ms":0,"error":"there is no X server on this box to ask: the session is Wayland, and the compositor exposes no window list to D-Bus.","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

The reason is a Linux reason on a Windows host, because the X11 fallback
is the Linux one and it does not know that the host is Windows.
That is one of the places where the report is honest about the backend
and not about the host.

The one thing that does work on any host is `PixelSearch`, and the reason
above says so: it is the check that works whatever the desktop is.

## The clipboard

The clipboard is the session's, and the tool that reads it depends on the
session.

| Session | Read | Write |
| --- | --- | --- |
| Wayland | `wl-paste --no-newline --type text/plain` | `wl-copy --type text/plain` |
| X11 | `xclip -selection clipboard -out`, or `xsel --clipboard --output` | `xclip -selection clipboard`, or `xsel --clipboard --input` |

The session is Wayland when `WAYLAND_DISPLAY` is set. The type is given to
`wl-paste` because without it the tool waits for ever for a type to
arrive.

Two things the box says out loud:

- **An empty clipboard is a value and not a failure.** `wl-paste` answers
  `Nothing is copied`, and the desktop turns that into the empty text.
- **The tool serves the clipboard in the background**, so the write runs
  with its output detached; otherwise the caller waits for the end of a
  channel that the tool keeps open.

`A_Clipboard` and `ClipWait` are the two names. `ClipWait` waits by
asking, and the clock of the runtime measures the wait.

On an X11 session with neither `xclip` nor `xsel` -- and the box has
neither -- the answer is the reason and not an empty text:

```pwsh
'x := A_Clipboard' | target\debug\ahk.exe
```

```json
{"elapsed_ms":72,"error":"the clipboard of an X11 session cannot be read: neither xclip nor xsel is installed on this machine","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

That is what a Windows host gets: the session has no `WAYLAND_DISPLAY`, so
it is the X11 path, and the X11 path is a Linux path.

## The sound

The mixer of the session is PulseAudio on PipeWire, and `pactl` is the
source. Six names answer with a value: `SoundBeep`, `SoundPlay`,
`SoundGetVolume`, `SoundSetVolume`, `SoundGetMute` and `SoundSetMute`.
`SoundGetName` and `SoundGetInterface` are names of Windows (DirectSound)
and answer with the reason.

- **The device.** The empty name is the default sink of the session. A
  name is the sink of that name. `#1` is the first sink of the mixer, and
  `#N` is the Nth.
- **The volume is a percentage between 0 and 100**, the way v2 says it,
  and not a number between 0 and 1. The value is clamped to that range
  before it is set. A sign in front of the setting adjusts the volume
  instead of setting it.
- **The component of v2 is a part of a device** -- the master volume, the
  microphone -- and the box has one volume per device. A component that is
  not the master fails with the reason.
- **The tone is a file.** The box has no speaker of its own: `SoundBeep`
  writes a sine of 44.1 kHz mono with a fade at each end into a wave file
  under `/tmp`, plays it with `paplay`, and removes it. The script waits
  for the sound to finish, the way v2 waits.

On a host without the mixer the reason is the shell's:

```pwsh
'SoundSetVolume 50' | target\debug\ahk.exe
```

```json
{"elapsed_ms":59,"error":"the mixer refused: sh: line 0: pactl: not found","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

and `SoundBeep` fails at the player, after it has written its tone:

```
the mixer could not play "/tmp/ahk-tone-<millis>.wav": sh: line 0: paplay: not found
```

The name of the tone file carries the milliseconds since the epoch, so the
reason is different on every run. The file is removed even when the
player failed.

## The dialogs

The three dialogs of v2 are `InputBox`, `FileSelect` and `DirSelect`. The
box asks the user through `zenity`, which opens the dialog on the display
of the session.

The exit code of `zenity` says how the dialog ended, and the words are
the ones of v2:

| Exit code | `InputBox` `Result` |
| --- | --- |
| 0 | `OK` |
| 5 | `Timeout` |
| 1, or anything else in 0..=5 | `Cancel` |

An exit code outside 0..=5 is a failure of the dialog, and the reason is
what `zenity` wrote on its error output.

- **The options are read by the runtime** and not by the desktop: an
  option of an input box that v2 does not know is refused with
  `Invalid option.`, so the user is never shown a dialog that the runtime
  could not have understood. The ones that reach the desktop are the
  timeout, the password flag, and the position and size.
- **The filter of a file selection is translated.** v2 writes
  `Documents (*.txt; *.doc)`; zenity wants `Documents | *.txt *.doc`.
- **A file selection that may choose more than one file** is asked with
  `--multiple --separator=\n`, and the answer is an array of the paths.
- **A folder selection** is `--file-selection --directory`, with `--save`
  when the options ask for the new-folder button or the name field.

Measured on the box: zenity 4.2.2 answered the entry with the text of the
user, and it exited with 5 when the timeout of the options went by.

On a host without `zenity` the reason is its own, and it says what the
box would have needed:

```pwsh
'r := InputBox("Name?", "Title")' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":"zenity is not on this machine, and the box has no other dialog","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

## The files

The file capability is the one that works on every host, because it is
the filesystem and not the desktop. It is the only capability that a
script can rely on when it runs somewhere that is not the box.

| Group | Names |
| --- | --- |
| Reading and writing | `FileRead`, `FileAppend`, `FileOpen`, the `File` object, `FileDelete`, `FileCopy`, `FileMove` |
| Folders | `DirCreate`, `DirDelete`, `DirCopy`, `DirMove`, `Loop Files`, `Loop Read`, `Loop Parse` |
| Questions | `FileExist`, `DirExist`, `FileGetSize`, `FileGetAttrib`, `FileSetAttrib`, `FileGetTime`, `FileSetTime` |
| Ini files | `IniRead`, `IniWrite`, `IniDelete` |
| The working directory | `A_WorkingDir`, `A_InitialWorkingDir`, `SetWorkingDir` |
| The star | `FileAppend "text", "*"`, which writes to the report's `output` |

Three things are of the machine and not of the dialect:

- **An attribute the filesystem does not have is refused with the
  reason.** The read-only bit is the only one with a bit of its own on
  Linux; the others are the ordinary state of a file.
- **The times of a file are milliseconds since the Unix epoch**, so that
  the language can write them the way v2 does.
- **An ini is an ini of Windows**: `[section]`, `key=value`, and `;` for a
  comment. The files v2 writes are UTF-16 with a byte order mark and the
  ones this box writes are UTF-8; both are read.

`FileExist` answers with the attributes and not with a number -- `A` for a
file, `D` for a folder, the empty text when it is not there -- and it
works on any host:

```pwsh
'x := FileExist("C:\Windows\win.ini")' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":[],"steps":[{"detail":"x = A","elapsed_ms":0,"line":1,"ok":true,"op":"Assign"}],"variables":{"a_linenumber":1,"x":"A"},"warnings":[]}
```

The encoding of a file is another matter: the box has no code pages, so a
name of a code page -- `CP1252` -- is refused with the message v2 gives
for a name it does not know, and the bytes of a file are UTF-16 when the
encoding says so and UTF-8 otherwise.

## The network

`Download(url, file)` fetches a file and writes it on the disk, and the
box does it with `curl`. The answer is the empty text, because that is
what v2 answers.

`curl` is a program of the machine and not of the desktop, so this is the
second capability that works on a host that is not the box -- the first
being the files. Measured on this workstation:

```pwsh
'Download("https://example.com/x", "dl-probe.html")' | target\debug\ahk.exe
```

```json
{"elapsed_ms":66,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":[],"steps":[{"detail":"","elapsed_ms":66,"line":1,"ok":true,"op":"Download"}],"variables":{"a_linenumber":1},"warnings":[]}
```

The file was on the disk afterwards. The `detail` of the step is the empty
text: the answer of the name is nothing.

On a machine without `curl` the reason is its own:

```
curl is not on this machine, and the box has no other way to the network
```

Three things are v2's and not the tool's:

- **A file that is not there on the network is not a failure.** The
  server sends its page of the error, and that page is what is written.
- **A url that cannot be reached at all fails** with the kind of failure
  v2 gives, and the message carries the code of the machine.

## The device processes

The `Processes` capability is how a script starts a program and how it
sees the environment of the session.

| Name | What the box does |
| --- | --- |
| `Run` | Starts the command through `sh -c`, detached: standard input, output and error are `/dev/null`, and the script does not wait. |
| `RunWait` | Starts it through `sh -c` and waits for it, and answers the code and what it wrote. |
| `EnvGet` | Reads the environment of the runner. |
| `EnvSet` | Writes the environment of the runner. |
| `ProcessExist`, `ProcessClose` | The processes are read out of `/proc`: `ProcessExist` answers whether a name is there, and `ProcessClose` ends it. |

`EnvSet` refuses a name that is empty and a name that carries an equal
sign, with the reason of the machine. The environment it writes is the
environment of the runner: the script runs on one thread, so nothing else
is reading it while the change happens.

`ProcessExist("notepad.exe")` answers 1 or 0 on the box, because the
processes are read out of `/proc`. On a host that has no `/proc` -- a
Windows machine, or a container without it -- the name fails with the
reason of the machine:

```json
{"elapsed_ms":0,"error":"the processes of this machine are read out of /proc, and this machine has none","error_line":1,...}
```

## The hotkeys

The keyboard of the box *writes*; the hotkeys *read*. The device that is
read is the physical keyboard of the machine: `/dev/input/eventN` is
opened, the events are read, and the state of the keys is kept.

Three things follow:

- **The device of the box is skipped.** A hotkey that fires on the events
  of the keyboard of the box is a hotkey that fires on what the script
  types, and that is a loop. The virtual devices -- the one of the box
  among them -- are recognised by their `Sysfs` being under
  `/devices/virtual/` and their `Phys` being empty.
- **The device may be named.** `AHK_HOTKEY_DEVICE` says which one to
  read, and it may hold the path of the device or its name. A name is
  looked for among the devices of the machine, the virtual ones included.
  That is how the hotkeys are measured on the box, where there is nobody
  at the keyboard.
- **The runtime owns the registry and the machine owns the watcher.** The
  script says which function a hotkey runs; the machine says which key
  was pressed. The runtime asks between the statements, and only at the
  top level.

A key that is down and a key that is up are answered from the same state:
`GetKeyState` reads what the watcher saw.

On a host that is not Linux the hotkeys cannot be watched at all, and a
script that registers one fails before its first statement:

```
the hotkeys of this box watch a Linux device; this is not Linux
```

That is the one failure whose `error_line` is 0 and which still has steps
before it: the registration happens when the script loads.

### The hook of the input on Windows

The `InputHook` of the v2 watches the keyboard and the mouse, and the way of
it on Windows is the low-level hook of the machine: `SetWindowsHookExW` with
`WH_KEYBOARD_LL` and `WH_MOUSE_LL`
(`crates/ahk-box/src/windows/inputhook.rs`).

The hook is called in the thread that pumps the messages of the machine, and
the thread of the hotkeys is the one that is always in `GetMessageW`: so the
install and the give-back are messages of the window of the hotkeys, and the
procedure of that window does them.

Two rules were measured against the official of v2.0.33:

- **The keys that a program injects are not seen.** The official does not see
  them, not even when another program injects them, and the tree does not see
  them either: the flag `LLKHF_INJECTED` of the hook says it.
- **The names are the names of the v2** — "Enter", "Escape", "LControl", "a",
  "Numpad0", "NumpadEnter", "F1" — and a key that the table does not carry is
  named by its scan code, the way the v1 names it: "sc01E". The mouse answers
  "LButton", "RButton", "MButton", "XButton1" and "XButton2", the same names
  that the hook of the box gives.

**The hook captures; the documentation of the official says that it captures
too.** The documentation of the v2 says that the `InputHook` takes the key away
from the window that has the focus: the window does not see it, and the script
does. The two rules are the property `VisibleText` and the property
`VisibleNonText` of the `InputHook`.

**The defaults are measured.** The script `scripts/hook-defaults.ahk` reads the
four properties of a fresh `InputHook`, and the official of v2.0.33 and the
tree answer the same:

| The property | The official | The tree |
|---|---|---|
| `VisibleText` | 0 | 0 |
| `VisibleNonText` | **1** | **1** |
| `NotifyNonText` | 0 | 0 |
| `MinSendLevel` | 0 | 0 |

So the keys that write text are taken away and the keys that do not write it
are seen by the window that has the focus — the modifiers and the function
keys among them. The record is in
[`docs/corpus/hook-windows.tsv`](../corpus/hook-windows.tsv), and a test pins
the two defaults.

**The taking-away itself is the rule of the documentation, and not measured.**
The official ignores the keys that a program injects — its own `Send`
included (the script `scripts/hook-own-send.ahk` sends a Shift and an F24 and
waits, and neither the official nor the tree sees them) — so the capture
cannot be seen from a script, and the key that a person presses was not
pressed in the window of the measurement.

The trait of the desktop carries the rules
(`Keyboard::input_hook_capture`), and the class of the language gives them to
it when the hook starts, when the script writes them, and when the `KeyOpt`
changes the list of the keys that are suppressed.

**A key that is a hotkey of the script is never taken away.** The hotkey of
the machine is fired by the system, and a key that the hook takes away never
reaches it: the hook compares the key and the modifiers with the hotkeys that
the script registered, the same way the registration reads them.

**The `KeyOpt` of the script says what it wants taken away.** The option `S`
of the `KeyOpt` of the v1 is the list of the keys that are not passed to the
window that has the focus, and the list reaches the machine with the rules of
the capture: a key of the list is taken away, whatever the two rules say.

**Selective per-key capture on Linux and X11.** On Linux (both X11 and
Wayland), `LinuxInputHook::set_capture` acquires `EVIOCGRAB` on the physical
`/dev/input/eventN` keyboard and opens a virtual `/dev/uinput` pass-through
keyboard (`ahk passthrough`): non-suppressed keys are forwarded transparently
to the compositor, suppressed keys (`VisibleText`, `VisibleNonText`,
`KeyOpt("S")`) are swallowed (with `KEY_UP` always matching `KEY_DOWN` so keys
never stick), and every raw transition is shared directly with the global
hotkey/hotstring `Watcher` (`feed_external_key`) so registered hotkeys and
hotstrings never starve while capturing. On X11 hosts without `/dev/input`
(such as FreeBSD), `X11Desktop` subscribes to XInput2 (`libXi.so.6`
`XI_RawKey*`/`XI_RawButton*`) for global hotstrings, hook-level hotkeys, and
passive `InputHook`, and uses `XGrabKeyboard` + `XSendEvent` forwarding when
selective capture is active.

**What the hook was proved with, and what it was not.** The hook installs on
the machine, and the keys that a program injects are ignored — the official of
v2.0.33 ignores them too, its own `Send` included, and the measurement is the
same on the two (the script `scripts/hook-own-send.ahk`). The key that **a
person presses** is not proven here: a program cannot emit a key that is not
injected, so the proof needs a keystroke. The probe is
`scripts/hook-physical.ahk`: it installs the hook, waits ten minutes, and
writes every key that arrives into `hook_physical.out`. It was run six times
— ninety seconds, ten minutes four times, and an hour once — and no key was
pressed in any of those windows, so the file holds only the end of the wait.

A click of the mouse does not count: the `InputHook` of the v2.0.33 is the
keyboard alone, and the tree installs the keyboard alone too — the hook of the
mouse is a thing of the `ks` dialect, whose members the v2.0.33 does not
have.

What stands in for it: the delivery is the same callback for a key of a person
and for a key that a program injects, and the flag `LLKHF_INJECTED` is the
only difference between them; the unit tests of
`crates/ahk-box/src/windows/inputhook.rs` pin the rules of the capture and the
judgement of the key. The record of the measurements is in
[`docs/corpus/hook-windows.tsv`](../corpus/hook-windows.tsv).

## The X11 face: messaging, events, cursor, work area

On an X11 session the backend answers the window questions with the
server's own atoms and the pointer questions with XTEST:

- `send_a_message` / `post_a_message` are a **ClientMessage** of the X
  server (`XSendEvent`), the equivalent of `SendMessage`/`PostMessage`.
- `wait_for_event` reads the display's queue (`XPending` / `XNextEvent`).
- `window_exe` is the `_NET_WM_PID` of the window, then `/proc/<pid>/exe`;
  `always_on_top` / `set_always_on_top` are `_NET_WM_STATE_ABOVE` (read and
  client-message); `the_window_at` is the viewable window that contains
  the point; `monitor_work_area` is `_NET_WORKAREA` of the root.
- `mouse_wheel` is XTEST buttons 4..7; `key_in_layout` is
  `XStringToKeysym` / `XKeysymToKeycode`.
- `cursor_shape` reads the current cursor through **XFixes**, opened with
  a `dlopen` of its own so a machine without XFixes still has the rest of
  the backend; `clip_cursor` confines the pointer with `XGrabPointer` to
  an InputOnly window of the rect.
- The lock lights are the LED mask of `xset q` (read) and `xdotool key`
  (set); the keyboard layout is `setxkbmap -query`.

## The GUI and the menus

`carries_the_gui` is true when the tools of the box are near: the GTK
helper of the window draws the window and its controls, and the whole
`gui_*` surface (open, add, show, list, tree, combo, status, menu bar)
goes through it. The menus are a model in the desktop -- create, add,
delete, rename, enable, check, count -- and `menu_attach` / `menu_show`
draw it with the helper's `menu-bar` op (items `[name, checked, enabled,
callback]`). A click on an item is an event the runtime reads, so
`menu_show` has no synchronous choice to answer.

**The GUI of the v1 is measured against the official of the v1.1.37.02**
(the texts and the legends of the controls are the same):

| The question | The official v1.1.37.02 | The tree on the box |
|---|---|---|
| the text of the `Static1` | "hello control" | "hello control" |
| the legend of the `Static1` | "hello control" | "hello control" |
| the text of the `Edit1` | "the text of the edit" | "the text of the edit" |
| the legend of the `Edit1` | "the text of the edit" | "the text of the edit" |
| the text of the `Button1` | "OK" | "OK" |
| the legend of the `Button1` | "OK" | "OK" |

The flow of the controls is carried with the rule that the official
measures: the first control is at the margin of the window, the next one is
under it with the margin of the window between the two, and a control whose
options name a place in one direction and not in the other goes to the next
column or to the next row.

**The list view, the tree view and the status bar of the v1 are not
verified against the official on this machine**: the official of the
v1.1.37.02 does not finish a script that creates a `ListView` or a
`TreeView` (it stays alive with the window of the script and it answers
nothing), and the behaviour of the `LV_*`, of the `TV_*` and of the `SB_*` is
the reading of the documentation of the v1, and not a measurement. The
probes are in `scripts/v1-probes/`, and the harness says `SKIP` for a probe
that the official cannot answer.

---

← [Desktop backend overview](../design/desktop-backend.md) | Next: [Native calls, COM/D-Bus & memory](native-and-ipc.md)
