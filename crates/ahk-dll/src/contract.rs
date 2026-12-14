//! What was measured on the binaries of the fork, and what this crate
//! answers for each name.
//!
//! # The two binaries that were measured
//!
//! | the fork | the paths | the sha256 | written |
//! |---|---|---|---|
//! | the v1-H | `ahk-headless/bin/h-v1/AutoHotkey.exe`, byte for byte the same file as `ahk_H-v1-headless/bin/x64w/AutoHotkey.exe` | `f0808661f02c8f138fb2c7da5c609c9442a43b436d86299593c71b5291bab806` | 2026-12-06 04:28:59 |
//! | the v2-H | `ahk-headless/bin/h-v2/AutoHotkey.exe`, byte for byte the same file as `ahk_H-v2-headless/bin/x64w/AutoHotkey.exe` | `f551299b5d6e437d22a56ed30ce7f7d45fe219d8f5c45a7525777bfc96abedb0` | 2026-12-06 04:29:05 |
//!
//! Both are `IMAGE_FILE_MACHINE_AMD64` (`0x8664`), sixty-four bits, and
//! neither is a dynamic library: the export table of an **exe** is what the
//! fork builds when `_USRDLL` is not defined, and it carries no `ahkdll`,
//! no `ahkReady` of the v1-H and no COM. Their version resource says
//! `AutoHotkey_H Unicode 64-bit`, `1.1.37.02` and `2.0-beta.1`.
//!
//! **The binaries of the fork are rebuilt by another session of the
//! machine while this crate is being written** (the two files above were
//! replaced once in the middle of the measurement). The *names* and the
//! *ordinals* did not move with the rebuild; the *addresses* did. The
//! tables below therefore carry the names and the ordinals -- the contract
//! -- and no address; the addresses that were read are in
//! [docs/dialects/ahk-h-dialect.md](../../../docs/dialects/ahk-h-dialect.md).
//!
//! **The v1-H writes nine casings of most of its functions**, and a client
//! may bind any of them: `AHKGETVAR`, `AhkGetVar`, `AhkGetvar`, `AhkgetVar`,
//! `Ahkgetvar`, `ahkGetVar`, `ahkGetvar`, `ahkgetVar` and `ahkgetvar` are
//! nine names of one address. The linker pragmas of `exports.h` write the
//! name of the function itself as well (`/export:ahkgetvar=ahkgetvar`), and
//! the linker keeps one entry for the two: the ninety-one names of the
//! table are ninety-one different texts.
//!
//! # The third binary, and why it is here
//!
//! The `ahkdll-v1-release/x64w/AutoHotkey.dll` of the release of the v1-H
//! is not one of the two binaries of the round, and it is measured for one
//! reason: the C ABI of the **dll** is the surface a client of the fork
//! binds, and the exe carries only a part of it. Its table adds thirty-five
//! names to the ninety-one of the exe, and
//! [`THE_NAMES_THE_DLL_OF_THE_H1_ADDS`] is that difference. The ordinals of
//! that table are the ordinals of the release dll, and not of the two
//! binaries above.
//!
//! # Where a row comes from
//!
//! - **the names and the ordinals** are read out of the export directory of
//!   the binary by [`crate::pe`]: they are facts of the file;
//! - **the signature** and **what it answers** are read out of the sources
//!   of the fork -- `exports.h`, `exports.cpp`, `dllmain.cpp`,
//!   `globaldata.h` -- which are the authority of the semantics;
//! - **the state** is what this crate does with the name today.
//!
//! **What each export answers when it is called** was measured on the two
//! releases by `scripts/h8-probes` -- a host that loads the dll of a release
//! and calls its exports on a desktop that is not the interactive one, every
//! run `violations=0` -- and [`crate::exports`] carries those answers, with
//! the reason where the fork hangs the caller or faults in it. The `what` of
//! a row here is still what the sources of the fork say; the measurement is
//! the one of [`crate::exports`].
//!
//! # The two revisions of the v2-H
//!
//! The measured binary of the v2-H is built from an **older** revision of
//! the fork than the sources under `target/ahkh-src/v2`: the binary exports
//! `ahkgetvar` and `ahkassign` in the lower case and the two data symbols
//! `g_FirstThreadID` and `g_ThreadExitApp`, and it has no `ahkGetApi`; the
//! newer sources declare `ahkGetVar`, `ahkAssign`, `ahkPause(int, DWORD)`
//! and the whole `IAhkApi`. The tables below follow **the binary**, and the
//! document names the newer names beside them.

/// What this crate does with a name of the fork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TheState {
    /// The crate exports the name, and the answer is the one of the fork.
    Answered,
    /// The crate does not export the name; the text is the reason.
    Pending(&'static str),
}

/// A function of a fork: the names of the export table that name one
/// address, the signature the sources declare it with, and what it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AFunction {
    /// The name the sources declare the function with.
    pub name: &'static str,
    /// The signature, as `exports.h` of the fork declares it.
    pub signature: &'static str,
    /// What the export answers, as the sources of the fork have it.
    pub what: &'static str,
    /// What this crate does with it.
    pub state: TheState,
    /// Every name of the export table that names this function, with the
    /// ordinal of the name. The v1-H writes every function in several
    /// casings, and a client may bind any of them.
    pub names: &'static [(&'static str, u16)],
}

/// A COM class a fork registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AClass {
    /// The ProgID the registration writes.
    pub progid: &'static str,
    /// The GUID of the class.
    pub guid: &'static str,
    /// Where the pair was read: a file of the sources, or a binary.
    pub read_at: &'static str,
    /// What this crate does with it.
    pub state: TheState,
}

/// Why `ahkFindFunc` and `ahkFindLabel` are not exported: they answer the
/// address of a `Func` and of a `Label` of the fork's C++, and the handle the
/// tree answers instead (the decision D2) is made inside the language crate.
const A_HANDLE: &str = "the export answers the address of a Func or of a Label of the fork's C++, and the tree answers a handle of its own (the decision D2) that the language crate makes: this round does not export it";

/// Why the ANSI COM class is intentionally not registered: this tree is Unicode only.
const AN_ANSI_CLASS: &str = "the ANSI build is out of scope: this tree is Unicode only and does not register AutoHotkey.Script.ANSI";

/// Why the two MinHook exports are not here.
const A_HOOK: &str = "the tree does not patch the code of another process, and the MinHook of the fork is a library of its own whose code the clean-room rule keeps out";

/// The fifteen functions of the export table of the measured v1-H binary:
/// ninety-one names, ordinals 1..91, all in `.text` and none a forwarder.
///
/// The order is the order of the first ordinal of each function.
pub const THE_FUNCTIONS_OF_THE_H1: &[AFunction] = &[
    AFunction {
        name: "addFile",
        signature: "UINT_PTR addFile(LPTSTR fileName, int waitexecute = 0)",
        what: "0 when the script is not ready or the file does not load; else the first line of what was added. waitexecute 1 runs the lines and waits, 2 posts them, 0 runs the static-init lines alone",
        state: TheState::Answered,
        names: &[
            ("ADDFILE", 1),
            ("AddFile", 14),
            ("Addfile", 16),
            ("addFile", 54),
            ("addfile", 56),
        ],
    },
    AFunction {
        name: "addScript",
        signature: "UINT_PTR addScript(LPTSTR script, int waitexecute = 0)",
        what: "the same as addFile, over a text instead of a file",
        state: TheState::Answered,
        names: &[
            ("ADDSCRIPT", 2),
            ("AddScript", 15),
            ("Addscript", 17),
            ("addScript", 55),
            ("addscript", 57),
        ],
    },
    AFunction {
        name: "ahkassign",
        signature: "int ahkassign(LPTSTR name, LPTSTR value)",
        what: "-1 when the script is not ready, when the name is not a variable or when the variable is read-only; 0 when the value was written. The main thread is suspended while another thread writes",
        state: TheState::Answered,
        names: &[
            ("AHKASSIGN", 3),
            ("AhkAssign", 18),
            ("Ahkassign", 35),
            ("ahkAssign", 58),
            ("ahkassign", 75),
        ],
    },
    AFunction {
        name: "ahkExec",
        signature: "int ahkExec(LPTSTR script)",
        what: "0 when the script is not ready or the text does not load; 1 (OK of the ResultType of the fork, where FAIL is 0) when the lines ran. The lines are freed before it answers",
        state: TheState::Answered,
        names: &[
            ("AHKEXEC", 4),
            ("AhkExec", 19),
            ("Ahkexec", 36),
            ("ahkExec", 59),
            ("ahkexec", 76),
        ],
    },
    AFunction {
        name: "ahkExecuteLine",
        signature: "UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait)",
        what: "0 when the script is not ready; the first line of the script when line is NULL; else the line after the one given, a whole block skipped when the next line opens one. aMode asks for the execution, and wait sends instead of posting",
        state: TheState::Answered,
        names: &[
            ("AHKEXECUTELINE", 5),
            ("AhkExecuteLine", 20),
            ("AhkExecuteline", 21),
            ("AhkexecuteLine", 37),
            ("Ahkexecuteline", 38),
            ("ahkExecuteLine", 60),
            ("ahkExecuteline", 61),
            ("ahkexecuteLine", 77),
            ("ahkexecuteline", 78),
        ],
    },
    AFunction {
        name: "ahkFindFunc",
        signature: "UINT_PTR ahkFindFunc(LPTSTR funcname)",
        what: "0 when the script is not ready or the function is not there; else the address of the Func of the fork",
        state: TheState::Pending(A_HANDLE),
        names: &[
            ("AHKFINDFUNC", 6),
            ("AhkFindFunc", 22),
            ("AhkFindfunc", 24),
            ("AhkfindFunc", 39),
            ("Ahkfindfunc", 41),
            ("ahkFindFunc", 62),
            ("ahkFindfunc", 64),
            ("ahkfindFunc", 79),
            ("ahkfindfunc", 81),
        ],
    },
    AFunction {
        name: "ahkFindLabel",
        signature: "UINT_PTR ahkFindLabel(LPTSTR aLabelName)",
        what: "0 when the script is not ready or the label is not there; else the address of the Label of the fork",
        state: TheState::Pending(A_HANDLE),
        names: &[
            ("AHKFINDLABEL", 7),
            ("AhkFindLabel", 23),
            ("AhkFindlabel", 25),
            ("AhkfindLabel", 40),
            ("Ahkfindlabel", 42),
            ("ahkFindLabel", 63),
            ("ahkFindlabel", 65),
            ("ahkfindLabel", 80),
            ("ahkfindlabel", 82),
        ],
    },
    AFunction {
        name: "ahkFunction",
        signature: "LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 = _T(\"\"), ... , LPTSTR param10 = _T(\"\"))",
        what: "NULL when the script is not ready; the empty text when the function is not there or the parameters are too few; else the text of what the function answered, by the type of the token. Ten parameters at most, and the first empty one ends the list",
        state: TheState::Answered,
        names: &[
            ("AHKFUNCTION", 8),
            ("AhkFunction", 26),
            ("Ahkfunction", 43),
            ("ahkFunction", 66),
            ("ahkfunction", 83),
        ],
    },
    AFunction {
        name: "ahkgetvar",
        signature: "LPTSTR ahkgetvar(LPTSTR name, unsigned int getVar = 0)",
        what: "NULL when the script is not ready; the empty text when the name is not a variable, when a built-in variable is asked for by address, or when the variable has no contents; with getVar not zero the decimal text of the address of the Var of the fork; else the contents as text",
        state: TheState::Answered,
        names: &[
            ("AHKGETVAR", 9),
            ("AhkGetVar", 27),
            ("AhkGetvar", 28),
            ("AhkgetVar", 44),
            ("Ahkgetvar", 45),
            ("ahkGetVar", 67),
            ("ahkGetvar", 68),
            ("ahkgetVar", 84),
            ("ahkgetvar", 85),
        ],
    },
    AFunction {
        name: "ahkIsUnicode",
        signature: "int ahkIsUnicode()",
        what: "1 in a build of Unicode and 0 in a build of ANSI. The definition is outside the guard of the dll, so an exe carries it as well as a dll",
        state: TheState::Answered,
        names: &[
            ("AHKISUNICODE", 10),
            ("AhkIsUnicode", 29),
            ("AhkIsunicode", 30),
            ("AhkisUnicode", 46),
            ("Ahkisunicode", 47),
            ("ahkIsUnicode", 69),
            ("ahkIsunicode", 70),
            ("ahkisUnicode", 86),
            ("ahkisunicode", 87),
        ],
    },
    AFunction {
        name: "ahkLabel",
        signature: "int ahkLabel(LPTSTR aLabelName, unsigned int nowait = 0)",
        what: "0 when the script is not ready or the label is not there; 1 once the label was sent to (nowait 0) or posted for (nowait not zero) the main window",
        state: TheState::Answered,
        names: &[
            ("AHKLABEL", 11),
            ("AhkLabel", 31),
            ("Ahklabel", 48),
            ("ahkLabel", 71),
            ("ahklabel", 88),
        ],
    },
    AFunction {
        name: "ahkPause",
        signature: "int ahkPause(LPTSTR aChangeTo)",
        what: "0 when the script is not ready; else the state after the call. The pointer 1 or 0 pauses or resumes, the empty text only reads the state, the text \"1\" or \"On\" pauses and any other text resumes",
        state: TheState::Answered,
        names: &[
            ("AHKPAUSE", 12),
            ("AhkPause", 32),
            ("Ahkpause", 49),
            ("ahkPause", 72),
            ("ahkpause", 89),
        ],
    },
    AFunction {
        name: "ahkPostFunction",
        signature: "int ahkPostFunction(LPTSTR func, LPTSTR param1 = _T(\"\"), ... , LPTSTR param10 = _T(\"\"))",
        what: "-1 when the script is not ready, when the function is not there or when the parameters are too few; 0 once the call was made (a built-in function is called under a critical section, a function of the script is posted to the main window)",
        state: TheState::Answered,
        names: &[
            ("AHKPOSTFUNCTION", 13),
            ("AhkPostFunction", 33),
            ("AhkPostfunction", 34),
            ("AhkpostFunction", 50),
            ("Ahkpostfunction", 51),
            ("ahkPostFunction", 73),
            ("ahkPostfunction", 74),
            ("ahkpostFunction", 90),
            ("ahkpostfunction", 91),
        ],
    },
    AFunction {
        name: "MinHookDisable",
        signature: "BOOL MinHookDisable(PHOOK_ENTRY pHook)",
        what: "takes a hook of the MinHook library of the fork off",
        state: TheState::Pending(A_HOOK),
        names: &[("MinHookDisable", 52)],
    },
    AFunction {
        name: "MinHookEnable",
        signature: "PHOOK_ENTRY MinHookEnable(LPVOID pTarget, LPVOID pDetour, LPVOID *ppOriginal = NULL)",
        what: "puts a detour of the MinHook library of the fork on a function of a process",
        state: TheState::Pending(A_HOOK),
        names: &[("MinHookEnable", 53)],
    },
];

/// The names that the **dll** of the v1-H adds to the ninety-one of the
/// exe: thirty-five names, measured on `ahkdll-v1-release/x64w/AutoHotkey.dll`
/// (`IMAGE_FILE_MACHINE_AMD64`, `AutoHotkey.dll`, 126 names in all). They
/// are the `_USRDLL` block of `exports.h`, the four exports of
/// `ComServer.def`, and the two `com_` wrappers.
pub const THE_NAMES_THE_DLL_OF_THE_H1_ADDS: &[AFunction] = &[
    AFunction {
        name: "ahkdll",
        signature: "UINT_PTR ahkdll(LPTSTR fileName, LPTSTR argv, LPTSTR args)",
        what: "starts a script of a file in a thread of its own and answers the handle of the thread, cut to thirty-two bits; 0 when the strings cannot be set",
        state: TheState::Answered,
        names: &[
            ("AHKDLL", 4),
            ("AhkDll", 24),
            ("Ahkdll", 47),
            ("ahkDll", 80),
            ("ahkdll", 103),
        ],
    },
    AFunction {
        name: "ahktextdll",
        signature: "UINT_PTR ahktextdll(LPTSTR fileName, LPTSTR argv, LPTSTR args)",
        what: "the same as ahkdll, over a text instead of a file",
        state: TheState::Answered,
        names: &[
            ("AHKTEXTDLL", 18),
            ("AhkTextDll", 44),
            ("AhkTextdll", 45),
            ("AhktextDll", 67),
            ("Ahktextdll", 68),
            ("ahkTextDll", 100),
            ("ahkTextdll", 101),
            ("ahktextDll", 123),
            ("ahktextdll", 124),
        ],
    },
    AFunction {
        name: "ahkReady",
        signature: "int ahkReady()",
        what: "1 when the script is ready to execute, when it is reloading or when it is loading; 0 otherwise. The crate answers 0: it holds no instance",
        state: TheState::Answered,
        names: &[
            ("AHKREADY", 15),
            ("AhkReady", 41),
            ("Ahkready", 64),
            ("ahkReady", 97),
            ("ahkready", 120),
            ("com_ahkReady", 125),
        ],
    },
    AFunction {
        name: "ahkReload",
        signature: "int ahkReload(int timeout = 0)",
        what: "ends the script and starts it again in a new thread; answers 0",
        state: TheState::Answered,
        names: &[
            ("AHKRELOAD", 16),
            ("AhkReload", 42),
            ("Ahkreload", 65),
            ("ahkReload", 98),
            ("ahkreload", 121),
        ],
    },
    AFunction {
        name: "ahkTerminate",
        signature: "BOOL ahkTerminate(int timeout = 0)",
        what: "asks the script to end and waits for the thread (timeout 0 waits for ever, a negative one is a time in milliseconds); destroys the script and kills the thread when it does not end; answers 0",
        state: TheState::Answered,
        names: &[
            ("AHKTERMINATE", 17),
            ("AhkTerminate", 43),
            ("Ahkterminate", 66),
            ("ahkTerminate", 99),
            ("ahkterminate", 122),
        ],
    },
    AFunction {
        name: "com_ahkTerminate",
        signature: "int com_ahkTerminate(int timeout)",
        what: "the wrapper of ahkTerminate for the COM server",
        state: TheState::Answered,
        names: &[("com_ahkTerminate", 126)],
    },
    AFunction {
        name: "DllCanUnloadNow",
        signature: "STDAPI DllCanUnloadNow()",
        what: "S_OK when no component is alive and no server is locked, S_FALSE otherwise",
        state: TheState::Answered,
        names: &[("DllCanUnloadNow", 69)],
    },
    AFunction {
        name: "DllGetClassObject",
        signature: "STDAPI DllGetClassObject(const CLSID& clsid, const IID& iid, void** ppv)",
        what: "the class factory of the COM server; CLASS_E_CLASSNOTAVAILABLE for a class that is not supported",
        state: TheState::Answered,
        names: &[("DllGetClassObject", 70)],
    },
    AFunction {
        name: "DllRegisterServer",
        signature: "STDAPI DllRegisterServer()",
        what: "writes the keys of the Unicode COM classes under HKCU\\Software\\Classes on Windows",
        state: TheState::Answered,
        names: &[("DllRegisterServer", 71)],
    },
    AFunction {
        name: "DllUnregisterServer",
        signature: "STDAPI DllUnregisterServer()",
        what: "removes the keys of the Unicode COM classes under HKCU\\Software\\Classes on Windows",
        state: TheState::Answered,
        names: &[("DllUnregisterServer", 72)],
    },
];

/// The seventeen names of the export table of the measured v2-H binary:
/// ordinals 1..17. Fifteen are in `.text` and two are data in `.data`.
///
/// **Every function of the v2-H takes the id of the thread last**
/// (`DWORD aThreadID = 0`): the id 0 addresses the thread of the process
/// that loaded the library, and an id that names no thread of the table
/// `g_ahkThreads` answers what the export answers when there is nothing.
pub const THE_FUNCTIONS_OF_THE_H2: &[AFunction] = &[
    AFunction {
        name: "MinHookDisable",
        signature: "BOOL MinHookDisable(PHOOK_ENTRY pHook)",
        what: "takes a hook of the MinHook library of the fork off",
        state: TheState::Pending(A_HOOK),
        names: &[("MinHookDisable", 1)],
    },
    AFunction {
        name: "MinHookEnable",
        signature: "PHOOK_ENTRY MinHookEnable(LPVOID pTarget, LPVOID pDetour, LPVOID *ppOriginal = NULL)",
        what: "puts a detour of the MinHook library of the fork on a function of a process",
        state: TheState::Pending(A_HOOK),
        names: &[("MinHookEnable", 2)],
    },
    AFunction {
        name: "NewThread",
        signature: "unsigned int NewThread(LPCTSTR aScript, LPCTSTR aCmdLine = _T(\"\"), LPCTSTR aTitle = _T(\"AutoHotkey\"))",
        what: "starts a script in a thread of its own and answers the id of the thread, 0 when it did not start. It waits up to a second for the event `ahk<id>` of the new thread",
        state: TheState::Answered,
        names: &[("NewThread", 3)],
    },
    AFunction {
        name: "addScript",
        signature: "UINT_PTR addScript(LPTSTR script, int waitexecute = 0, DWORD aThreadID = 0)",
        what: "0 when the addressed script is not ready or the text does not load; else the first line of what was added",
        state: TheState::Answered,
        names: &[("addScript", 4)],
    },
    AFunction {
        name: "ahkExec",
        signature: "int ahkExec(LPTSTR script, DWORD aThreadID = 0)",
        what: "0 when the addressed script is not ready or the text does not load; 1 (OK of the ResultType of the fork) when the lines ran",
        state: TheState::Answered,
        names: &[("ahkExec", 5)],
    },
    AFunction {
        name: "ahkExecuteLine",
        signature: "UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait, DWORD aThreadID = 0)",
        what: "0 when the thread is unknown or the script is not ready; the first line of the script when line is NULL; else the line after the one given, a whole block skipped when the next line opens one",
        state: TheState::Answered,
        names: &[("ahkExecuteLine", 6)],
    },
    AFunction {
        name: "ahkFindFunc",
        signature: "UINT_PTR ahkFindFunc(LPTSTR funcname, DWORD aThreadID = 0)",
        what: "0 when the thread is unknown, the script is not ready or the function is not there; else the address of the Func of the fork",
        state: TheState::Pending(A_HANDLE),
        names: &[("ahkFindFunc", 7)],
    },
    AFunction {
        name: "ahkFindLabel",
        signature: "UINT_PTR ahkFindLabel(LPTSTR aLabelName, DWORD aThreadID = 0)",
        what: "0 when the thread is unknown, the script is not ready or the label is not there; else the address of the Label of the fork",
        state: TheState::Pending(A_HANDLE),
        names: &[("ahkFindLabel", 8)],
    },
    AFunction {
        name: "ahkFunction",
        signature: "LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 = _T(\"\"), ... , LPTSTR param10 = _T(\"\"), DWORD aThreadID = 0)",
        what: "NULL when the addressed script is not ready; the empty text when the function is not there or the parameters are too few; else the text of what the function answered. The fork writes through a null pointer when the id names no thread: the tree must not",
        state: TheState::Answered,
        names: &[("ahkFunction", 9)],
    },
    AFunction {
        name: "ahkLabel",
        signature: "int ahkLabel(LPTSTR aLabelName, unsigned int nowait = 0, DWORD aThreadID = 0)",
        what: "0 when the thread is unknown, the script is not ready or the label is not there; 1 once the label was sent to or posted for the window of the addressed thread",
        state: TheState::Answered,
        names: &[("ahkLabel", 10)],
    },
    AFunction {
        name: "ahkPause",
        signature: "int ahkPause(LPTSTR aChangeTo, DWORD aThreadID = 0)",
        what: "0 when the thread is unknown or the script is not ready; else the state after the call: the pointer 1, the text \"1\" or the text \"On\" pauses, and any other text -- the empty one included -- resumes. It has no mode that only reads the state, which the v1-H has",
        state: TheState::Answered,
        names: &[("ahkPause", 11)],
    },
    AFunction {
        name: "ahkPostFunction",
        signature: "int ahkPostFunction(LPTSTR func, LPTSTR param1 = _T(\"\"), ... , LPTSTR param10 = _T(\"\"), DWORD aThreadID = 0)",
        what: "-1 when the thread is unknown, the script is not ready, the function is not there or the parameters are too few; 0 once the call was posted. The fork writes through a null pointer when the id names no thread: the tree must not",
        state: TheState::Answered,
        names: &[("ahkPostFunction", 12)],
    },
    AFunction {
        name: "ahkReady",
        signature: "int ahkReady(DWORD aThreadID = 0)",
        what: "1 when the addressed script is ready to execute, 0 when the id names no thread or the script is not ready. The crate answers the shape the library is built with: the shape of the v1-H, which takes no id, by default, and the shape of the v2-H under the feature `v2-shape`",
        state: TheState::Answered,
        names: &[("ahkReady", 13)],
    },
    AFunction {
        name: "ahkassign",
        signature: "int ahkassign(LPTSTR name, LPTSTR value, DWORD aThreadID = 0)",
        what: "-1 when the thread is unknown, the script is not ready or the variable is not there; 0 when the value was written. The addressed thread is suspended while another thread writes",
        state: TheState::Answered,
        names: &[("ahkassign", 14)],
    },
    AFunction {
        name: "ahkgetvar",
        signature: "LPTSTR ahkgetvar(LPTSTR name, unsigned int getVar = 0, DWORD aThreadID = 0)",
        what: "the empty text when the thread is unknown; NULL when the script is not ready; with getVar not zero the decimal text of the address of the Var (the empty text for a virtual variable); else the contents as text, the empty text when the variable has none",
        state: TheState::Answered,
        names: &[("ahkgetvar", 15)],
    },
    AFunction {
        name: "g_FirstThreadID",
        signature: "extern DWORD g_FirstThreadID",
        what: "a datum: the id of the thread that loaded the library, 0 until it is set. A_MainThreadID reads it",
        state: TheState::Answered,
        names: &[("g_FirstThreadID", 16)],
    },
    AFunction {
        name: "g_ThreadExitApp",
        signature: "extern FARPROC g_ThreadExitApp",
        what: "a datum: the address of ThreadExitApp. The NewThread.ahk of the fork queues it as an APC to end a thread of a script",
        state: TheState::Answered,
        names: &[("g_ThreadExitApp", 17)],
    },
];

/// The COM classes of the two forks, with where each pair was read.
///
/// The measured binaries of the round carry **no COM at all for the v1-H**
/// (an exe has no class factory and no ProgID string), and the v2-H binary
/// carries the three GUIDs of `AutoHotkey2.idl` in `.rdata` and in the
/// typelib of `.rsrc`, with the ASCII `AutoHotkey2.Application`.
pub const THE_CLASSES: &[AClass] = &[
    AClass {
        progid: "AutoHotkey.Script",
        guid: "{C00BCC8C-5A04-4392-870F-20AAE1B926B2}",
        read_at: "ComServer.idl of the v1-H (coclass CoCOMServer); the sixteen bytes are in the .rdata and in the typelib of ahkdll-v1-release/x64w/AutoHotkey.dll",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey.Script.1",
        guid: "{C00BCC8C-5A04-4392-870F-20AAE1B926B2}",
        read_at: "dllmain.cpp of the v1-H (g_szProgID), the version-dependent ProgID of the class above",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey.Script.X64",
        guid: "{38D00012-DC83-4E17-9BAD-D9DD97902580}",
        read_at: "ComServer.idl of the v1-H (coclass CoCOMServerOptional, under _WIN64) and dllmain.cpp (g_szVerIndProgIDOptional)",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey.Script.X64.1",
        guid: "{38D00012-DC83-4E17-9BAD-D9DD97902580}",
        read_at: "dllmain.cpp of the v1-H (g_szProgIDOptional)",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey.Script.UNICODE",
        guid: "{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}",
        read_at: "ComServer.idl of the v1-H, the branch of a build of thirty-two bits; served by DllGetClassObject",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey.Script.ANSI",
        guid: "{974318D9-A5B2-4FE5-8AC4-33A0C9EBB8B5}",
        read_at: "ComServer.idl of the v1-H, the branch of a build of thirty-two bits that is not Unicode; the tree is Unicode and does not register it",
        state: TheState::Pending(AN_ANSI_CLASS),
    },
    AClass {
        progid: "AutoHotkey2.Application",
        guid: "{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}",
        read_at: "AutoHotkey2.idl and COMServer.rgs of the revision the measured v2-H binary is built from; served by DllGetClassObject",
        state: TheState::Answered,
    },
    AClass {
        progid: "AutoHotkey2.Script",
        guid: "{934B0E6A-9B50-4248-884B-BE5A9BC66B39}",
        read_at: "ahklib.idl and COMServer.cpp of the newer sources under target/ahkh-src/v2; served by DllGetClassObject",
        state: TheState::Answered,
    },
];

/// The GUIDs that are not a class: the interfaces and the libraries.
pub const THE_OTHER_GUIDS: &[(&str, &str, &str)] = &[
    (
        "{04FFE41B-8FE9-4479-990A-B186EC73F49C}",
        "ICOMServer of the v1-H",
        "ComServer.idl; in the .rdata and in the typelib of the release dll of the v1-H",
    ),
    (
        "{A9863C65-8CD4-4069-893D-3B5A3DDFAE88}",
        "the library AutoHotkey of the v1-H, version 1.0",
        "ComServer.idl; in the .rdata and in the typelib of the release dll of the v1-H",
    ),
    (
        "{FAB77E75-3E21-4171-A9E2-131179CEEF56}",
        "ICOMServer of the v2-H",
        "AutoHotkey2.idl of the revision the measured binary is built from; in its .rdata and .rsrc",
    ),
    (
        "{69E031FA-BB62-4F00-985F-400DE4A373C0}",
        "the library AutoHotkey2 of the v2-H, version 1.0",
        "AutoHotkey2.idl; in the .rdata and .rsrc of the measured binary",
    ),
    (
        "{BF08F948-5CFB-490D-9750-8C23E08183E0}",
        "the library ComLib of the newer sources of the v2-H",
        "ahklib.idl; not in the measured binary",
    ),
    (
        "{27151110-4186-487A-AFC8-EB5A0D8F684A}",
        "IAutoHotkeyLib of the newer sources of the v2-H",
        "ahklib.idl; not in the measured binary",
    ),
];

/// Every name of a table, with its ordinal, in the order of the ordinals.
pub fn the_names(functions: &'static [AFunction]) -> Vec<(&'static str, u16)> {
    let mut out: Vec<(&'static str, u16)> = functions
        .iter()
        .flat_map(|function| function.names.iter().copied())
        .collect();
    out.sort_by_key(|(_, ordinal)| *ordinal);
    out
}

/// The function a name of the export table belongs to.
pub fn the_function_of<'a>(functions: &'a [AFunction], name: &str) -> Option<&'a AFunction> {
    functions
        .iter()
        .find(|function| function.names.iter().any(|(other, _)| *other == name))
}

/// The classes of a ProgID.
pub fn the_classes_of(progid: &str) -> Vec<&'static AClass> {
    THE_CLASSES
        .iter()
        .filter(|class| class.progid == progid)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_v1_table_holds_ninety_one_names_in_ninety_one_ordinals() {
        let names = the_names(THE_FUNCTIONS_OF_THE_H1);
        assert_eq!(names.len(), 91);
        let ordinals: Vec<u16> = names.iter().map(|(_, ordinal)| *ordinal).collect();
        assert_eq!(ordinals, (1..=91).collect::<Vec<u16>>());
        let mut unique: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 91, "the ninety-one names are ninety-one texts");
        // The nine casings of `ahkgetvar` are the nine of the linker
        // pragmas of `exports.h`, the name of the function among them.
        let casings: Vec<&str> = names
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("ahkgetvar"))
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(casings.len(), 9);
        assert_eq!(casings[8], "ahkgetvar");
        assert_eq!(casings[6], "ahkGetvar");
    }

    #[test]
    fn the_v2_table_holds_seventeen_names_in_seventeen_ordinals() {
        let names = the_names(THE_FUNCTIONS_OF_THE_H2);
        assert_eq!(names.len(), 17);
        let ordinals: Vec<u16> = names.iter().map(|(_, ordinal)| *ordinal).collect();
        assert_eq!(ordinals, (1..=17).collect::<Vec<u16>>());
    }

    #[test]
    fn the_dll_of_the_v1_adds_thirty_five_names() {
        assert_eq!(the_names(THE_NAMES_THE_DLL_OF_THE_H1_ADDS).len(), 35);
    }

    #[test]
    fn the_nine_casings_of_ahk_is_unicode_are_the_ones_of_the_fork() {
        let function = the_function_of(THE_FUNCTIONS_OF_THE_H1, "ahkIsUnicode")
            .expect("the name is in the table");
        assert_eq!(function.state, TheState::Answered);
        let mut names: Vec<&str> = function.names.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "AHKISUNICODE",
                "AhkIsUnicode",
                "AhkIsunicode",
                "AhkisUnicode",
                "Ahkisunicode",
                "ahkIsUnicode",
                "ahkIsunicode",
                "ahkisUnicode",
                "ahkisunicode",
            ]
        );
    }

    #[test]
    fn the_two_tables_of_the_v1_do_not_share_a_name() {
        for (name, _) in the_names(THE_FUNCTIONS_OF_THE_H1) {
            assert!(
                the_function_of(THE_NAMES_THE_DLL_OF_THE_H1_ADDS, name).is_none(),
                "{name} is in both tables"
            );
        }
    }

    #[test]
    fn the_exports_of_the_crate_answer_the_names_they_say_they_answer() {
        use crate::exports::{ThePauseAsked, TheShape};
        let tables = [
            (THE_FUNCTIONS_OF_THE_H1, TheShape::TheV1),
            (THE_NAMES_THE_DLL_OF_THE_H1_ADDS, TheShape::TheV1),
            (THE_FUNCTIONS_OF_THE_H2, TheShape::TheV2),
        ];
        for (functions, shape) in tables {
            for function in functions {
                if function.state != TheState::Answered {
                    continue;
                }
                // The answers are the ones of the release with no instance
                // (`v1-nothing`) and of the release of the v2-H with no
                // thread (`v2-nothing-*`, where every export faults and the
                // tree answers what the export answers when there is
                // nothing).
                match function.name {
                    "ahkIsUnicode" => assert_eq!(crate::exports::is_unicode(), 1),
                    "ahkReady" => assert_eq!(crate::exports::ready(None), 0),
                    "ahkgetvar" => {
                        let answer = crate::exports::get_var(None, shape, "myvar", false);
                        match shape {
                            TheShape::TheV1 => assert_eq!(answer, None),
                            TheShape::TheV2 => assert_eq!(answer, Some(String::new())),
                        }
                    }
                    "ahkassign" => {
                        assert_eq!(crate::exports::assign(None, shape, "myvar", "x"), -1)
                    }
                    "ahkExec" => assert_eq!(crate::exports::exec(None, shape, "zz := 5"), 0),
                    "ahkFunction" => {
                        let answer = crate::exports::call(None, shape, "f", &[]);
                        match shape {
                            TheShape::TheV1 => assert_eq!(answer, None),
                            TheShape::TheV2 => assert_eq!(answer, Some(String::new())),
                        }
                    }
                    "ahkPostFunction" => {
                        assert_eq!(crate::exports::post(None, shape, "f", &[]), -1)
                    }
                    "ahkLabel" => {
                        assert_eq!(crate::exports::label(None, shape, "mylabel", false), 0)
                    }
                    "ahkPause" => assert_eq!(
                        crate::exports::pause(
                            None,
                            shape,
                            &ThePauseAsked::TheText(String::new())
                        ),
                        0
                    ),
                    "addScript" => {
                        assert_eq!(crate::exports::add_script(None, shape, "zz := 5", 0), 0)
                    }
                    "addFile" => assert_eq!(
                        crate::exports::add_file(None, shape, "there-is-no-such-file.ahk", 0),
                        0
                    ),
                    "ahkExecuteLine" => {
                        assert_eq!(crate::exports::execute_line(None, shape, 0, 0, 0), 0)
                    }
                    "ahkReload" => assert_eq!(crate::exports::reload(None), 0),
                    "ahkTerminate" | "com_ahkTerminate" => {
                        assert_eq!(crate::exports::terminate(None, 0), 0)
                    }
                    "DllCanUnloadNow" => assert_eq!(crate::com::can_unload_now(), crate::com::S_OK),
                    // COM factory/registration & v2 data exports are pinned by dedicated tests.
                    "DllGetClassObject"
                    | "DllRegisterServer"
                    | "DllUnregisterServer"
                    | "g_FirstThreadID"
                    | "g_ThreadExitApp" => {}
                    // The three that start an instance: the C ABI of the
                    // shape is pinned by `tests/the_c_exports_of_an_instance.rs`.
                    "ahkdll" | "ahktextdll" | "NewThread" => {}
                    other => panic!("{other} is answered by no export of the crate"),
                }
            }
        }
    }

    #[test]
    fn every_unicode_class_is_answered_and_carries_a_guid_in_the_shape_of_one() {
        for class in THE_CLASSES {
            if class.progid == "AutoHotkey.Script.ANSI" {
                assert_eq!(class.state, TheState::Pending(AN_ANSI_CLASS));
            } else {
                assert_eq!(class.state, TheState::Answered, "{}", class.progid);
            }
            assert!(
                crate::pe::the_bytes_of_a_guid(class.guid).is_some(),
                "{} is not a GUID",
                class.guid
            );
        }
        for (guid, _, _) in THE_OTHER_GUIDS {
            assert!(crate::pe::the_bytes_of_a_guid(guid).is_some(), "{guid}");
        }
    }

    #[test]
    fn the_progids_of_the_document_are_in_the_table() {
        assert_eq!(the_classes_of("AutoHotkey.Script").len(), 1);
        assert_eq!(the_classes_of("AutoHotkey.Script.X64").len(), 1);
        assert_eq!(the_classes_of("AutoHotkey.Script.UNICODE").len(), 1);
        assert_eq!(the_classes_of("AutoHotkey2.Application").len(), 1);
        assert_eq!(the_classes_of("AutoHotkey2.Script").len(), 1);
        assert!(the_classes_of("AutoHotkey3.Nothing").is_empty());
    }
}
