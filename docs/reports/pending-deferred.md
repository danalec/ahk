# Pending work: deferred items and closed-bucket details (§3)

> ← [Pending work dashboard](../pending.md)

## 3. What is deferred

### 3.1 The AHK_H dialect

**Closed.** All nine phases **H0–H8** are carried across both `--dialect=h1`
and `--dialect=h2` (**0 pending** across the 231 contract rows: 197 values, 30
exported by the binary, 4 that are no names of the fork), plus the `ahk-dll`
embedding crate (`v1` default, `v2-shape`, and `mini` builds). The only items
left out are by deliberate clean-room / architectural rule: `MinHookEnable` /
`MinHookDisable` (LGPL/clean-room process patching), raw C++ internal pointers
in `ahkFindFunc` / `ahkFindLabel` / `ahkgetvar(..., getVar)` (replaced by
opaque handles per decision D2), and the ANSI COM class `AutoHotkey.Script.ANSI`
(the tree is Unicode only).

| The pendency | Where | The size | The state |
|---|---|---|---|
| **AHK_H** (`--dialect=h1` / `h2`): gate, pure names, objects, `Struct`, `DynaCall`/`#DllImport`/`WinApi`, threads, archives/crypto, MemoryModule, resources, E0 process-from-memory, `#UseStdLib`/LIB, GUI options, `ahk-dll` COM/ordinals/Mini | [`docs/dialects/ahk-h-dialect.md`](../dialects/ahk-h-dialect.md) | phases **H0–H8** | **closed** — H0–H8 carried (0 pending across the 231 contract rows of `h1`/`h2`); thirty-one H test suites in `crates/ahk/tests/` + seven in `crates/ahk-dll/tests/` |

**Contract and test coverage.** The two gates `--dialect=h1` and `--dialect=h2`
are carried, the contract
[`crates/ahk/reference/ahk-h.surface.tsv`](../../crates/ahk/reference/ahk-h.surface.tsv)
is generated from the two releases by `scripts/measure-ahk-h.py` (`--check`
is green; **137 rows**, 94 of both forks and 43 of one of them), the gates
see **584** names under the h1 (563 values, 18 exported, 3 that are no names of the fork, 0 pending) and **964** under
the h2 (951 values, 12 exported, 1 that is no name of the fork, 0 pending) — of the 231 rows of the contract across
the two gates, 197 answer a value, 30 are exported by the binary, 4 are no names of the fork and **0 are pending** —, nineteen modules live in
`crates/ahk/src/h/`, thirty-one H test suites (`h_*.rs`, `h1h2_*.rs`, `h2_*.rs`, `h4_*.rs`, `h_complete.rs`) pin the language crate, and seven suites in `crates/ahk-dll/tests/` pin the embedding crate across `default`, `v2-shape`, and `mini` features.

**The authority is the binary.** The releases of both forks
(`../ahkdll-v1-release`, `../ahkdll-v2-release`) run on this host, and the
official `AutoHotkeyU64.exe` of v1.1.37.02 as well: every "measured" below
is an answer of one of them. A refusal outside a `try` opens the dialog of
the error in the fork — which a harness that waits for the exit reads as a
hang —, and inside a `try` it is thrown; `/ErrorStdOut` moves only the
errors of the load.

**What is carried, by phase.** The measurements are pinned by the tests
named in each line.

- **H0** — the two gates, the contract and the parity test
  (`crates/ahk/tests/h_surface.rs`).
- **H1** — all pure names and built-in variables of the contract: the 17 pure
  names of both gates (`ToChar` … `MAKELCID`), `DirGetParent`, `GetEnv`,
  `ErrorMessage`, `FileReplace`, `ObjByRef`, `Null`, `A_DllPath`, `A_AhkDir`,
  `A_IsDll`, `A_DllDir`, `A_ScriptStruct`, `A_GlobalStruct`, `BinToHex`,
  `HexToBin`, `IsBOM`, and the HWND form of `OnMessage` under both gates;
  under the h2 alone `Between`, `Cast`, `Swap`, `StrBuf`, `JSON`,
  `GetProcessParameter`, `WinGetPIDList`, `A_MainThreadID`, `A_ThreadID` and
  `A_ArgsMap`; under the h1 alone `StrPutVar`, `SplashImage` (command form)
  and `#WarnContinuableException`; `SplashTextOff` under both gates. Pinned by
  `h_names.rs`, `h1h2_names.rs`, `h_splash_image.rs`, `h_on_message.rs` and
  `h_complete.rs`. Both the function form and the `h1` command-comma forms
  (`Alias refvar, var`, `ToInt var`, etc.) are carried.
- **H2** — `EnvUpdate`, `Progress` and `SplashTextOn` under the h2;
  `#WindowClassMain` and `#WindowClassGui` under both gates; the two
  directives of the targets under the h2, `#TargetWindowError` and
  `#TargetControlError`, applied at load time (`h_target_error.rs`);
  `#UseStdLib` with runtime resource `LIB\<NAME>.AHK` auto-include;
  `#Include <lib:...>` and `Lib.lnk` resolution (`crates/ahk-cli/src/includes.rs`);
  the page `Object features` under the h2 (`#DefineDefaultObjectValue` /
  `DefineDefault`, `#MapCaseSense`, `Map(obj)`, `UMap`, `UArray`, `UObject`);
  the `macro` keyword (`h_macro.rs`, `h2_macro_reads.rs`); `ahk_parent` under
  both gates (`h1h2_rest.rs`); `Send {N}` including batched
  `PlayStep::Pause(u64)` inside `SendPlay` (`h_send_sleep.rs`); `&"String"`
  under the h1 (`h_address_of_a_text.rs`); `ComValue` truthiness under `h2`
  (`VT_EMPTY`/`VT_NULL`/`VT_BOOL` false in conditions/ternary); `InputHook("A")`
  append option under `h2`; hotstring ending-character separate send at
  send level >= 1 under `h2`; GUI `Scroll`/`VScroll`/`HScroll` window and
  control options plus `AX`..`AHR` auto-position / auto-size rules
  (`crates/ahk/src/desktop/mod.rs::AutoPos`, pinned by `h_complete.rs`).
- **H3** — the engine of `Struct`, `sizeof` and the handles `Alias`,
  `GetVar`, `FindFunc` and `FindLabel`, under both gates (`h_struct.rs`,
  41 tests, and the unit tests of the modules). Reviewed against the code
  of the fork and corrected in twelve places.
- **H4** — `DynaCall`, `MCodeH`, `#DllImport` and `ComObjDll`, under both
  gates (`crates/ahk/tests/h_native.rs`, `h4_rest.rs`, `h4_runtime.rs`, and
  `crates/ahk-cli/tests/h_native.rs` against the machine). The letters of a
  definition follow the code of the fork, which has two mini-languages —
  the definition of a `DynaCall` and the letters of a row of the `WinApi`,
  whose table is generated from the two CHM pages (**7173 rows in 27
  libraries**) by `scripts/gen-winapi-table.py`. Creation-time target
  checking, `DynaCall.base` under both gates, and `Array` (`Invalid index.`)
  / `Map` (`Key not found.`) definition errors under the h2 are carried.
  The name of a method is the type of the answer under the h1 and the first
  argument under the h2; a parameter that writes a variable is written
  through the call of the value, the method, the bound method and the index,
  and under the h2 into the argument that comes after its place; the
  arguments that follow the name of `ObjBindMethod` are bound; `MCodeH`
  answers one object for one code; `ComObjDll` asks for the interface only
  when the third parameter is neither omitted nor empty; the parenthesis
  after a value in the v1 is the implicit concatenation, and after an index
  the call of the method whose name is the key. The refusals of a definition
  follow the fork: the empty text and `-2` outside a `try` and the exception
  inside one under the h1 (whose `What` is `DynaCall` and whose `Extra` is
  empty), and thrown at the creation under the h2 with `Invalid return type.`
  for a type of the answer that is no type, `Invalid arg type.` for the
  parameters, and `DynaCall` for both the `What` and the `Extra`.
- **H5** — worker threads (`AhkThread` under the h1, `NewThread` and
  `ThreadObj` under the h2), the control object (`AhkExported()` and
  `NewThread` methods: `ahkFunction`, `ahkPostFunction`, `ahkgetvar`,
  `ahkassign`, `ahkLabel`, `ahkFindFunc`, `ahkFindLabel`, `addScript`,
  `ahkExec`, `ahkPause`, `ahkExecuteLine`), `CriticalSection` and
  `CriticalObject` (with `#CriticalObjectSleepTime` and
  `#CriticalObjectTimeOut` under the h2), `ObjShare` (marshalled proxy over
  the worker queue, decision D6), `CreateScript` under both gates, and the
  `threads` array of the runner report (decision D4). Pinned by
  `h_threads.rs`, `h_control.rs`, `h_critical_section.rs`,
  `h_critical_object.rs`, `h_d6.rs` and `h_create_script.rs`.
- **H6** — the archives under both gates (`SevenZip`, `UnZip`,
  `UnZipBuffer`, `UnZipRawMemory`, `ZipAddBuffer`, `ZipAddFile`,
  `ZipAddFolder`, `ZipCloseBuffer`, `ZipCloseFile`, `ZipCreateBuffer`,
  `ZipCreateFile`, `ZipInfo`, `ZipOptions`, `ZipRawMemory`, with
  `ZipCompressionLevel` under the h1 and `A_ZipCompressionLevel` under the
  h2), over the DEFLATE and the CRC-32 of the tree, interoperable with
  `zipfile` and `zlib`; plus `CryptAES`, `ObjDump` and `ObjLoad` (plain and
  compressed containers) under both gates (`h_crypt.rs`, `h_objdump.rs`),
  reviewed against the code of the fork and corrected. The variable that
  takes the bytes of an answer under the h1 shows the text of them: the
  decode of the buffer came before the bytes were written, and the variable
  showed nothing.
- **H7** — complete across all three parts under both gates: the resource API
  (`ResExist`, `ResGet`, `ResPut`, `ResPutFile`, `ResDelete`) with its
  variables (`A_ModuleHandle` under both gates, `A_IsMini` and
  `A_MemoryModule` under the h1); the clean-room PE loader for MemoryModule
  (`MemoryLoadLibrary`, `MemoryGetProcAddress`, `MemoryFreeLibrary`,
  `MemoryFindResource`, `MemorySizeOfResource`, `MemoryLoadResource`,
  `MemoryLoadString`, plus `ResourceLoadLibrary` under the h1); and phase E0
  of [`docs/design/ahk2exe-design.md`](../design/ahk2exe-design.md) (`ResDllCreate` via
  clean-room `no_std` PE32+ builder `crates/ahk/src/h/pe_write.rs`, `BinRun`
  accepting `Buffer`, script memory address, or file path in both `h1` and
  `h2` via `Processes::run_binary`, and `DynaRun` via
  `Processes::launch_with_stdin`), plus `&var` resolving to `Buffer.Ptr` on a
  variable holding a `Buffer`. Pinned by `h_resources.rs`, `h_memory.rs`,
  `h_run.rs`, `h_names.rs`, `h_surface.rs` and the Windows backend tests in
  `ahk-box`. The generator of the contract reads the variables of the v1 from
  the table of the `AutoHotkey_H` section of its page.
- **H8** — carried in `crates/ahk-dll`: the C ABI export tables of both forks
  (`v1` default shape, `v2-shape`, and `mini` feature setting `A_IsMini = 1`
  and omitting COM exports like `AutoHotkeyMini.dll`), clean-room in-process
  COM server (`DllCanUnloadNow`, `DllGetClassObject`, `DllRegisterServer`,
  `DllUnregisterServer`, `com_ahkReady`, `com_ahkTerminate`, `IClassFactory`
  and `IDispatch`/`ICOMServer` for all five Unicode CLSIDs), `v2-shape` data
  exports (`g_FirstThreadID`, `g_ThreadExitApp`), and ordinal-pinned `.def`
  generation (`crates/ahk-dll/build.rs`), pinned by `crates/ahk-dll/tests/`.

**Measured notes and architectural boundaries by phase.** Every row of the
`h1`/`h2` surface contract and every implementable item of H0–H8 is closed;
the notes below record pinned measurements and deliberate clean-room/D2
boundaries.

*H1 and H2 (closed; measured notes kept for reference)*

- `#UseStdLib` resource `LIB\<NAME>.AHK` auto-include, `#Include <lib:...>`,
  `Lib.lnk`, `/Execute`, GUI `Scroll`/`VScroll`/`HScroll` + `AX`..`AHR`
  auto-position rules, `InputHook("A")`, `ComValue` truthiness, hotstring
  end-char separate send, and `h1` command-comma forms (`Alias refvar, var`,
  `ToInt var`) are all carried (pinned by `crates/ahk/tests/h_complete.rs`
  and `crates/ahk-cli/src/includes.rs`);
- `A_MainThreadID`, `A_ThreadID`, `A_ArgsMap`, `A_ModuleHandle`,
  `A_GlobalStruct` and `A_ScriptStruct` (handles per D2), `SplashImage` /
  `SplashTextOff`, `SetNumScrollCapsLockState` / `#AllowSameLineComments`,
  load-time `#TargetWindowError` / `#TargetControlError`, `ahk_parent`, and
  batched `SendPlay` `PlayStep::Pause(u64)` are all carried;
- unmeasured minor edge choices of the tree (`ObjByRef` 8-variable limit,
  `FileReplace` returning error reason, `GetProcessParameter(pid, 1)` on
  Windows, `WinGetPIDList` array form on the box, posting `OnMessage` to a
  real script window) stay documented for reference.

*H3*

- a `Struct` over a raw address of the machine refuses with the reason, and
  nothing reads the structures of the fork;
- `A_ScriptStruct` and `A_GlobalStruct` are carried: the fork answers the
  address of its `g_script` and of `g`, and the tree answers the handle of
  the decision D2 -- an object of the class `Handle`, which the names that
  consume a handle ask for what it names; a `Struct` over one of them is told
  the reason;
- a bit field is refused on any type of pointer where the fork checks the
  literal `*` alone (the tree now takes the eight-byte structure the fork
  takes, and refuses what the fork refuses); `Struct("LPTSTR").Encoding()`
  answers −1 in **both** forks, and the tree now answers 0 for a definition
  that names a field and −1 for a bare type; the values of `base`, `__Class`
  and `Ptr` are the choices of the tree, and `__Class` of a `Struct` is
  `Struct` under the h2 and the empty text under the h1, as the forks answer.

*H4*

- `WinApi("Function", arguments…)` is not a form of the fork: its source
  has no built-in and no library function of that name, and the page
  documents the names of the table called directly, which the tree does;
- the text of the refusal of a method call whose name is not a key alone:
  the v1 refuses `x[y, z](prms)`, `[y, z](prms)` and `{…}(prms)` at the
  load with `Unsupported method call syntax.` and the text from the
  bracket to the end of the expression (`[1, 2](3) "`n"`); **carried**,
  including inside `if ([1, 2](3))`, `while ([1, 2](3)) {`, and forced
  command expressions `FileAppend, % [1, 2](3) + 1, *`
  (`crates/ahk/src/parser.rs`, `crates/ahk/tests/v1.rs`,
  `crates/ahk/tests/h_complete.rs`);
- a text in the place of a parameter that is a number under the h2: the
  v2-H passes the address of the text (`m["6"]` and `f("6", 7, 2)`), and
  the tree takes the number of the text the way the v2 `DllCall` does and
  refuses a text that is no number; under the h1 the keys of an index are
  read like the name of a method, and the tree does that;
- a numeric name of a method under the h1 is undefined in the fork (the
  token of the number carries no text): `f.6(7, 2)` answers `4294967295`
  and `f.0`, `f.9` and `f.10` hang;
- the `What` of the refusal of a name that is no type is `:=` in the v1-H
  when the call is the right side of an assignment (`x := b.Call(6, 7, 2)`
  and `x := g(f.NewText(6, 7, 2))`) and empty for a bare statement, for a
  `.=` and for the condition of an `if`; the tree answers the empty text
  in the four;
- `%c%(3)` in the v1 calls the value that the name holds — a function or a
  `DynaCall` — and the tree builds a name there;
- the refusals the fork does not make stay refusals: a place out of the
  range of the parameters, a place named twice, a place after the first
  that is not a number, and an array whose first item is not a text (the
  fork reads `mdyna_param[paramshift[i]]` without a check);
- measured on the binaries: creation-time target checking
  (`the_target_is_not_found` in `crates/ahk/src/h/native.rs`), `DynaCall`
  `.base` under both gates (`crates/ahk/src/runtime.rs`), `Array`
  (`Invalid index.`) / `Map` (`Key not found.`) definitions under `h2`
  (`crates/ahk/src/h.rs`, pinned by `h_run.rs`), quoted and unquoted
  `#DllImport` forms, `MCodeH(hex, definition)` with the definition that
  must be there (the h1 refuses the call at the load, the h2 throws at
  the creation), the case of the code keying the object per gate, the
  body placed the way the forks place it,
  and `IsFunc("MCodeH")` (`crates/ahk/tests/h_complete.rs`) are all carried.

*H6*

- `ObjDump` and `ObjLoad` are carried under both gates over the container of
  the fork: the plain container and the compressed one that goes around it.
  The compressed container is a head of twenty bytes -- the signature
  `0x04034b50`, the four bytes `HashData` of `shlwapi` gives for the bytes
  that are stored, the size of the body, the size of the plain bytes and the
  size of the ciphered body -- and a body that is a raw stream of deflate,
  or, with a password, the base64 of that stream and the NUL that ends it
  under `CryptAES` of the machine. Under the h1 every mode above 1 asks for
  it (the modes 1 and 3 ask for the capacity of the object and the address
  of its buffer, which the tree has not, and are refused; the password is
  ignored when the mode is 1 or below), and under the h2 any second
  parameter does, a number there being the text of the number. The second
  parameter of `ObjLoad` is the password whenever it is there and not
  empty, and not a size. A container whose hash, password or bytes are not
  the ones of the head answers the empty text under the h1 and raises
  `ObjLoad: Password mismatch.` under the h2; the fork of the h1 also writes
  that reason to the error stream and goes on, which the error model of the
  v1 of the tree does not carry, and the fork of the h2 corrupts its own
  heap on a wrong password and dies with "Out of memory." A desktop that
  cannot make the native call of `shlwapi` refuses with the reason of the
  machine, and so does one whose cipher cannot make a key; what a fork
  answers on a machine whose cipher is not there was not measured (the host
  of the measurement has the CryptoAPI). The fork keeps the integer keys of
  an object apart from the string keys that look like them -- `1` and `"1"`
  are two fields of the fork -- and the tree keeps one property for the
  two: the dump of the tree has one pair where the dump of the fork has two.
  The tree cannot tell the two apart, and it reads the value of the pair for
  the answer: the pair of a number is a pair of the integer section of the
  fork, and the pair of a text is a pair of the string section. The tree of
  the v1 holds the text of a number with a point in the property of an
  object and in the item of an array -- the format of the floats of the v1
  writes "3.500000" -- where the v1 holds the number itself: the dump of the
  tree writes that text where the dump of the fork writes "3.5". It is the
  divergence of the literal of the v1, and not of the dump.
- `CryptAES` is carried under both gates over the CryptoAPI of the machine,
  and the tree refuses where the binary writes memory that is not its own:
  a memory that cannot take the result (the fork writes past it), a
  decryption that leaves a size no memory holds under the h2 (the fork
  answers a `Buffer` that reads past its memory), the address form of the
  h2 without a password (the binary reads a parameter that is not there),
  a text whose memory is shorter than the size, and a password of more
  than 1024 units (the fork writes past its block). An address the tree
  cannot read is refused where the binary dies reading it ("Invalid memory
  read/write."). The flag of the h1 is
  read as the number a text holds, so the *literal* `"0"` decrypts where
  the fork encrypts: the tree hands the handler a value and cannot tell a
  literal from a variable. The box has no such cipher and refuses with its
  reason.

*H7*

- **carried in phase E0 of [docs/design/ahk2exe-design.md](../design/ahk2exe-design.md)**:
  `ResDllCreate`, `BinRun`, and `DynaRun` under both `h1` and `h2` (closing
  the last 4 pending rows of the contract and moving `DynaRun` from exported
  to value; pinned by `crates/ahk/tests/h_run.rs` and `h_surface.rs`).
  `ResDllCreate` emits a clean-room 1024-byte PE32+ resource-only DLL via
  `crates/ahk/src/h/pe_write.rs` (`no_std`, `alloc`-only) and returns `1` on
  success or `0` on failure. `BinRun` accepts a `Buffer`, script memory
  address, or file path under both `h1` and `h2` and stages the image to a
  temporary file executed via `Processes::run_binary` (rather than hollowing
  a process in memory; Unix desktops refuse Windows PE images cleanly).
  `DynaRun` launches a child runner via `Processes::launch_with_stdin`
  (passing `--dialect=h1` or `--dialect=h2` to `Machine::executable` when no
  custom `Exe` is given) and returns its PID;
- the memory module is carried (`MemoryLoadLibrary`,
  `MemoryGetProcAddress`, `MemoryFreeLibrary`, `MemoryFindResource`,
  `MemorySizeOfResource`, `MemoryLoadResource`, `MemoryLoadString` under
  both gates, `ResourceLoadLibrary` under the h1) over a loader of PE of
  the Windows backend, written from the format of the PE and not from the
  code of MemoryModule. It does not mark the manifest of the image and does
  not take the lock of the loader of the machine around the call of the
  entry point, the way the fork does, and the box refuses every name with
  its reason;
- the failure of the `ResGet` of the h2 for a resource that is not there is
  the one of a variable that has no value -- "This variable has not been
  assigned a value." -- and the tree carries the message and the class of
  it; the fork answers an empty `What`, `local data` for the `Extra` and
  the line of its library, where the failure of a built-in of the tree
  carries the name of the built-in, no `Extra` and the line of the call;
- a name or a kind that is a number out of the range of an identifier
  (below zero or above 65535) is refused by the tree: the fork hands the
  number to the machine as a pointer to a text, which reads a memory that
  is not there;
- the language of a resource that is a text which is no number is taken as
  the number at the front of the text, and zero when there is none: the
  `UShort` of the call of the fork was not measured;
- the `ResExist` of the h2 compares the path of the modules of the process
  with the `Executable` as the script wrote it, and the `ResGet` of the h2
  with the full path: the tree compares the full path under both gates,
  which answers the same in every case that was measured;
- `&var` on a variable holding a `Buffer` is **carried**:
  `the_variable_address` (`crates/ahk/src/runtime.rs`, pinned by
  `crates/ahk/tests/h_run.rs`) returns `Buffer.Ptr` and registers the buffer
  address so `NumGet`, `StrGet`, `ResPut`, `BinRun`, and archives read and
  write the buffer's real memory directly;
- `A_MemoryModule` answers 0 in the binary of the v2-H as well, and the
  CHM of the v2 does not document it: it is no row of the contract, and
  the tree does not carry it under the h2.

**H0–H8 are all carried**: H5 (threads, control object, critical section /
critical object, `CreateScript`, report `threads` array), H7 (resource API,
memory module, `#UseStdLib` resource `LIB\*.AHK`, E0 `ResDllCreate` / `BinRun`
/ `DynaRun`), and H8 (`ahk-dll` C ABI, COM server, `v2-shape` data exports,
`.def` ordinals, and `mini` build) are complete. Only architectural exclusions
(`MinHook`, raw C++ internal pointers per D2, and ANSI builds) stay out.
**H0 does not carry** the engine `h1` of `scripts/differential.py`, the cases
under `scripts/differential/cases-h/` and `scripts/probe-ahk-h.py`: the engine
`h2` is there now, because the cases of `cases/` are scripts of the v2 and the
v2-H is the release that can answer them, and an engine of the v1-H would
answer a load error for every one of them. The cases of the v1-H are the ones
of `pairs-check.py` and of `v1-probes.sh`, and they are what a `cases-h/` of
the harness would have to bring before the second engine means anything.

**The `What` of an `Error` / `Exception` at creation site is carried across
v1, v2, v2.1, and both H gates**: measured on the official v1.1.37.02, v1-H,
v2.0.34, v2-H, and v2.1-alpha.39, the `What` is the name of the place the
object is made in (`C.M` in v1, `C.Prototype.M` in v2, label name in a
subroutine, empty at top level; `crates/ahk/src/classes/error.rs` and
`crates/ahk/tests/v1_throw_what.rs`). What the v1 does not carry any more: the
`Line` and the `File` of the creation, `__Class` (the empty text in the
binaries, `Object` in the tree), and the `__Call` the binaries never make.

### 3.2 The two OS-level gaps of the KeySharp

**Closed.** The two facts of a process that is not a child of ours -- the
code of its exit and the moment of it -- answer with a value on both
hosts, and the object of the script is what keeps them. Measured on this
tree, on a process of each host that the runner did **not** start: on
Windows a `cmd /c ping -n 3 127.0.0.1 >nul & exit 7` started by the shell
of the host (pid 10852), whose `ScriptProcess` object made while it ran
answered `while=0`, then `1|7|20261204175211` on the first read and the
same on the second; on the box a `sh -c 'sleep 0.8; exit 7'` (pid 487572)
whose parent was kept alive for the length of the read answered
`1|7|20261204145536` on the first read and the same on the second. What an
object made **after** the process left answers depends on what the machine
still keeps: a process whose object is alive answers its code (`7` on
Windows) and the moment of the read; a pid the machine no longer knows
answers `HasExited` = 1, the code `unset` -- the value KeySharp reads for a
code the machine does not have -- and the moment of the read; on the box a
process its parent reaped before the read answers the empty text.

| The pendency | Where | The size | The state |
|---|---|---|---|
| the exit code and the exit time of an external process that is not a child of ours | [`docs/dialects/ahk-ks-dialect.md`](../dialects/ahk-ks-dialect.md) | 2 OS-level items | closed |

**What was not carried, and why it is now.** The two answers are
properties of the kernel of the host, and the object of a `ScriptProcess`
reads them through the handle of the process that it keeps from its
construction:

- **Windows.** `WaitForSingleObject` says whether the process has left,
  `GetExitCodeProcess` answers the code, and `GetProcessTimes` the moment
  of the machine. Measured on a process the runner did not start: the
  object made while it ran answers `ExitCode` = 7 and `ExitTime` =
  `20261204175211` on the first read and the same two values on the
  second, and the second read does not ask the machine
  (`crates/ahk/src/classes/scriptprocess.rs` keeps the answers once they
  are read).
- **Unix.** The handle is the pid: the field 52 of `/proc/<pid>/stat`
  carries the code while the process is a zombie and its parent has not
  reaped it, and the moment is the moment the tree saw the exit, which is
  the moment of the wait that KeySharp writes. Measured on the CachyOS box
  on a process the runner did not start, with its parent kept alive for
  the length of the read: `ExitCode` = 7 and `ExitTime` = `20261204145536`,
  on the first read and on the second.

**The field 52 is the wait status and not the code.** The first run on the
box answered **1792**, which is `7 << 8`: the kernel writes the status of
the wait there, and a normal exit is the code in the high byte. The tree
decodes it now (`the_exit_code_of`, `crates/ahk-box/src/desktop.rs`), and
a process that a signal killed answers `128 + the signal`, which is what
the shell of the box reports. The unit test pins 1792 → 7, 9 → 137 and
0 → 0.

The residue that is the kernel's and not the tree's: a Unix process whose
parent reaps it before anything of the tree looks at it leaves no code
anywhere. `Mail` was one of the items of this list and it is carried on
both Linux and Windows -- `sendmail -t` on the box, SMTP on Windows -- and
the name of it in the dialect of KeySharp is `Mail`, not `SendMail`.

### 3.3 The quotes of a title of the v1

**Closed.** The v1 reads a literal title in the legacy parameter of a
command of the windows as the text that the script wrote, quotes included:
measured on the binary of the v1.1.37.02
(`scripts/v1-probes/probe-winquote.ahk`), the
`WinGetTitle, out, "Untitled - Notepad"` answers the empty text and the
`WinGetTitle, out, Untitled - Notepad` answers `Untitled - Notepad`, and a
window whose title carries the quotes is found when the title is written
with them. The tree used to strip the quotes -- the one deliberate
divergence of the v1 -- and it reads the title the way the official does
now, in every command of the family (`WinGetTitle`, `WinGetClass`,
`WinGetText`, `WinGet`, `WinGetPos`, `IfWinExist`, `WinWait`, `GroupAdd`,
`WinMove`, `WinSet`, `WinClose`). The expression way -- `WinExist("title")`,
the `% "title"` and the `%name%` -- still reads the title the way the v2
does, and a title that comes from a variable is unaffected.

The cases that pin it are in `crates/ahk/tests/v1.rs`
(`the_title_of_a_window_that_is_named_with_the_quotes_is_empty`,
`a_title_that_carries_the_quotes_is_found_with_them`,
`the_text_of_a_window_that_is_named_with_the_quotes_is_empty`,
`the_title_of_a_window_that_is_named_without_the_quotes_is_the_title_of_it`
and `the_quotes_of_the_text_of_a_command_are_part_of_the_text`), and the
rule is the comment of the target of a window command in
`crates/ahk/src/v1/windows.rs`.

**Measured against the binary.** The probe was run on the official
v1.1.37.02 and on the tree of this round: the **30 answers are the same,
line by line** -- the `WinGetTitle` with the quoted title answers `empty`
and the bare one answers `the title`; a title that carries the quotes is
found when it is written the way it is, and the same window without the
quotes answers `empty`; the expression way, the forced expression and the
variable answer `the title`; the `WinGet Count`, the `WinGetPos`, the
`IfWinExist`, the `WinWait`, the groups, the `WinMove`, the `WinSet` and
the `WinClose` agree on every question. A title that comes from a variable
(`WinGetTitle, out, %title%`) is unaffected, and the divergence of the menu
of the v1 is closed too (all 23 probes of `scripts/v1-probes.sh` match
v1.1.37.02; see [`docs/v1-menu.md`](../dialects/v1-menu.md)).

### 3.4 The live macOS validation

**Out of the objective.** The owner excluded this pendency from the work of
closing the pendencies, and asked that the software be closed
on **Windows first, then Linux**. The row stays in the map as a pendency of
the hardware, and nothing in it is owed by the current work.

| The pendency | Where | The size | The state |
|---|---|---|---|
| a run on a physical macOS machine: the permissions of the Accessibility, the hotstrings and the `InputHook` of `CGEventTap`, and the helper `ahk-gui-mac.py` | [`docs/freebsd-macos-audit.md`](../freebsd-macos-audit.md) | one hardware run | open — **excluded from the objective** |

**Why it is deferred.** The macOS path is written and type-checked for the
two darwin targets, and it is clippy-clean, but **none of it was run**: the
lab has no Mac. The parts that a run would confirm are the ones that
depend on the machine and not on the code — a permission that the person
has to grant, and the behaviour of the compositor.

**And the code behind `#[cfg(target_os = "macos")]` was never linted under
the floor of 1.100.** The parts of `crates/ahk-box/src/macos/` that every
platform compiles are linted on Windows and on Linux (the let-chain of
`applescript.rs` and the `as_chunks` of `tools.rs` were corrected there);
the parts that only a Mac compiles are the ones no machine of the lab
reaches.

### 3.5 The optional COM of the ProgIDs of Windows

| The pendency | Where | The size | The state |
|---|---|---|---|
| the bridge of COM for the ProgIDs that only exist on Windows, on Linux | [`docs/design/desktop-backend.md`](../design/desktop-backend.md) | one helper path | **closed** |

**Closed.** A `ProgID` that only exists on Windows is made by the guest of
the box (the raven, or Wine) and the host asks it for its members by name:
`CoCreateInstance` inside `helper.exe`, and `IDispatch` for the member with
the arguments of the script. The name decides who answers it: the native
shim first, then the bus when the bus knows the name, and the guest only
for the names the bus does not have -- so an `org.freedesktop.*` never goes
to the guest, and a guest that refuses leaves the reason of the bus.

**Measured on the box.** `Paths::discover` looks for `helper.exe` beside the
binary (`helper/helper.exe` and `helper.exe`), in `helper/` of the manifest
directory of the build, and in `~/.local/share/ahk`. None of the three is
there on the box, and the probe run without `AHK_RAVEN_HELPER`, `AHK_RAVEN`
and `AHK_RAVEN_BACKEND` falls to the bus (`Call failed: The name is not
activatable`). The probes ran with
`AHK_RAVEN_HELPER=/home/danalec/helper-build/helper.exe` and
`AHK_RAVEN_BACKEND=wine`.

| The script does | The answer |
|---|---|
| `ComObject("Shell.Application")`, `shell.Namespace("C:\")` | `made: ComValue`, `Namespace: ComValue`, `Title:  (C:)`, `Items: 5` |
| `items.Item(0)` -- a member that is a property, called with a number | `Item(0): ComValue`, `Name: Program Files`, `IsFolder: 1` |
| `doc.async := 0` -- a property that is written | `async: 1`, then `async after: 0` |
| `re.Pattern := "a(b)"` -- a property that is written with a text | `Pattern: a(b)` |
| `doc.appendChild(node)` -- an object as an argument | `xml: <a/>` |
| `node.setAttribute("k", "v")` -- a call of two arguments | `xml after attribute: <a k="v"/>` |
| `first.SubMatches` -- a property that answers an object | a `ComValue` of the kind 9 |
| a member the object does not have | `the COM of the machine refused with the number -2147352570 (0x80020006).` -- the text the desktop of Windows gives |
| `ComObjConnect(shell, "probe")` | `the bridge of the guest does not carry the events of an object` |

**The defects the measurement found, and where they were.**

- **The `VARIANT` of the bridge was sixteen bytes, and the one of the
  machine is twenty-four.** A call of two arguments read its second argument
  out of the middle of the first one, and the answer of `Invoke` spilled
  eight bytes over what came after it. `helper.c` carries the place of the
  machine now, and a `_Static_assert` holds it. **The desktop of Windows
  carried the same defect**: `TheVariant` of
  `crates/ahk-box/src/windows/events.rs` was sixteen bytes too, and
  `dict.Add("one", 1)` answered `0x80020008` on the tree while the official
  added the item; both answer `Count: 1`, `Count after two: 2` and
  `Item: 2` now.
- **A read and a write dropped their arguments.** The member by default
  (`obj[key]`) is a read with an argument, and `obj[key] := value` is a
  write with two: every member carries the count and the pairs of its
  arguments, and the write of a single value keeps the shape it had before
  the count, so that a guest of an earlier build still takes it.
- **A call asked only `DISPATCH_METHOD`** where the desktop of Windows asks
  `DISPATCH_METHOD | DISPATCH_PROPERTYGET`, and the machine of Windows does
  the same for `obj.Member(x)`. That is parity and not a measured refusal:
  the one call that failed with the flag of the method alone was the `Item`
  of the `Scripting.Dictionary` of the guest, and its key was not there
  because the `Add` before it had failed on the `VARIANT` of sixteen bytes.
- **The empty name is the member by default.** The guest refuses it in
  `GetIDsOfNames`, and the bridge takes `DISPID_VALUE` for it.
- **An object as an argument was refused**, and travels as the id it has
  inside the guest now.
- **The failures carried a text of the bridge** instead of the number of
  the machine: the guest sends the number and the host turns it into the
  word that the desktop of Windows turns it into -- one table for the two,
  in `crates/ahk-box/src/com_reason.rs`.

**What is not carried, and what the measurements say about the rest.**

- **The events of an object of the guest** are not carried: the guest would
  have to advise a sink of its own and pump the messages of the apartment.
  The bridge asks the machine what the source of the events of the object
  is, and answers what the official answers for what it finds. Measured in
  the guest of the box (Wine 11.23) with a probe of the helper: five of the
  classes carry a container of connection points (`SAPI.SpVoice`,
  `MSXML2.DOMDocument`, `MSXML2.DOMDocument.6.0`, `ADODB.Connection` and
  `MSXML2.FreeThreadedDOMDocument`), none has a connection point of
  `IUnknown`, and the only implementation of the type of each one has the
  flags 0 -- no class of the guest names a source of events by default.
  `ComObjConnect` on the eight ProgIDs the guest makes answers `(0x80004002)
  No such interface supported`, the refusal the v2.0.34 gives on Windows for
  a class whose type names no default source (measured on the
  `WinHttp.WinHttpRequest.5.1`): that is the rule of Windows applied to a
  condition measured in the guest, and not a measurement against the
  official in the guest. A guest of an earlier build answers the sentence
  the bridge gave before, without a line that waits. An object that names a
  source is refused by the bridge, and the laboratory has none to measure
  the carrying of the events against.
- **The member by default is carried, and it was measured through a
  script.** The `Scripting.Dictionary` of a script goes to the native shim,
  and the class identifier of it (`{EE09B103-97E0-11CF-978F-00A02463E06F}`)
  goes to the guest: `dict["one"]` answers `1`, `dict["two"] := 2` answers
  `2` and the `Count` answers `2` after the write. The eleven other ProgIDs
  the guest of the box registers answer that the member by default is not
  there.
- **A kind the bridge does not read answers the number zero**, the way the
  desktop of Windows answers the kinds it does not read. The arrays are not
  one of them any more: the `Keys` and the `Items` of the dictionary answer
  a `ComObjArray` of the kind `8204` (`VT_ARRAY | VT_VARIANT`) with
  `MinIndex` 0, `MaxIndex` 1 and two values of an enumeration -- `one` and
  `two` in the `Keys`, `1` and `2` in the `Items` -- measured on the three
  paths: the desktop of Windows, the shim of the box, and the guest of the
  box through the bridge (with the helper built from the `helper.c` of the
  tree; a helper of an earlier build answers `unsupported 8204` in the
  guest, and the script reads `0`). The binary of v2.0.34 answers the same
  on Windows.
- **An object that does not know dispatch** (`VT_UNKNOWN`) is kept as an
  object of that kind. No object of the box answers it -- measured with a
  sweep of the members of the nine classes the guest registers -- so the
  rule is pinned by a case of the host instead of by a run.
- **`ComObjConnect` on an object whose class names no source of events**
  answers `(0x80004002) No such interface supported`, the number the v2.0.34
  answers for it: measured on the `WinHttp.WinHttpRequest.5.1` of Windows,
  whose container of connection points is there and whose type information
  names no default source. The five ProgIDs the shim of the box carries
  answer the same text on the box and on Windows -- `Scripting.Dictionary`,
  `WScript.Shell`, `Scripting.FileSystemObject`,
  `WinHttp.WinHttpRequest.5.1` and `ADODB.Stream` -- and the binary of
  v2.0.34 answers it for all five on Windows. The objects that carry events
  still connect on both: `MSXML2.DOMDocument.6.0` and `ADODB.Connection`
  answer that they are connected, and `Shell.Application` answers the
  refusal of the machine.

**The row of the corpus of Windows was measured again** after the arrays
of the COM were carried: it is **50 ok / 0 blocked / 1 refused**, and the
one refusal is the budget of the run -- `SystemInformation/
SystemHandleInformation.ahk` takes 27 s on the machine of today and the
corpus gives it 20 s. The binary of before the arrays and the one of today
both go over the 20 s in three runs each, and the script ends with a budget
of 120 s: the loops over the handles of the machine take 14 s and 11 s, and
the time is of the machine and not of the tree.

### 3.6 The refusals of the corpus of the reference scripts

The 51 real-world v2 reference scripts (`jNizM/ahk-scripts-v2`), measured on
both hosts with `scripts/run-the-reference-scripts.py`:

| The host | `ok` | `blocked` | `refused` | Past every call |
|---|---|---|---|---|
| **Windows** (the laboratory's copy) | **50** | **0** | **1** | 50 of 51 -- the one is the budget of `SystemHandleInformation.ahk` |
| **the CachyOS box** (Linux + the guest of the bridge) | **51** | **0** | **0** | 51 of 51 |

Both rows are runs of this round, with the same copy of the laboratory. The
row of the box ran on the box, with the guest named by the environment
(`AHK_RAVEN_HELPER=/home/danalec/helper-build/helper.exe`,
`AHK_RAVEN_BACKEND=wine`), because the box has no `helper.exe` where
`Paths::discover` looks for it.

**The seventeen refusals the box had, and what closed each one.**

| The script | The refusal it had | What closed it |
|---|---|---|
| `ComObject/EnumInstalledApps.ahk` | `(0x800401F3) Invalid class string` | the class the helper makes itself, and the call of a method by its place in the table |
| `FileObject/FileFindString.ahk` | `Value not enumerable.` | the copy reads a log of its own in the folder of the temporaries |
| `FileObject/FileReadLastLines.ahk` | `Value not enumerable.` | the same |
| `Network/DNSQuery.ahk` | `(0)` | the copy goes on when the machine has no record of the kind |
| `Network/GetNetworkConnectivityHint.ahk` | `Minimum supported client: Windows 10, version 2004 (Build 19041)` | the guard is the answer of the machine, and the box answers the API |
| `NetworkManagement/NetGroupEnum.ahk` | `Value not enumerable.` | the groups of the machine answer the API |
| `NetworkManagement/NetGroupGetInfo.ahk` | `Value not enumerable.` | the same, and the copy asks for a group of the machine |
| `NetworkManagement/NetGroupGetUsers.ahk` | `the answer is not one the tree knows: WineDbg ...` | the transport reads past the debugger of Wine, the members of a group answer the API, and the copy asks for a group of the machine |
| `Others/GetFileVersionInfo.ahk` | `(3) (3) No such process` | the copy reads the version of the kernel of the system |
| `Others/IsRemoteSession.ahk` | `(127) (127) Key has expired` | the session of the box answers the API |
| `ProcessThreadModule/GetProcessHandles.ahk` | the script ran for more than 20s | the box answers the length the table of handles needs |
| `Strings/GetDurationFormat.ahk` | `Call to nonexistent function.` | the box formats the duration |
| `Strings/GetDurationFormatEx.ahk` | `Call to nonexistent function.` | the same |
| `SystemInformation/SystemDeviceInformation.ahk` | `(0)` | the devices of the machine answer the API |
| `SystemInformation/SystemHandleInformation.ahk` | the script ran for more than 20s | the box answers the length the table of handles needs |
| `SystemInformation/SystemProcessorPowerInformation.ahk` | `(0)` | the processors of the machine answer the API |
| `SystemInformation/SystemSecureBootInformation.ahk` | `(0)` | the secure boot of the machine answers the API |

**What closed them is of two kinds, and both are measured.**

- **The box answers the APIs of Windows itself**
  (`crates/ahk-box/src/windows_api.rs`): the format of a duration, the
  devices, the processors and the secure boot, the session, the groups and
  their members, the level of the connectivity, and the length the two
  tables of handles need. The parity with the machine of Windows is in
  [`docs/design/desktop-backend.md`](../design/desktop-backend.md), and a box without a guest
  answers them too (measured without `AHK_RAVEN_HELPER`).
- **The copy of the laboratory asks the machine it runs on**: a log of its
  own in the folder of the temporaries, the version of the kernel of the
  system, a group of the machine, and a record the machine may not have.
  Measured on the box: the example -- the enumeration of the seventeen
  hundred packages and a message for each one -- takes three seconds
  (2999 ms and 2930 ms in two runs); a run where the guest starts with the
  enumeration took four (4025 ms).

**The `free` of a buffer the guest made goes to the guest**, and the `free`
of a buffer the box made is answered here: measured on the box with
`NetApiBufferAllocate` (a buffer of the guest) and `NetApiBufferFree`, which
answers zero for both.

**The transport of the guest took a line of the debugger of Wine for an
answer.** `NetGroupGetUsers.ahk` made a line `WineDbg attached to pid 03c0`
arrive on the channel of the answers of the guest, and the tree refused with
that line. The transport reads on from the lines that are not answers now:
the line of the debugger is passed over, and the answer that comes after it
is the one of the request.

**And the guest ends after such a function.** Measured with `NetGroupAdd`:
the guest writes the dump of the crash -- 117 lines -- and it ends at the
call after them. The transport used to give every line of the dump back as
the answer of a call, so a script that went on after a crash read a hundred
and seventeen refusals of the shape `the answer is not one the tree knows:
Register dump:`. It reads on from the lines that are not answers now: the
call that hit the crash is refused with `the guest ended: Unhandled
exception: unimplemented function netapi32.dll.NetGroupAdd`, and the calls
after it are refused with the broken pipe of a guest that is gone.

**The nine refusals of Windows are closed, and one of them was a gap of the
tree.** What closed each one:

- **A gap of the tree, corrected in the backend**: `ControlGetPos` and the
  `Control*` family name a control by the **handle** of it in the v2, and
  the tree resolved the number as the place of the control inside the
  window. Measured on the binary of v2.0.34: the
  `ControlGetPos(, , &w, &h, ctrl.Hwnd)` answers `w=100 h=30`, and the tree
  answered "there is no control with the number". `the_control` of
  `crates/ahk-box/src/windows/gui.rs` asks the handle first and keeps the
  number as the fallback, so the `GuiControlGet` of the v1 is unaffected.
  `Gui/CreateGradient` runs to the end again. The GTK helper has no such
  gap: there the `Hwnd` of a control **is** the number the helper gave it
  (`crates/ahk-box/helper/ahk-gui.py`, `the_control`), because that desktop
  has no window handles of its own.
- **The other eight were the script pointing at a machine that is not this
  one**, and the copy of the laboratory now points at this one:
  - the six of `NetworkManagement` asked the server `dc.contoso.com`, which
    this machine does not have; they ask `127.0.0.1` now, and the two that
    ask for a global group (`NetGroupGetInfo` and `NetGroupGetUsers`) name
    the first group the machine enumerates -- the group of the author is
    not on every machine, and a global group cannot be created here
    (`NetGroupAdd` answers 124, `ERROR_INVALID_LEVEL`);
  - `Network/GetAdaptersInfo` read a type that its own map does not carry:
    the adapters of this machine are of the types 6, 53 and 71 (measured in
    the tree and in the official, the same), and the map carries 53
    (`IF_TYPE_PROP_VIRTUAL` of `ipifcons.h`) now;
  - `NetworkManagement/NetLocalGroupGetMembers` read a `sidusage` that its
    own map does not carry: the members of `Users` are of the uses 5 and 1,
    and the map carries 5 now;
  - `Others/GetFileVersionInfo` named the fixed path of the official, which
    on this machine is under `...\v2\`; it names the kernel of the system
    now, which every machine has;
  - `SystemInformation/SystemHandleInformation` walked the `NumberOfHandles`
    key of its own map as if it were a map -- measured in the tree and in
    the official: the inner loop over it answers "Value not enumerable." in
    both -- and the example skips that key and shows the first five handles,
    which fits the budget of the instrument.

**The corpus that is measured is the copy of the laboratory.** The scripts
are the ones of `jNizM/ahk-scripts-v2` with the fixes of our own: the
`ExitApp()` of the close of the GUI of `TaskBarProgress` (the fat arrow
returned the function object instead of calling it, and the handler of the
event read that as false, so the script stayed alive until the progress
ended), the buffer of `GetNetworkConnectivityHint` (which was not
initialized, and the fields that the API does not write were read with
whatever the memory held), the two PIDs -- 16084 and 19256, which are the
PIDs of the machine of the author and which no other machine has: the
scripts now ask for the PID of the process of the script itself
(`GetCurrentProcessId`) -- the eight above, and the ones of this round: the
two examples of `FileObject` read a log of their own in the folder of the
temporaries, the example of `DNSQuery` goes on when the machine has no
record of the kind, the guard of `GetNetworkConnectivityHint` is the answer
of the machine, the two examples of the groups name the first group the
machine enumerates, and `GetFileVersionInfo` reads the kernel of the system.

**The parity with the official is measured at the level of the calls the
scripts make**, and not end to end: the examples show a box for every group
and every field, and the official has no `--auto-ok`, so the instrument of
the headless official times out on them. What is measured in both, and is
the same: the types of the adapters, the `sidusage` of the members, the
status and the data of the `Net*` calls, the handle of a control as a
`ControlID`, and the refusal of the inner loop over `NumberOfHandles`.

The record of the run -- the verdict of each of the 51 scripts -- is in
[`docs/corpus/windows-corpus.tsv`](../corpus/windows-corpus.tsv).

### 3.7 The successor dialect (the D)

**Deferred, and its design document is not in the tree.** The design of the
**D** -- the successor dialect and the box that carries it -- was written as a
document of its own (`successor-design.md`), and that document was never
committed: it is not in any branch, not in any object of the repository and not
on this machine. What survives of it is the entry the index of
[`README.md`](../README.md) carried, and it is enough to name the five mechanisms
the D is built on:

| The mechanism | What it is |
|---|---|
| **namespaces** | the names of a script live in namespaces, and not in one flat table |
| **a `Result` that propagates** | a failure is a value the call chain carries, and not a dialog that stops the run |
| **tasks instead of polling** | a wait is a task that is awaited, and not a loop that asks |
| **negotiated capabilities** | what a host can do is asked for once and agreed, and not refused case by case |
| **real modules** | a unit of code is a module with its own scope, and not a file that is included |

The phases **D0 to D8**, the guardrails and the decisions that were settled
and the ones that wait were in the lost document and are **not** recovered
here: whoever takes the D writes them again from the five mechanisms above.
The decisions `D1` to `D6` of [the plan of the AHK_H](../dialects/ahk-h-dialect.md) are a
different thing -- they are the decisions of the H phases, and the letter is
theirs.

---

← [Pending work dashboard](../pending.md)
