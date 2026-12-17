# The AHK_H: what the two forks add, and the plan to carry them

> **Measured.** The two releases were read out of
> `../ahkdll-v1-release` and `../ahkdll-v2-release` (the release repos of
> HotKeyIt: `github.com/HotKeyIt/ahkdll-v1-release` at `99db51a`,
> `github.com/HotKeyIt/ahkdll-v2-release` at `3eb870c`). The feature lists
> come out of the CHMs of the releases — `AutoHotkey_H.chm`, pages
> `AHKH_Features.htm` and `AHKH_ChangeLog.htm` (445 pages), and
> `AutoHotkey_H v2.chm`, page `AutoHotkey.htm` with the 107 command pages
> under `docs/commands/` (117 pages) — and the export tables come out of
> the PE export directories of `x64w/AutoHotkey.dll` and
> `x64w/AutoHotkey.exe` of each release. The `HASH` file of each release
> pins the binaries. The state of the tree is release **0.9.12**:
> **all phases H0–H8 are carried in full (0 pending across the 231 contract
> rows of `h1`/`h2`), including phase E0 of
> [`docs/design/ahk2exe-design.md`](../design/ahk2exe-design.md) (`ResDllCreate`, `BinRun`,
> `DynaRun`), `#UseStdLib` resource `LIB\*.AHK` auto-include, `#Include
> <lib:...>`, `Lib.lnk`, `/Execute`, GUI `Scroll`/`VScroll`/`HScroll` +
> `AX`..`AHR` auto-position, `ComValue` truthiness, `InputHook("A")`,
> hotstring end-char chaining, `h1` command-comma forms, `MCodeH(hex,
> definition)` /
> quoted `#DllImport`, and `ahk-dll` COM server, `g_FirstThreadID`/
> `g_ThreadExitApp` data exports, `.def` ordinals, and `mini` build.**
> `--dialect=h1` and `--dialect=h2` are the two gates;
> `crates/ahk/reference/ahk-h.surface.tsv` is the contract, generated from
> the two releases by `scripts/measure-ahk-h.py`: **137 rows**, of which
> **94 are of both forks**, 27 of the v2-H only and 16 of the v1-H only.
> The two gates see them as 231 rows; of those **197 answer a value, 30 are
> exported by the binary, 4 are no names of the fork and 0 are pending** —
> the numbers `crates/ahk/tests/h_surface.rs` pins.
> The values are, **under both gates**: the 17 pure names (`ToChar`,
> `ToUChar`, `ToShort`, `ToUShort`, `ToInt`, `ToUInt`, `HIBYTE`, `LOBYTE`,
> `HIWORD`, `LOWORD`, `MAKEWORD`, `MAKELONG`, `MAKEWPARAM`, `MAKELPARAM`,
> `MAKELRESULT`, `MAKELANGID`, `MAKELCID`), `DirGetParent`, `GetEnv`,
> `ErrorMessage` and `FileReplace` (the last answers the page's 0 on a
> failed write with the reason instead, and that is not measured), the
> variables `Null`, `A_AhkDir` (the directory of the runner, measured
> live), `A_DllPath` and `A_IsDll`, `BinToHex`, `HexToBin` and `IsBOM`
> (the write-back of `HexToBin` is the `&var` of the v2 and the output
> shape of the v1, which the runtime hands to the handler as the same
> reference), `ObjByRef` (the object of the class `byrefobject`, whose
> property reads and writes the variable; up to eight variables, where
> the page says any number), `#WindowClassMain` and `#WindowClassGui`,
> `Struct` and `sizeof`, and the handles `Alias`, `GetVar`, `FindFunc` and
> `FindLabel` (H3, below), and the native calls `DynaCall`, `MCodeH`,
> `#DllImport` and `ComObjDll` (H4, below: the examples of the
> pages are measured against the machine of the runner, the readings of
> the tree are listed with the phase). The name `WinApi` is a row of the
> contract that is **no name of the fork** (measured on the two releases: the
> v1-H refuses the call with "Call to nonexistent function." and the v2-H
> reads it as a variable that was never assigned, and the tree answers the
> same), and the names of its table are called directly. **Under the h1 alone:**
> `StrPutVar`, whose answer counts the terminator of the encoding (a
> width that is not measured), and `#WarnContinuableException` (accepted,
> and changing nothing: this runtime shows no warning of an access
> violation). **Under both gates:** the variable `A_DllDir`. **Under the h2
> alone:** `Between`,
> `Cast`, `Swap` and `StrBuf` (the `StrBuf` of the page, UTF-8 by
> default and `CP0` answering the bytes of the text as they are);
> `JSON`, which the page names a class (`JSON.Parse` and
> `JSON.Stringify` are the methods of the object the name reads as; the
> mapping of the values is not measured); `GetProcessParameter` (the
> command line through `NtQueryInformationProcess` on the Windows and
> `/proc/<pid>/cmdline` on the box; the working directory refuses on the
> Windows, where the kernel has no class for it); `WinGetPIDList` (the
> pids of the windows that answer, and the array form that asks for the
> windows the script does not see); the commands of the v1 `EnvUpdate`,
> `Progress` and `SplashTextOn`; the object features
> `#DefineDefaultObjectValue`, `UMap`, `UArray` and `UObject`. The two
> handles of the script and of its globals, `A_ScriptStruct` and
> `A_GlobalStruct`, are rows of both gates and are carried: the fork
> answers the address of its `g_script`, and the tree answers a handle,
> which is not that address.
> **Their semantics are the ones of the CHM pages**, and they are not
> measured on the binaries: the release binary of the v2-H does not start
> on the host of this round, and the places where a page leaves the answer
> open are named in `crates/ahk/src/h.rs`. The **function form** is the one
> carried; the command form of the pages with the comma of the v1
> (`ToInt var`, `Alias refvar, var`) is not. The parity
> test `crates/ahk/tests/h_surface.rs` pins the four facts of the table,
> `crates/ahk/tests/h_names.rs` pins the answers of the carried names,
> `crates/ahk/tests/h_struct.rs` the examples of the page of the `Struct`
> and `crates/ahk/tests/h_native.rs` the native calls,
> and the surfaces of the v1 and of the v2 do not move by one name.

The two releases are **AutoHotkey_H**, the fork of HotKeyIt:

| Release | Base | What it is |
|---|---|---|
| `ahkdll-v1-release` | AutoHotkey **v1.1.37.02** merged into AutoHotkey_H 1.1.33.10 | the v1 with the H additions; the same base the tree's v1 dialect already targets |
| `ahkdll-v2-release` | **AHK_H 2.0-beta** (the v2 line, beta base) | the v2 with the H additions; the base is *older* than the tree's v2.0.34 |

Both are **GPL-2.0** (`LICENSE` of each release; the v2 CHM says the
same). This tree is Apache-2.0. The rule is the one of
[ahk-x11-comparison.md](../ahk-x11-comparison.md): **the behaviour may be
ported, the code may not.** Everything below is a clean-room port from
the documentation and from measurement on the binaries — no source of
the fork is read into this tree. MemoryModule inside the fork is MPL-2.0
(Joachim Bauch) and the 7-Zip module is LGPL: neither is copied or
embedded either.

- [The comparison](#the-comparison)
  - [The families](#the-families)
  - [The names both forks add](#the-names-both-forks-add)
  - [What only the v1-H adds](#what-only-the-v1-h-adds)
  - [What only the v2-H adds](#what-only-the-v2-h-adds)
  - [The export model](#the-export-model)
- [What the tree already has to build on](#what-the-tree-already-has-to-build-on)
- [The guardrails](#the-guardrails)
- [The gate](#the-gate)
- [The contract and the instruments](#the-contract-and-the-instruments)
- [The phases](#the-phases)
- [The decisions that are not the writer's](#the-decisions-that-are-not-the-writers)
- [What stays out](#what-stays-out)

---

## The comparison

### The families

| Family | v1-H | v2-H | The tree |
|---|---|---|---|
| Multi-threading | `AhkThread`, `AhkExported`, dll-per-thread | `NewThread`, `ThreadObj`, in-process threads | `AhkThread` under the h1 and `NewThread` and `ThreadObj` under the h2 (H5): a worker that runs a whole script with its own globals, its own `A_Args` and its own title |
| Thread sharing | `Alias`, `GetVar`, `CriticalObject`, `CriticalSection`, `ObjShare` | the same | `CriticalSection` and `CriticalObject` under both gates; `Alias` and `GetVar` as the handle of the tree (D2, with the comma form of the v1 refused); `ObjShare` as a marshalled proxy over the queue of the worker (D6) |
| Exported control | `ahkdll`…`ahkExecuteLine` (18 exports) | `NewThread` + 12 thread-id exports | the 30 rows that the binary exports across the two gates (18 under h1, 12 under h2; H8: the tables of the forks in the crate `ahk-dll`), and the control object of the worker (H5) |
| COM embedding | `AutoHotkey.Script` (4 GUIDs) | `AutoHotkey2.Application` (1 GUID) | COM client + clean-room in-process COM server in `ahk-dll` (`DllCanUnloadNow`, `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`, `com_ahkReady`, `com_ahkTerminate` for all 5 Unicode CLSIDs; `.ANSI` excluded) |
| Structures | `Struct`, `sizeof`, Windows type table | the same | carried under both gates (H3): a definition-string mechanism beside the v2.1 struct *classes*, which stay as they are |
| Native calls | `DynaCall`, `#DllImport`, `WinApi`, `MCodeH`, `ComObjDll` | the same | carried under both gates (H4): over the `DllCall` marshalling the tree has |
| MemoryModule | 8 functions | 7 functions | the seven of the memory module under both gates (H7): `MemoryLoadLibrary`, `MemoryGetProcAddress`, `MemoryFreeLibrary`, `MemoryFindResource`, `MemorySizeofResource`, `MemoryLoadResource`, `MemoryLoadString`, and `ResourceLoadLibrary` under the h1 |
| Resources | `ResGet`…`ResDllCreate`, resource LIB, compressed resources | the same | all six of the resource API under both gates (H7 + phase E0): `ResExist`, `ResGet`, `ResPut`, `ResPutFile`, `ResDelete`, `ResDllCreate` (clean-room PE32+ `.rsrc` DLL via `crates/ahk/src/h/pe_write.rs`), plus `#UseStdLib` resource `LIB\*.AHK` auto-include, `#Include <lib:...>`, `Lib.lnk` and `/Execute` |
| Compression | Zip family (14), `SevenZip` | Zip family (13), `SevenZip` | the Zip family and `SevenZip` under both gates (H6): the plain container of the fork and the compressed one around it |
| Encryption / persistence | `CryptAES`, `ObjDump`, `ObjLoad` | the same | `CryptAES` under both gates (H6): the AES of the CryptoAPI of the machine; `ObjDump` and `ObjLoad` under both gates (H6): the plain container of the fork and the compressed one around it, with the hash of `shlwapi` and the cipher of the machine |
| Process from memory | `BinRun`, `DynaRun`, `CreateScript` | the same | all three carried under both gates (H5 + H7/E0): `CreateScript` reads a script and its includes between labels or a function body; `BinRun` accepts a `Buffer`, memory address or file path in both `h1` and `h2` and runs via `Processes::run_binary`; `DynaRun` launches a child runner over `Processes::launch_with_stdin` |
| Utility functions | ~30 | ~35 (adds `Cast`, `Swap`, `Between`, `StrBuf`, `JSON`, `GetProcessParameter`, `WinGetPIDList`) | the 17 pure names (`ToChar` … `MAKELCID`), `BinToHex`, `HexToBin`, `IsBOM`, `ObjByRef`, `FileReplace`, `DirGetParent`, `ErrorMessage` and `GetEnv` under both gates; `Between`, `Cast`, `Swap`, `StrBuf`, `GetProcessParameter`, `WinGetPIDList` and `JSON` under the h2; `StrPutVar` under the h1 |
| Object features | — | `DefineDefault`, `UMap`/`UArray`/`UObject`, `Map(obj)`, `#MapCaseSense` | the whole of the page (h2): `DefineDefault` + the three `#DefineDefault…Value` + `#MapCaseSense` + `Map(obj)` + `UMap`/`UArray`/`UObject` |
| Syntax mechanisms | `Send {N}`, `ahk_parent`, `&"String"`, `#NoEnv` default | `Send {N}`, `ahk_parent`, `macro`, InputHook `A`, ComValue truthiness, hotstring end char | all carried: `Send {N}` (both, including `PlayStep::Pause` batching in `SendPlay`), `ahk_parent` (both), `&"String"` + `&var` on `Buffer` + command-comma forms (h1), `macro` + `InputHook("A")` + `ComValue` truthiness + hotstring end-char separate send (h2) |
| GUI | auto-position `AX`/`AW`…, `Scroll`/`VScroll`/`HScroll` | the same | carried under both gates: `Scroll`/`VScroll`/`HScroll` window & control options + `AX`..`AHR` auto-position / auto-size rules (`AutoPos`) |
| Directives | 4 | 12 | `#TargetWindowError` and `#TargetControlError` (load-time), `#UseStdLib`, `#CriticalObjectSleepTime` and `#CriticalObjectTimeOut` under the h2; `#WindowClassMain` and `#WindowClassGui` under both gates; `#WarnContinuableException` and the `#NoEnv` default under the h1; `#DllImport` with the native calls (H4) and `#DefineDefaultObjectValue` with the object features |
| Built-in variables | 10 | 12 | `Null`, `A_AhkDir`, `A_DllPath`, `A_DllDir`, `A_IsDll`, `A_ModuleHandle`, `A_ScriptStruct`, `A_GlobalStruct` under both gates; `A_IsMini` and `A_MemoryModule` under the h1; `A_MainThreadID`, `A_ThreadID`, `A_ArgsMap`, `A_ZipCompressionLevel` and `JSON` under the h2 |
| v1 commands in the v2 | — | `Progress`, `SplashImage`, `SplashTextOn/Off`, `EnvUpdate` | `EnvUpdate`, `Progress`, `SplashTextOn` and `SplashTextOff` under the h2; `SplashImage` under both gates (the command under the h1, matching headless v2-H refusal under the h2) |

### The names both forks add

**Directives.** `#DllImport`, `#WindowClassMain`, `#WindowClassGui`.

**Threads and sharing.** `CriticalObject`, `CriticalSection`,
`ObjShare`, `Alias`, `GetVar`, `CreateScript`, `DynaRun`, `BinRun`.
With them the script calls `EnterCriticalSection`,
`LeaveCriticalSection`, `TryEnterCriticalSection` (WinApi names the
fork makes reachable as built-ins).

**Exported control, callable as functions of the script.** `addScript`,
`ahkExec`, `ahkassign`, `ahkgetvar`, `ahkFunction`, `ahkPostFunction`,
`ahkLabel`, `ahkPause`, `ahkFindFunc`, `ahkFindLabel`, `ahkExecuteLine`
(the v1 adds `addFile`, `ahkdll`, `ahktextdll`, `ahkReady`, `ahkReload`,
`ahkTerminate` to the same list; in the v2 those six live on the thread
object and the dll).

**Structures and native calls.** `Struct`, `sizeof`, `DynaCall`,
`WinApi`, `MCodeH`, `ComObjDll`, `FindFunc`, `FindLabel`.

**MemoryModule.** `MemoryLoadLibrary`, `MemoryGetProcAddress`,
`MemoryFreeLibrary`, `MemoryFindResource`, `MemorySizeOfResource`,
`MemoryLoadResource`, `MemoryLoadString` (the v1 adds
`ResourceLoadLibrary`).

**Resources.** `ResGet`, `ResExist`, `ResPut`, `ResPutFile`,
`ResDelete`, `ResDllCreate`.

**Compression.** `ZipCreateFile`, `ZipAddFile`, `ZipAddFolder`,
`ZipCloseFile`, `ZipCreateBuffer`, `ZipAddBuffer`, `ZipCloseBuffer`,
`UnZip`, `UnZipBuffer`, `ZipInfo`, `ZipOptions`, `ZipRawMemory`,
`UnZipRawMemory`, `SevenZip` (the v1 adds `ZipCompressionLevel()`; the
v2 carries the level as `A_ZipCompressionLevel`).

**Encryption and persistence.** `CryptAES` (carried under both gates),
`ObjDump`, `ObjLoad` (carried under both gates: the plain container of
the fork and the compressed one).

**Utility.** `BinToHex`, `HexToBin`, `ToChar`, `ToUChar`, `ToShort`,
`ToUShort`, `ToInt`, `ToUInt`, `HIBYTE`, `LOBYTE`, `HIWORD`, `LOWORD`,
`MAKEWORD`, `MAKELONG`, `MAKEWPARAM`, `MAKELPARAM`, `MAKELRESULT`,
`MAKELANGID`, `MAKELCID`, `ObjByRef`, `FileReplace`, `IsBOM`,
`DirGetParent`, `ErrorMessage`, `GetEnv`.

**Syntax.** `Send 123{100}456` — a number in braces sleeps that many
milliseconds mid-send; `ahk_parent <id>` in a WinTitle — identifies a
window by its parent, in every `Win…` and `Control…` function.

**GUI.** Auto-position and auto-size of controls on resize: `AX`, `AY`,
`AW`, `AH`, `AXP`, `AYP`, `AXA`, `AYA`, `AWA`, `AHA`, `AXR`, `AYR`,
`AXR`, `AWR`, `AYR`, `AHR` — each with an optional decimal or fraction
(`ax1/2`), negative allowed, default 1, relative to the initial
`Gui Show` size, never shrinking below the initial control size; and
the `Scroll`, `VScroll`, `HScroll` window options.

**Variables.** `Null`/`NULL` (0, like `False`), `A_AhkDir`, `A_DllPath`,
`A_DllDir`, `A_IsDll`, `A_ModuleHandle`, `A_ScriptStruct`,
`A_GlobalStruct`.

### What only the v1-H adds

| Name | What it does |
|---|---|
| `AhkThread(Script, Params, Title, IsFile)` | a new script thread in a loaded `AutoHotkey.dll`; returns the control object. The library declares **four** parameters, so the five of the help page are refused at the load, and the third place is the **title** |
| `AhkExported()` | the control object of the main exe, same methods |
| `ahkthread_free(obj)` | frees the thread's module (library function) |
| `ResourceLoadLibrary()` | loads a dll from a resource of the current exe |
| `ZipCompressionLevel()` | the zip level as a function |
| `StrPutVar()` | puts an encoded string into a variable (the v2 answers this with `StrBuf`) |
| `#WarnContinuableException` | warns on a continuable exception instead of dying |
| `#NoEnv` **default** | environment variables are not script variables unless `EnvGet`/`GetEnv` |
| `&"String"` | the address operator on a quoted literal: `StrGet(&"Text")` |
| `ListVars` | static variables shown separately from locals |
| `A_IsMini`, `A_MemoryModule` | the Mini dll flag; the MemoryModule handle |
| `AutoHotkeyMini.dll` | the lightweight build: no hotkeys, hooks, Gui, menus, InputHook; `A_IsMini` = 1 |
| `/Execute` (`/E`) | a compiled exe/dll runs an external script instead of the compiled one |
| `Lib.lnk` | auto-include folder the shortcut points at |
| Resource LIB + compressed resources | library functions in resources (`LIB\NAME.AHK`), zip-raw-compressed/encrypted resources decompressed on load |
| `AhkIsUnicode` export | 1 in the Unicode builds |

### What only the v2-H adds

| Name | What it does |
|---|---|
| `NewThread(Script, Params, Title, Wait, Library)` | a real thread **in the current process**, no dll; the control object with the `ahk…` methods; `Library` switches to a dll thread. The `Wait` **prepends one line** to the script of the thread (`SetEvent` of the handle), so a script that starts with directives does not load in the thread, and with the default `Wait` the caller waits for ever |
| `ThreadObj(Script, Params, Title)` | the same thread with property syntax: `thread.var`, `thread.var := v`, `.Call`, `.PostCall`, `.FuncPtr`, `.LabelPtr`, `.Exec`, `.AddScript`, `.ExitApp`. It **prepends three lines** to the script of the thread, and the thread answers `A_ParentThread` as a **ComObject** in the fork; the tree answers the proxy of the decision D6, and the type of the object is not a `ComObject` |
| `JSON` class | `JSON.Parse(str)` → Map/Array; `JSON.Stringify(obj)` for any `__Enum` object |
| `Cast(Type, Value, NewType)` | reinterpret between `UInt/Int/Int64/Short/UShort/Char/UChar/Double/Float/Ptr/UPtr` |
| `Swap(Var1, Var2)` | swaps two normal variables (built-ins and aliases refused) |
| `Between(Var, Lo, Hi)` | inclusive numeric or alphabetic range test |
| `macro name(...)` | a definition that runs in the **caller's scope**; parameters stay local and a write reaches the caller's variable, a read inside an expression answers the **global** of the name (the empty text for a name the macro writes), a `return name` alone answers the caller's variable; no globals/statics |
| `StrBuf(String, Encoding)` | a Buffer with the string encoded (default UTF-8) |
| `Object.DefineDefault([Value])` | the answer for a missing key/property instead of an error |
| `UMap()`, `UArray()`, `UObject()` | insertion-ordered (unsorted) collections |
| `Map(obj)` | a Map initialized from an Object/Map/Array |
| `#MapCaseSense On\|Off\|Locale` | the default case sensitivity of Map |
| `#DefineDefaultObjectValue` / `…ArrayValue` / `…MapValue` | the script-wide default value |
| `#TargetWindowError`, `#TargetControlError` | missing window/control does not throw (default Off) |
| `#UseStdLib` | auto-load a library function on an unset name: UserLib → resource LIB → WinApi |
| `#CriticalObjectSleepTime`, `#CriticalObjectTimeOut` | the spin sleep and the timeout of CriticalObject access |
| `GetProcessParameter(PID, 0\|1)` | the command line or the working directory of a process |
| `WinGetPIDList(WinTitle, …)` | Array of PIDs of matching windows; `[criteria, true]` includes hidden |
| `OnMessage(Msg, HWND, Fn, MaxThreads)` | per-HWND monitoring; omitting Fn with MaxThreads 0 deletes all for the pair |
| `Progress`, `SplashImage`, `SplashTextOn/Off`, `EnvUpdate` | the v1 commands, carried into the v2-H |
| `A_ArgsMap` | the parameters as a Map (`param1:param2`), beside `A_Args` the Array |
| `A_MainThreadID`, `A_ThreadID` | the thread ids |
| `A_ZipCompressionLevel` | the zip level, 0–9 |
| ComValue truthiness | `VT_BOOL`/`VT_EMPTY`/`VT_NULL` answer false in `if`/ternary (upstream: all true) |
| InputHook option `A` | append to the previous input / `.Input` text instead of discarding |
| Hotstring end char | the ending character is sent so other threads see it; hotstrings can chain |
| `#include <lib:url>` | dynamic include through a library function (e.g. `urldownloadtovar:http://…`) |
| `DoubleToString`/`StringToDouble` | the internal double conversion library (thqby) |

### The export model

Measured on the PE export directories of the `x64w` binaries
(the v1 exports every name in four further casings beside the name itself --
five names for the short functions and nine for the long ones, all at the
same address; the canonical set is listed). The section H8 below has the
tables in full, with the ordinals:

| | v1-H dll | v1-H exe | v2-H dll | v2-H exe |
|---|---|---|---|---|
| start | `ahkdll`, `ahktextdll` | — | `NewThread` | `NewThread` |
| lifecycle | `ahkReady`, `ahkReload`, `ahkTerminate` | — | `ahkReady` | `ahkReady` |
| code | `addFile`, `addScript`, `ahkExec`, `ahkExecuteLine` | the same | `addScript`, `ahkExec`, `ahkExecuteLine` | the same |
| variables | `ahkassign`, `ahkgetvar` | the same | the same | the same |
| calls | `ahkFunction`, `ahkPostFunction`, `ahkLabel`, `ahkPause` | the same | the same | the same |
| lookup | `ahkFindFunc`, `ahkFindLabel` | the same | the same | the same |
| identity | `AhkIsUnicode` | `ahkIsUnicode` (nine casings) | `g_FirstThreadID`, `g_ThreadExitApp` (data) | the same |
| COM | `DllRegisterServer`, `DllUnregisterServer`, `DllGetClassObject`, `DllCanUnloadNow` | — | — | — |
| hooks | `MinHookEnable`, `MinHookDisable` | the same | the same | the same |

The **v1 model is one script per loaded dll instance**; the **v2 model
is one process, many threads, addressed by ThreadID** (the last
parameter of every export). The COM interfaces:

| Fork | ProgID | GUID |
|---|---|---|
| v1 | `AutoHotkey.Script` (last registered) | `{C00BCC8C-5A04-4392-870F-20AAE1B926B2}` |
| v1 | `AutoHotkey.Script.UNICODE` (32-bit) | `{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}` |
| v1 | `AutoHotkey.Script.ANSI` (32-bit) | `{974318D9-A5B2-4FE5-8AC4-33A0C9EBB8B5}` |
| v1 | `AutoHotkey.Script.X64` | `{38D00012-DC83-4E17-9BAD-D9DD97902580}` |
| v2 | `AutoHotkey2.Application` | `{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}` |

---

## What the tree already has to build on

| Seam | Where | What it gives the plan |
|---|---|---|
| the dialect trait + the extension mechanism | `crates/ahk/src/dialect.rs` (`the_extension_rows`, `the_builtin_of_the_extension`, `carries_the_variable_of_the_extension`, `carries_the_class_of_the_extension`), `extensions.rs` | the `ks` pattern: a gated table of names beside a pure base dialect — the H names ride the same mechanism |
| the worker threads | `desktop/mod.rs` (`create_worker_thread`, `worker_thread_state`, `worker_thread_list`, `ThreadValue`, `share_the_globals`), `classes/realthread.rs` | real OS threads that re-parse a source and run it; H5 extends them from *a function* to *a whole script* |
| the native marshalling | `dll.rs` (`NativeType`), `Native` trait (`call_native`, `call_native_at`, `load_library`, `create_callback`) | `DynaCall`, `#DllImport`, `WinApi`, `MCodeH` are bindings over this, not a second FFI |
| the buffer mirrors | `memory.rs` | stable `Ptr` blocks the machine reads and writes — the memory `Struct` lays out over |
| the v2.1 struct classes | `structs.rs` | the alignment rules and the numeric types; the H `Struct` is a *definition-string* mechanism and stays a module of its own beside it |
| the variable references | `classes/varref.rs`, the `&var` of the runtime | `Alias`, `GetVar`, `ObjByRef` are reference plumbing over this |
| the process pipes | `Processes::run_with_stdin`, `launch_with_stdin` | `DynaRun` is a launch with the script on the pipe |
| the surface contracts | `crates/ahk/reference/*.surface.tsv`, `surface.rs`, the parity test, `scripts/check-surface-docs.py` | the H contract is one more TSV and the same test |
| the differential harness | `scripts/differential.py` (engines `real`, `keysharp`, `rust`) | two more engines: `h1`, `h2`, pointed at the release binaries |
| the GUI backend | `gui_option`, `gui_control_pos`, `gui_size` and the resize path | the auto-position options are option parsing + a resize rule, not a new backend |

**The constraint that shapes the plan:** the language crate has **zero
dependencies** and builds without `std` (`thumbv7em-none-eabihf`). The
zip/AES/7z codecs and the PE loader cannot ride a crate from crates.io
without a decision (D3); the machine-shaped names answer with the
reason off-Windows, the way the rest of the tree does.

## The guardrails

1. **Clean-room.** GPL-2.0 behaviour is ported from the CHM and from
   measurement on the binaries; no code of the fork, of MemoryModule
   (MPL-2.0) or of 7-Zip (LGPL) enters the tree. The lib scripts of the
   releases (`lib/WinApiDef.ahk`, …) are *data to measure*, not code to
   copy: the WinApi signature table is re-derived and written original.
2. **The base dialects stay pure.** The surfaces of `v2`, `v1`, `v2.1`,
   `ks`, `ks20` do not move by one name. The H names live behind the H
   gates only (the guardrail 2 of the KeySharp audit, applied again).
3. **`no_std` keeps building.** Every phase ends with
   `cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf`.
   A name that needs the machine refuses with the reason on a host that
   cannot answer it; it never answers `false`.
4. **No raw internal pointers.** `GetVar`, `FindFunc`, `FindLabel`,
   `A_ScriptStruct`, `A_GlobalStruct` answer opaque handles of this
   tree, not addresses of Rust structures (D2). A script of the fork
   that dereferences them with `Struct` is told the reason.
5. **The report stays a contract.** What a thread writes appears in the
   report the way D4 decides; no phase changes the shape silently.

## The gate

Two new dialects, beside the five that exist:

```sh
ahk --dialect=h1    # the v1.1.37.02 + the additions of the v1-H
ahk --dialect=h2    # the v2.0.34   + the additions of the v2-H
```

- `h1` is the `V1` dialect with the H flag; `h2` is the `V2` struct with
  the H flag — the same shape as `ks`/`ks20` (`dialect.rs`).
- `#Requires`: `h1` answers to the name `v1` and the version 1.1.37.02;
  `h2` to `v2` and 2.0.34. The H scripts carry no distinct requirement
  line (measured on the CHM examples); the gate is the flag, as with
  `ks`.
- **The base gap of the v2-H is recorded, not hidden:** the fork's v2
  is a 2.0-beta base, the tree's v2 is 2.0.34. The tree carries the H
  *additions* on top of its own 2.0.34; where the beta base answers
  differently, the differential harness names it and
  `egm-review/reports/` keeps the quirk (D5).
- The runner's help and the refusal of an unknown dialect name list
  `h1` and `h2` (`ahk-cli/src/main.rs`, `the_dialect`).

## The contract and the instruments

- **`crates/ahk/reference/ahk-h.surface.tsv`** — one row per name of
  this document: `name`, `kind` (command/function/variable/method/
  class/directive), `class`, `dialect` (`h1`, `h2`, `both`). Written by
  **`scripts/measure-ahk-h.py`**, which reads the extracted CHM pages
  and the export tables, so the contract is generated from the release
  and not typed by hand. The `HASH` files pin the releases it reads.
- **The parity test** asks the tree about every row, the way the ks
  table is asked: at H0 every name is *pending*; a phase moves its
  names to *carried* (a value, or the reason of the machine); a name
  that stops being answered fails the build of a test.
- **`scripts/probe-ahk-h.py`** — the per-phase probe, the shape of
  `probe-v2.1.py`: small scripts, the answer of the binary beside the
  answer of the tree, the date.
- **`scripts/differential.py`** gains the engines `h1` and `h2`
  (`AHK_H1` / `AHK_H2`, defaulting at the `x64w/AutoHotkey.exe` of the
  two release directories), cases under `scripts/differential/cases-h/`.
  The v1-H cases run on the v1 base the tree already matches; the v2-H
  cases carry the beta-base caveat of D5.
- **`scripts/check-surface-docs.py`** counts the H surface into the
  documents it checks.

---

## The phases

The detailed design, measurements and completion record for every phase (H0–H8) live in [dialects/h-phases.md](h-phases.md):

- [H0 — the gate, the contract, the harness](h-phases.md#h0--the-gate-the-contract-the-harness)
- [H1 — the pure names (~45, both dialects)](h-phases.md#h1--the-pure-names-45-both-dialects)
- [H2 — the mechanisms of the objects, the syntax and the GUI](h-phases.md#h2--the-mechanisms-of-the-objects-the-syntax-and-the-gui)
- [H3 — `Struct`, `sizeof`, and the handles](h-phases.md#h3--struct-sizeof-and-the-handles)
- [H4 — the native-call family](h-phases.md#h4--the-native-call-family)
- [H5 — the threads](h-phases.md#h5--the-threads)
- [H6 — the archives and the crypto](h-phases.md#h6--the-archives-and-the-crypto)
- [H7 — the memory module, the resources, the process from memory](h-phases.md#h7--the-memory-module-the-resources-the-process-from-memory)
- [H8 — the embedding (the go-ahead is given; this is round one: the measurement and the contract)](h-phases.md#h8--the-embedding-the-go-ahead-is-given-this-is-round-one-the-measurement-and-the-contract)

## The decisions that are not the writer's

| | The question | The proposal |
|---|---|---|
| **D1** | Does the tree want the embedding (H8) at all, or is the interpreter + the in-script thread surface the whole goal? | H0–H7 first; H8 only on an explicit go-ahead |
| **D2** | The pointer names (`GetVar`, `FindFunc`, `FindLabel`, `A_ScriptStruct`, `A_GlobalStruct`): opaque handles of this tree, or refused with the reason? | **decided: opaque handles** — `Alias`/`ahkgetvar`/`Struct` consume them; raw dereference refuses. `A_ScriptStruct` and `A_GlobalStruct` answer the handle of the script and of its globals |
| **D3** | The codecs (deflate, AES, LZMA): in-tree `alloc`-only implementations, feature-gated `no_std` crates, or refused-with-reason? | in-tree deflate + AES for H6 (they are small and the crate stays dependency-free); SevenZip refused until a binding is decided |
| **D4** | The report of a run with threads: whose steps, whose `output`, whose `variables`? | the main thread's report, plus a `threads` array (id, title, alive, output, error) — a contract change, written into `runner-and-report.md` before H5 lands |
| **D5** | The v2-H beta base against the tree's 2.0.34: carry the additions on 2.0.34 and record the beta quirks, or target the beta exactly? | additions on 2.0.34; every measured difference kept in `egm-review/reports/` |
| **D6** | `ObjShare`: COM `LresultFromObject`/`ObjectFromLresult` on Windows only, or a marshalled proxy over the worker queue on every host? | the proxy everywhere (portable, no COM dependency); the Windows COM path only if a script measures a difference. **Carried**: the thread it waited for exists (`AhkThread` under the h1 and `NewThread` under the h2 are values), and the answer that came back when it was put to the owner (by timeout, and the owner may change it) was to wait for a thread of a script |

## What stays out

- **The code of the forks** (GPL-2.0), of MemoryModule (MPL-2.0) and
  of 7-Zip (LGPL) — behaviour only, clean-room.
  
- **The ANSI builds** (`Win32a`): the tree is Unicode; `AhkIsUnicode`
  answers 1 and the `.ANSI` COM GUID is not registered.
  
- **The raw internals**: the `_AHKVar`/`_AHKFunc`/`_AHKLine` structure
  definitions of the CHM examples describe the fork's C++ memory; the
  tree's handles are its own (D2), and the examples that read
  `mCharContents` out of a `GetVar` pointer are answered with the
  reason, not with a crash.
  
- **The Win32a/Win32w floors of the releases**: the tree carries its
  own legacy floors ([windows-legacy.md](../windows-legacy.md)); the H
  names ride them or refuse, they do not add a third floor.
