# Desktop backend: native calls, variables, COM/D-Bus, Wayland/XKB and memory

> ← [Desktop backend overview](../design/desktop-backend.md) | Previous: [Capabilities & GUI](capabilities.md)

## The native calls

`DllCall` calls a function of a library of the machine. It is split into
three pieces, and the split is the rule of the tree:

- **The marshalling is pure, and it is in the language crate**
  (`ahk::dll`): the names of the types, their sizes, the type of the
  answer, the convention, and the bytes of a value in the encoding its
  type asks for.
- **The call is I/O, and it is the `Native` capability**: the runtime
  hands the desktop a `NativeCall` and the desktop answers with a
  `NativeResult`.
- **The box answers it** (`ahk-box::native`): `LoadLibraryW` and
  `GetProcAddress` on Windows, `dlopen` and `dlsym` on Linux, and a
  trampoline that puts the arguments where the machine wants them.

The trampoline is inline assembly. There is no `libffi`: the shape of the
call is known when it is made -- how many arguments there are, and which
of them are floats -- so the assembly fills the registers and the answer
comes back in one of them.

### The two conventions of x64

- **On Windows the register of an argument is the one of its place.** The
  first four arguments go in RCX, RDX, R8 and R9, and the float of a place
  goes in the XMM of that place.
- **On Linux the register of an argument is the one of its class.** The
  integers go in RDI, RSI, RDX, RCX, R8 and R9, and the floats go in XMM0
  to XMM7 by their own count.

A function that takes a variable number of arguments is carried on Linux
and not on Windows: on Linux the number of the float registers rides in
AL, and the tree writes it there; on Windows the callee saves the float
registers in a room whose size only the callee knows, and the trampoline
cannot know that the callee is variadic.

### The types

`Str`, `WStr`, `AStr`, `Int`, `Int64`, `Short`, `Char`, `Float`, `Double`,
`Ptr` and `UPtr`, with a `U` in front of a whole number and a `*` or a `P`
at the end for the address of the value. The return type is `Int` when it
is left out, and the last parameter may be `CDecl` to say the convention.

The types are UTF-8 and UTF-16 in this tree: `AStr` is the text of the
machine and not the code page of Windows.

The `*` passes the address of a copy. The values of the tree have no
stable address, so the desktop allocates the block, passes its address,
and reads the bytes the callee left there back into the variable of the
caller. Measured on the binary of v2.0.19: `DllCall("kernel32\
QueryPerformanceCounter", "Int64*", &counter)` leaves the count in
`counter`, and so does the tree.

A text that is a variable of the script is the buffer of that variable,
and the machine writes into it: the room of the buffer is the capacity
that the `VarSetStrCapacity` asked for, and the text that the machine
leaves there comes back into the variable. Measured on the binary of
v2.0.33: the `DllCall("GetCurrencyFormatW", "UInt", 0x0400, "UInt", 0,
"Str", "1149.99", "Ptr", 0, "Str", Text1, "Int", 10)` of a script whose
`VarSetStrCapacity(&Text1, 10)` came before it leaves the currency in
`Text1`, and a text that is not terminated inside the room of the variable
is refused with "String not null-terminated.". The v1 has its own rules
for the same call: they are in
[`ahk-v1-dialect.md`](../dialects/ahk-v1-dialect.md), in the paragraph of the text of a
native call of the v1.

The answer on this workstation, with a real library of the machine:

```pwsh
'DllCall("kernel32.dll\GetTickCount", "UInt")' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":[],"steps":[{"detail":"61662390","elapsed_ms":0,"line":1,"ok":true,"op":"DllCall"}],"variables":{"a_linenumber":1},"warnings":[]}
```

That is the one capability that answers a value on a host that is not the
box, because the library is the one of the host.

## The raven, and the libraries of Windows

On the box the library is a `.so`, and the trampoline calls it. When the
library is one of Windows, the box has no Windows of its own -- and the
**raven** answers: a program that emulates a Windows process on Linux,
and inside it a guest program, the **helper**, which loads the library
and calls the function.

- **The routing is a rule of the box.** A name that carries a slash, or
  `.so`, is a library of this machine and the direct path answers it.
  Every other name is a library of Windows and the raven answers it. The
  backslash of a path of Windows is what sends a call there. On Windows
  the machine is the Windows, and every library is called directly: the
  raven is not there.
- **Two guests.** One of the sixty-four bits and one of the thirty-two.
  The guest of the sixty-four bits is asked first; the guest of the
  thirty-two is asked when the first does not have the library. A library
  of thirty-two bits is only called by a guest of thirty-two bits.
- **The protocol** is one line per call, tab separated, every value in
  hexadecimal: the library, the function, the type of the answer, the
  number of the arguments, and then the type and the value of every
  argument. The answer is `ok` and the value and the blocks that came
  back, or `error` and the reason.
- **The reasons are the ones of v2.0.33**: `Failed to load DLL.`,
  `Call to nonexistent function.`, `Invalid arg type.` and
  `Invalid return type.`.
- **The raven is a long-lived process.** It starts with the first library
  of Windows a script asks for and lives until the desktop is dropped. Its
  standard error goes nowhere -- the reason comes back in the protocol,
  and a pipe nobody reads fills up and stops the raven. The pipe of its
  standard input is held by the runner, so the kernel closes it when the
  runner dies and the raven stops with it; the emergency stop does not
  have to know about the raven.

The raven is named by `AHK_RAVEN` and `AHK_RAVEN_HELPER`, and a box that
does not have the two of them says so:

```
this box has no raven: the libraries of Windows cannot be called.
```

The helper is `crates/ahk-box/helper/helper.c`, built for a guest with no
C runtime, and it is only imported from five functions of the `kernel32`.
The kernel32 the raven serves is its own and not the one of Microsoft, so
a function the raven does not serve is `Call to nonexistent function.`
even when Windows has it.

## The machine variables

One hundred and thirty-one built-in variables of v2 are carried, and the
names that ask the machine are answered by the `Machine` capability.
Twenty-four of them answer with a value on the box; the rest say why they
cannot.

| Name | Where the answer comes from on the box |
| --- | --- |
| `A_UserName` | `USER` |
| `A_ComputerName` | The kernel's hostname, and `HOSTNAME` when the kernel will not answer |
| `A_ComSpec` | `SHELL` |
| `A_OSVersion` | `/proc/sys/kernel/osrelease` |
| `A_Language` | `LC_ALL`, then `LANG`, then `LANGUAGE`, then `/etc/locale.conf` |
| `A_IsAdmin` | The effective user id is zero |
| `A_AppData` | `XDG_DATA_HOME`, or `~/.local/share` |
| `A_AppDataCommon` | `/usr/share` |
| `A_Desktop` | `XDG_DESKTOP_DIR` of `user-dirs.dirs`, or `~/Desktop` |
| `A_StartMenu` | The folder of the applications of the user |
| `A_StartMenuCommon` | `/usr/share/applications` |
| `A_Startup` | `~/.config/autostart` |
| `A_StartupCommon` | `/etc/xdg/autostart` |
| `A_MyDocuments` | `XDG_DOCUMENTS_DIR`, or `~/Documents` |
| `A_Temp` | `TMPDIR`, or `/tmp` |

The names that have no answer on the box, each with its reason:

| Name | The reason |
| --- | --- |
| `A_DesktopCommon` | `the machine has no desktop for everybody: the desktop of the session is the one of the user.` |
| `A_Programs`, `A_ProgramsCommon` | `the machine has no programs folder: the start menu of the user is the folder of the applications.` |
| `A_WinDir`, `A_ProgramFiles` | `this is a name of Windows, and this desktop is not Windows.` |
| `A_TimeIdle`, `A_TimeIdlePhysical`, `A_TimeIdleKeyboard`, `A_TimeIdleMouse` | `the XDG portal of this box does not publish the Idle interface, and the session has no idle monitor.` |
| `A_ScreenDPI` | `this desktop does not know the scale of the output.` |
| `A_AhkPath` | `this runtime is not AutoHotkey, and it has no path of an executable.` |
| `A_ScriptHwnd` | `this runtime has no window of its own: it is a script that runs and ends.` |
| Any folder the machine does not have | `the machine has no such folder.` |

The names that the runtime knows without asking anybody answer on every
host: `A_AhkVersion` is `2.0.33`, `A_PtrSize`, `A_Is64bitOS`,
`A_EndChar`, `A_Space` and `A_Tab`.

`A_TickCount` is the clock of the run: the milliseconds since the run
began, from an arbitrary origin, never going backwards. It is not the
uptime of the machine, and it starts at zero.

```pwsh
@'
a := A_TickCount
Sleep 300
b := A_TickCount
MsgBox a " " b
'@ | target\debug\ahk.exe
```

```json
{"elapsed_ms":300,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":["0 300"],"steps":[{"detail":"a = 0","elapsed_ms":0,"line":1,"ok":true,"op":"Assign"},{"detail":"300","elapsed_ms":300,"line":2,"ok":true,"op":"Sleep"},{"detail":"b = 300","elapsed_ms":0,"line":3,"ok":true,"op":"Assign"},{"detail":"0 300","elapsed_ms":0,"line":4,"ok":true,"op":"MsgBox"}],"variables":{"a":0,"a_linenumber":4,"b":300},"warnings":[]}
```

### The machine on a host that is not the box

Every name above is answered from the Linux machine, and a host that is
not Linux has none of those places to read. The answer is the reason of
the name, and the reason names the file or the variable that was not
there:

```pwsh
foreach ($v in 'A_UserName','A_ComputerName','A_IsAdmin','A_OSVersion','A_Language','A_Temp','A_ComSpec','A_AppData') {
  "x := $v" | target\debug\ahk.exe
}
```

| Name | The answer on a Windows host |
| --- | --- |
| `A_UserName` | `the session does not carry the name of the user: the environment has no USER.` |
| `A_ComputerName` | `the session does not carry the name of the computer: the environment has no HOSTNAME.` |
| `A_IsAdmin` | `the rights of an administrator are the effective user id, and this is not Linux.` |
| `A_OSVersion` | `the version of the operating system is the release of the kernel, and this is not Linux.` |
| `A_Language` | `the session does not carry the language: the environment has no LC_ALL, LANG or LANGUAGE, and /etc/locale.conf is not there.` |
| `A_ComSpec` | `the session does not carry the shell: the environment has no SHELL.` |
| `A_Temp` | `/tmp` -- the fallback of the folder, and a folder that does not exist on that host |
| `A_AppData` | `the machine has no such folder.` |

`A_Temp` is worth pointing at: the folder capability asks the machine
whether the folder exists, and `/tmp` is what `TMPDIR` falls back to
before that question. On a host with no `/tmp` the answer is still
`/tmp`, because none of the fallbacks is checked. That is a divergence
worth knowing and the only one of the table that answers a value instead
of a reason.

The full report of one of them:

```json
{"elapsed_ms":0,"error":"the session does not carry the name of the user: the environment has no USER.","error_line":1,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

The dates are the exception in the other direction: `A_Now`,
`A_NowUTC`, `A_WDay` and the rest come from the clock of the host, which
is the standard library, so they answer on every host.

## The environment variables

The backend and the runner read these variables. Every one of them is a
setting of the machine and not of the script: a script reads them with
`EnvGet`, and a host sets them before the run.

| Variable | Who reads it | What it does |
| --- | --- | --- |
| `AHK_DESKTOP` | The runner | `x11` selects the X11 backend when Xlib and XTEST resolve. Anything else, or nothing, is the uinput/Wayland backend. |
| `AHK_DISPLAY` | The X11 backend | The display to open. Falls back to `DISPLAY`, then `:0`. |
| `DISPLAY` | The X11 backend, the X11 window path, the folder of the user | The display, and `/tmp/.X11-unix/X0..X7` when there is none. |
| `WAYLAND_DISPLAY` | The desktop | Whether the session is Wayland. It picks the Wayland path for the windows and the clipboard over the X11 one. |
| `XDG_RUNTIME_DIR` | The desktop | Where the Wayland socket is looked for, when `WAYLAND_DISPLAY` is not set. `/run/user/<uid>` is what it is set to. |
| `HOME` | The folders, the pid file | The home of the user. |
| `USERPROFILE` | The pid file | The home, after `HOME`, on a host that has one. |
| `XDG_DATA_HOME` | The folders | `A_AppData` and the start menu of the user. |
| `XDG_CONFIG_HOME` | The folders | The startup folder and `user-dirs.dirs`. |
| `XDG_CACHE_HOME` | The runner | Where the pid file goes. |
| `TMPDIR` | The folders | `A_Temp`. |
| `USER`, `HOSTNAME`, `SHELL`, `LC_ALL`, `LANG`, `LANGUAGE` | The machine | The user, the computer, the shell and the language. |
| `TZ` | The clock of the host | The zone of the date. |
| `AHK_HOTKEY_DEVICE` | The hotkey watcher | The keyboard to read for the hotkeys: a path, or a name of a device. |
| `AHK_RAVEN` | The native calls | The program of the raven. |
| `AHK_RAVEN_HELPER` | The native calls | The guest of the sixty-four bits. Both this and `AHK_RAVEN` are needed for the raven to exist. |
| `AHK_RAVEN_HELPER32` | The native calls | The guest of the thirty-two bits. Optional: without it a library of thirty-two bits answers `Failed to load DLL.`. |

The four that change what a run does, and that are worth setting
deliberately:

- **`AHK_DESKTOP=x11`** is the only way to pick the X11 backend, and it
  picks it only when Xlib and XTEST resolve on the machine. A host
  without them ignores the variable and stays on the uinput backend
  instead of failing at the first statement.
- **`AHK_DISPLAY`** sets the display of the X11 backend without
  disturbing the session's own `DISPLAY`. That is why it exists beside
  `DISPLAY`.
- **`AHK_HOTKEY_DEVICE`** is what makes a hotkey measurable on a box
  where nobody is at the keyboard: point it at the keyboard the box
  writes, and a script that types with `Send` fires its own hotkey.
- **`AHK_RAVEN`, `AHK_RAVEN_HELPER` and `AHK_RAVEN_HELPER32`** are the
  three paths of the raven. A box that sets only some of them gets the
  reason, and not a wrong answer.

## The object model of the session: native COM shims and D-Bus (`DBusObject`)

Windows has COM; on Linux `ComObject` / `ComObjCreate` supports **both**
native Rust shims for the most common Windows ProgIDs and **D-Bus**
(`DBusObject`) for Linux session services:

- **Native Linux COM shims** (`crates/ahk-box/src/com_shims.rs`):
  `Scripting.Dictionary`, `WScript.Shell`, `Scripting.FileSystemObject`,
  `WinHttp.WinHttpRequest` / `MSXML2.XMLHTTP`, and `ADODB.Stream` run natively
  in Rust without Wine.
- **D-Bus (`DBusObject`)**: any D-Bus service name (`org.freedesktop.*`, etc.)
  routes through `busctl --user` (`get-property`, `set-property`, and `call`
  with the D-Bus signature of the arguments). Low-level COM-only features with
  no D-Bus equivalent (raw dispatch indices, manual `VARIANT`s, COM event
  sinks) stay honest refusals rather than returning a wrong answer.
- **The guest of the box**: a `ProgID` the bus does not know is made by the
  guest -- the raven, or Wine -- and the host asks it for its members by
  name. It is the next section.

### The bridge of the COM of Windows

**Where it lives.** `serve_com` of `crates/ahk-box/helper/helper.c` is the
guest side: `ole32` and `oleaut32` are loaded by name, `CoInitializeEx` is
taken once, and a member is asked through the table of the `IDispatch` of
the object. `Raven::com_create`, `Raven::com_member` and `Raven::com_release`
of `crates/ahk-box/src/raven.rs` are the host side of the protocol, and
`the_object_of_the_guest`, the `Guest` arm of `com_member` and
`the_pair_of_the_guest_value` of `crates/ahk-box/src/desktop.rs` are the
desktop side.

**Who answers a name.** The native shim first; then the bus, when
`busctl --user tree` says the bus knows the name (or the introspection of
`dbus-send` says so on a host without `busctl`); the guest only for the
names the bus does not have; and a guest that refuses leaves the reason of
the bus.

**The protocol.** One line per request, tab separated:

| The request | The answer |
|---|---|
| `@com_create \t progid_hex [\t iid_hex]` | `ok \t id \t` |
| `@com_get \t id \t name_hex \t count \t (kind \t value) ...` | `ok \t kind \t value \t` |
| `@com_put \t id \t name_hex \t count \t (kind \t value) ...` | `ok \t 0000000000000001 \t` |
| `@com_call \t id \t name_hex \t count \t (kind \t value) ...` | `ok \t kind \t value \t` |
| `@com_method \t id \t index \t return-type \t count \t (kind \t value) ...` | the answer of a call |
| `@com_slot \t pointer_hex` | `ok \t id \t` |
| `@com_release \t id` | `ok \t 0000000000000001 \t` |

The kinds are `str` (the hex of the UTF-8), `int` (a decimal), `dbl` (the
hex of the eight bytes of the IEEE 754), `bool`, `obj` (the id of another
object of the guest), `unk` (an object that does not know dispatch), `empty`,
`arr` (a `SAFEARRAY`) and `unsupported` (the VARTYPE the bridge does not
read). The answer of an array is `ok \t arr \t <vt> ; <dims> ; <items> \t`:
`<vt>` is the VARTYPE without `VT_BYREF` as a decimal number (`8204` for
`VT_ARRAY | VT_VARIANT`), `<dims>` is `lb:count` for every dimension joined
by `,` (`0:0` when the machine gives no array, more than eight dimensions
or no bound), and `<items>` is one tagged value for every element joined by
`,`: `s:<hex of the UTF-8>`, `i:<decimal>`, `d:<hex of eight bytes>`,
`b:1` or `b:0`, `o:<slot>` (an object of the guest), `u:<slot>` (one that
does not know dispatch) and `e:` (an element the bridge does not carry).
The host reads the three sections, the pairs of the dimensions and the tags
of the elements, and answers the array of the tree. A read without a
count is the read of the guest that came before, and a write that carries
`kind value` in the place of the count is the write of a single value: the
host keeps that shape when there is one value, so that a guest of an earlier
build still takes it. The arguments of the COM are the reverse of the ones
of the script, the value of a write is the last one and the machine names
it with `DISPID_PROPERTYPUT`, the empty name is `DISPID_VALUE`, a call asks
`DISPATCH_METHOD | DISPATCH_PROPERTYGET` and then `DISPATCH_METHOD`, and a
failure is `error \t 0x........ \t` -- the number of the machine, which the
host turns into the word that the desktop of Windows turns it into
(`crates/ahk-box/src/com_reason.rs` is the one table the two use).

A name that is written as a class identifier (`{...}`) is asked for with
`CLSIDFromString`, and the interface the script names is the one the object
is made for. A method is called by its place in the table of the object:
`@com_method` names the object with its id and the method with its place,
the object is the first argument of the call, and a pointer that comes back
is an object of the guest -- the host asks for its place with `@com_slot`,
keeps it, and gives the script the handle of the place of the desktop.

**The questions of the bridge.** A read whose name starts with the byte 1
is a question of the bridge and not a member of the object; a guest of an
earlier build answers the number of the machine for an unknown name, and
the host reads that as "the guest does not know the question" -- the
transport never waits for a line that does not come. The question of this
round is the source of the events of the object,
`@com_get \t id \t 01736f75726365 \t 0` (the byte 1 and `source`): the
answer is `ok \t notype \t` when the object has no information of its type,
`ok \t none \t` when the type names no source of events by default,
`ok \t machine \t 0x<hex of the number of the machine> \t` when a source
is named and the machine refused the container of the connection points or
the connection point of the source, and
`ok \t source \t <hex of the sixteen bytes of the number of the source> \t`
when the source and its connection point are there.

**The class the helper makes itself.** The machine of Windows registers the
enumerator of the installed applications (`{0B124F8F-91F0-11D1-B8B5-006008059382}`)
and the applications it hands out; the Wine of the box registers neither, and
the helper makes both over the packages of the machine: the folders of
`/var/lib/pacman/local`, each one with a `desc` of its own. The enumerator
answers `IEnumInstalledApps::Next` (the place 3 of its table) with `S_OK`
and the next application, or `S_FALSE` at the end of the list; an
application answers `IShellApp::GetAppInfo` (the place 3 of its table) and
fills the eighteen fields of `APPINFODATA`. A package has a name, a
version, a description, an url, a packager, a repository and a date of
installation: they are the display name, the version, the comments, the url
of the support, the publisher, the source and the date (the day of the Unix
time, as eight digits); the place is the folder of the package; the other
fields are not facts of a package and stay empty. Measured on the box:
**1709 applications**, the first is `7zip` `26.06-1.1` of `cachyos-extra-znver4`
installed on `20261109`; the enumeration takes four seconds in a run where
the guest starts with it, and the whole example -- the enumeration and a
message for each application -- takes three.

**The place of the `VARIANT`.** The `VARIANT` of the machine is
twenty-four bytes, and the helper carries a place of that size with a
`_Static_assert` on it: a place of sixteen bytes made a call of two
arguments read its second argument out of the middle of the first one, and
made the answer of `Invoke` spill eight bytes over what came after it. The
desktop of Windows carried the same defect -- `TheVariant` of
`crates/ahk-box/src/windows/events.rs` -- and carries the place of the
machine now.

**What the box needs.** `Paths::discover` looks for `helper.exe` beside the
binary (`helper/helper.exe` and `helper.exe`), in `helper/` of the manifest
directory of the build and in `~/.local/share/ahk`, and for `wine` on the
`PATH`; `AHK_RAVEN` and `AHK_RAVEN_HELPER` name the two of them, and
`AHK_RAVEN_BACKEND=wine` makes the guest run with the command line of Wine.
Measured on the CachyOS box: the box has `wine` and none of the three
places, and the probe without the variables falls to the bus (`Call failed:
The name is not activatable`); the probes ran with
`AHK_RAVEN_HELPER=/home/danalec/helper-build/helper.exe` and
`AHK_RAVEN_BACKEND=wine`.

**What is not carried.** The events of an object of the guest are not
carried: the guest would have to advise a sink of its own and pump the
messages of the apartment. The bridge asks the machine what the source of
the events of the object is, and answers what the official answers for what
it finds: an object whose type names no source by default is refused with
`E_NOINTERFACE` -- the rule measured on Windows on the
`WinHttp.WinHttpRequest.5.1`, applied to the objects of the guest whose only
implementation has the flags 0 --, a refusal of the machine is the refusal
of the machine, and an object that names a source is refused by the bridge.
Measured on the box: the eight ProgIDs the guest makes -- `SAPI.SpVoice`,
`WScript.Network`, `MSXML2.DOMDocument`, `ADODB.Connection`,
`ADODB.Recordset`, `Shell.Application`, `WbemScripting.SWbemLocator` and
`MSXML2.FreeThreadedDOMDocument` -- answer `(0x80004002) No such interface
supported` to `ComObjConnect`, and a guest of an earlier build answers the
sentence the bridge gave before, without a line that waits. A kind the
bridge does not read answers the number zero, the way the desktop of
Windows answers the kinds it does not read. The arrays are carried now: the
`Keys` and the `Items` of the dictionary of the guest answer a `ComObjArray`
of the kind `8204` with `MinIndex` 0, `MaxIndex` 1 and two values of an
enumeration -- `one` and `two` in the `Keys`, `1` and `2` in the `Items` --
measured on the box with the helper built from the `helper.c` of the tree,
and the same answer on the shim of the box and on the desktop of Windows,
against the binary of v2.0.33. The member by
default is carried: `dict["one"]` and `dict["two"] := 2` of the dictionary
of the guest, asked for by its class identifier, answer `1` and `2`. An
object that does not know dispatch is kept as an object of that kind; no
object of the box answers one, so the rule is pinned by a case of the host.
What was measured, and what was not, is in [`docs/pending.md`](../pending.md)
(section 3.5).

### The Windows APIs the box answers itself

**Where it lives.** `crates/ahk-box/src/windows_api.rs` holds the APIs of
Windows whose answer is a fact of the Linux machine or a computation, and
`crates/ahk-box/src/desktop.rs` asks it before the guest: at the top of
`call_native`, so that a name without a library answers too, in `windows()`
before the raven, and in `windows_load()`, where a library the box carries
does not start a guest. A call whose arguments are not the ones that were
measured is left to the guest, and so is a class the box does not carry.

**What the box carries.**

| The API | What the box answers |
|---|---|
| `kernel32!GetDurationFormat`, `GetDurationFormatEx` | the text of a duration, in the format of the machine of Windows |
| `ntdll!NtQuerySystemInformation`, the classes 7, 0x3D and 0x91 | the devices, the processors and the secure boot of the machine |
| `wtsapi32!WTSQuerySessionInformation` (the class 29), `WTSFreeMemory` | the session of the box is not a session of a remote desktop |
| `netapi32!NetGroupEnum`, `NetGroupGetInfo`, `NetGroupGetUsers`, `NetApiBufferFree` | the groups of `/etc/group`, and their members |
| `iphlpapi!GetNetworkConnectivityHint` | the level of the connectivity, from the route of default and the name server |
| `ntdll!NtQuerySystemInformation`, the classes 0x10 and 0x40 | the table of handles of the guest, with the length it needs |

**The tables of handles.** The guest answers the length it needs as zero
when the buffer is too small, and a script that grows its buffer by that
length never leaves its loop (measured with the two scripts of the corpus of
the box). The box asks the guest for the table with a block of its own -- a
mirror of the runtime that grows until the guest answers -- and answers the
caller the length the table has: the buffer is too small and gets the
length, or the table goes into it. A guest that never answers a table for
the class is a failure with the reason, and never a length of zero.

**The parity with the machine of Windows**, measured with one probe on both
hosts:

| The question | The box | Windows |
|---|---|---|
| `GetDurationFormat(817000)` | `0:13:37` | `0:13:37` |
| `GetDurationFormat(421337, "hh:mm:ss.fff")` | `00:07:01.337` | `00:07:01.337` |
| `GetDurationFormat(2520000, "mm' Minutes")` | `42 Minutes` | `42 Minutes` |
| `GetDurationFormat(43140000, "hh' Hours and 'mm' Minutes")` | `11 Hours and 59 Minutes` | `11 Hours and 59 Minutes` |
| `GetDurationFormat(90000000)` | `25:00:00` | `25:00:00` |
| the size of the text, with and without a format | 8 and 13 | 8 and 13 |
| the answer of the second call | 8 | 8 |
| the class 7 with 8, 23, 25 and 4096 bytes | `0xC0000004`, length 24 | `0xC0000004`, length 24 |
| the class 7 with 24 bytes | success, length 24 | success, length 24 |
| the class 0x3D with 80 bytes | `0xC0000004`, length 800 | `0xC0000004`, length 2560 |
| the class 0x3D with 65536 bytes | success, length 800 | success, length 2560 |
| the class 0x91 with 1, 2 and 3 bytes | mismatch, success, success | mismatch, success, success |
| `WTSQuerySessionInformation` | 1, size 1, value 0 | 1, size 1, value 0 |

The lengths differ because the machines differ: the box has ten processors
and Windows thirty-two, and the box has one disk where Windows has five.

**What is not a fact of the machine.** The floppies and the tapes of the
class 7 have no counterpart on Linux, and they are zero -- the machine of
the tree answered zero for both. The limits and the states of a processor
are zero; the cost of the connectivity is `Unknown`; the comment of a group
of Linux does not exist, and it is an empty text. The formats of the other
locales are not carried: the format that is not given is the `h:mm:ss` of
the user locale of the machine of the tree.

## Universal XKB keymaps, multi-compositor Wayland, AT-SPI2, and Linux FFI polish

- **Universal XKB layouts (`crates/ahk-box/src/keymap.rs`)**: loads
  `libxkbcommon.so.0` dynamically via `dlopen` (zero build-time dependency)
  for bidirectional `evdev` <-> Unicode translation across any XKB layout
  worldwide, with built-in fallback tables (`us`, `br`, `de`, `fr`, `es`,
  `gb`, `pt`, `it`, `dvorak`, `colemak`) and ISO 14755 (`Ctrl+Shift+U`)
  Unicode fallback typing.
- **Live `evdev` `InputHook` & hotstrings (`crates/ahk-box/src/hotkeys.rs`)**:
  reads keyboard + mouse `/dev/input/event*` devices with modifier tracking,
  opt-in `EVIOCGRAB`, and layout-aware hotstrings (`:C:`, `:?:`, `BackSpace`).
- **Wayland compositor IPC & universal screenshots**: window management across
  COSMIC, Hyprland, Sway, KDE KWin, GNOME Mutter, and XWayland (`wmctrl`),
  plus screen capture via `grim`, `spectacle`, `gnome-screenshot`,
  `xdg-desktop-portal`, or `import` with in-process PNG cropping.
- **AT-SPI2 external controls (`crates/ahk-box/src/atspi.rs`)**:
  `ControlGetText`, `ControlGetItems`, `ControlChooseIndex`,
  `ControlChooseString`, and `ControlGetChoice`.
- **Wine registry bridge (`crates/ahk-box/src/registry.rs`)**: `RegRead`,
  `RegWrite`, `RegDelete`, and `Loop Reg` interoperate with `user.reg`,
  `system.reg`, and `userdef.reg` in `WINEPREFIX`.
- **Linux FFI & process primitives**: `aarch64` AAPCS64 trampoline (including
  16-byte struct returns), `SIGSEGV`/`SIGBUS` `DllCall` fault guard
  (`__sigsetjmp`/`siglongjmp` -> catchable `0xc0000005`), Unix `errno` <->
  `A_LastError`, `pidfd_open` zero-CPU `ProcessWaitClose`, `#SingleInstance`,
  and `.desktop` `X-AHK-*` metadata.

## Reading the memory of the process

`read_memory` (of the `Clipboard` trait, the face `ClipboardAll` reads
through) is `/proc/self/mem`: the bytes of the process itself at an
address, the Linux equivalent of `ReadProcessMemory` of the current
process.

**The requirement of a FreeBSD:** the procfs of a FreeBSD is **not
mounted by default**, and the read of the memory needs it. The host needs
one line in `/etc/fstab` and a mount:

```
procfs /proc procfs rw 0 0
```

```sh
mount -t procfs procfs /proc
```

Without the mount, the read answers with the reason of the machine ("the
memory of the process is read through /proc/self/mem, and this machine has
no /proc"), and the tree does not mount it itself: the mount is a
privilege of the root, and the script of a user is not the root. The
requirement is written out in
[the audit of the FreeBSD and of the Mac](../freebsd-macos-audit.md#2.1).

---

The names, with the state of each one, are `docs/v2-reference.md` and
`docs/v1-reference.md`, and `docs/v2-capability-report.md` groups them by
area. The report of a run, the flags and the guard rails are
[the runner and the report](../runner-and-report.md). The windows of a
Wayland compositor are
[the Wayland toplevel enumeration](../wayland-toplevel-enumeration.md).

---

← [Desktop backend overview](../design/desktop-backend.md) | Previous: [Capabilities & GUI](capabilities.md)
