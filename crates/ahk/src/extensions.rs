//! The names that the tree carries beside the dialect of v2.0.19.
//!
//! KeySharp speaks a dialect of its own: the AutoHotkey v2.1-alpha, and
//! beside it a set of names that are its own -- the members of the classes
//! of AutoHotkey that it adds, the functions of its `Ks` module and the
//! accessors of it. The tree speaks that dialect behind the `--dialect=ks`,
//! and this module is the table of the names of it.
//!
//! The dialect of v2.0.19 stays pure. A script that does not ask for the
//! `ks` sees the surface of the v2.0.19 and nothing else: a name that is
//! here is not in the surface of the v2.0.19, and the tree does not put it
//! there. The plan of the audit says the same
//! (`egm-review/keysharp-audit/plan-to-surpass-features.md`, guardrail 2):
//! the contract of the v2.0.19 stays pure, and a new name goes in the
//! extension namespace.
//!
//! The members are measured on the documentation of KeySharp
//! (`Keysharp/docs/reference.md`), which says what each one answers and
//! what it does with the index it starts at.

/// The members of the classes of AutoHotkey that the `ks` dialect adds.
///
/// The pair is the class and the member, both in the spelling of the lower
/// case, the way the table of the classes of the tree carries them.
pub const MEMBERS: &[(&str, &str)] = &[
    ("array", "contains"),
    ("array", "filter"),
    ("array", "findindex"),
    ("array", "indexof"),
    ("array", "join"),
    ("array", "map"),
    ("array", "remove"),
    ("array", "sort"),
    ("array", "tostring"),
    ("map", "tostring"),
    ("func", "isclosure"),
    ("func", "ismethod"),
    ("func", "params"),
    ("file", "flush"),
    ("scriptprocess", "hasexited"),
    ("scriptprocess", "isexited"),
    ("scriptprocess", "exitcode"),
    ("scriptprocess", "exittime"),
    ("scriptprocess", "kill"),
    ("scriptprocess", "stdout"),
    ("scriptprocess", "stderr"),
    ("scriptprocess", "stdin"),
    // The messaging of the scripts, the ones KeySharp v0.0.0.19 adds: the
    // ScriptProcess inherits the members of the Script class.
    ("scriptprocess", "pid"),
    ("scriptprocess", "name"),
    ("scriptprocess", "fullpath"),
    ("scriptprocess", "send"),
    ("scriptprocess", "post"),
    ("scriptprocess", "exit"),
    ("script", "pid"),
    ("script", "name"),
    ("script", "fullpath"),
    ("script", "isexited"),
    ("script", "send"),
    ("script", "post"),
    ("script", "exit"),
    ("script", "running"),
    ("script", "onmessage"),
    ("script", "callbacks"),
    ("task", "status"),
    ("task", "ispending"),
    ("task", "issucceeded"),
    ("task", "isfailed"),
    ("task", "result"),
    ("task", "error"),
    ("task", "wait"),
    ("varref", "empty"),
    ("module", "import"),
    ("module", "__enum"),
    ("struct", "at"),
    ("string", "startswith"),
    ("string", "endswith"),
    ("inputhook", "beforehotkeys"),
    ("inputhook", "bufferlengthmax"),
    ("inputhook", "endcharmode"),
    ("inputhook", "onmousedown"),
    ("inputhook", "onmousemove"),
    ("inputhook", "onmouseup"),
    ("inputhook", "transcribemodifiedkeys"),
    ("inputhook", "visiblemousemove"),
    ("thread", "id"),
    ("thread", "index"),
    ("thread", "isactive"),
    ("thread", "kind"),
    ("thread", "elapsed"),
    ("thread", "priority"),
    ("thread", "allowtimers"),
    ("thread", "critical"),
    ("thread", "paused"),
    ("thread", "isinterruptible"),
    ("thread", "underlying"),
    ("thread", "exitcode"),
    ("thread", "exit"),
];

/// The members the `ks` dialect adds, with the class, the name in the
/// spelling of the dialect and the number of the parameters: the smallest
/// and the largest.
///
/// The numbers are the ones of the documentation of KeySharp: every member
/// of this block takes none, and the members of the `Array` are the ones
/// the tables above already carry.
const THE_METHODS: &[(&str, &str, &str, i64, i64)] = &[
    ("array", "contains", "Contains", 1, 1),
    ("array", "filter", "Filter", 1, 2),
    ("array", "findindex", "FindIndex", 1, 2),
    ("array", "indexof", "IndexOf", 1, 2),
    ("array", "join", "Join", 0, 1),
    ("array", "map", "Map", 1, 2),
    ("array", "remove", "Remove", 0, 1),
    ("array", "sort", "Sort", 1, 1),
    ("array", "tostring", "ToString", 0, 0),
    ("map", "tostring", "ToString", 0, 0),
    ("func", "isclosure", "IsClosure", 0, 0),
    ("func", "ismethod", "IsMethod", 0, 0),
    ("func", "params", "Params", 0, 0),
    ("file", "flush", "Flush", 0, 0),
    ("thread", "id", "Id", 0, 0),
    ("thread", "index", "Index", 0, 0),
    ("thread", "isactive", "IsActive", 0, 0),
    ("thread", "kind", "Kind", 0, 0),
    ("thread", "elapsed", "Elapsed", 0, 0),
    ("thread", "priority", "Priority", 0, 0),
    ("thread", "allowtimers", "AllowTimers", 0, 0),
    ("thread", "critical", "Critical", 0, 0),
    ("thread", "paused", "Paused", 0, 0),
    ("thread", "isinterruptible", "IsInterruptible", 0, 0),
    ("thread", "underlying", "Underlying", 0, 0),
    ("thread", "exitcode", "ExitCode", 0, 0),
    ("thread", "exit", "Exit", 0, 1),
    ("struct", "at", "At", 1, 1),
    ("scriptprocess", "kill", "Kill", 0, 0),
    ("string", "startswith", "StartsWith", 1, 2),
    ("string", "endswith", "EndsWith", 1, 2),
];

/// Whether the `ks` dialect adds the member to the class.
///
/// The class and the member are the ones the script wrote, and the answer
/// does not care about the case.
pub fn carries_the_member(class: &str, member: &str) -> bool {
    let class = class.to_lowercase();
    let member = member.to_lowercase();
    MEMBERS
        .iter()
        .any(|(owner, name)| *owner == class && *name == member)
}

/// The member of the `ks` extensions that a class answers, with the name in
/// the spelling of the dialect and the numbers of the parameters.
///
/// The class and the member are the ones the script wrote, and the answer
/// does not care about the case. `None` is the answer for a member that the
/// extensions do not add, and for a class they do not touch.
pub fn the_method_of(class: &str, member: &str) -> Option<(&'static str, i64, i64)> {
    let class = class.to_lowercase();
    let member = member.to_lowercase();
    THE_METHODS
        .iter()
        .find(|(owner, name, _, _, _)| *owner == class && *name == member)
        .map(|(_, _, spelled, min, max)| (*spelled, *min, *max))
        // The v2.1 puts `Props` on the prototype of `Any`, and a plain
        // object of the tree is an `Object`. The dialect has already
        // decided whether the member is carried.
        .or_else(|| {
            if class == "object" && member == "props" {
                Some(("Props", 0, 0))
            } else {
                None
            }
        })
}

/// The accessors of the `Ks` module that the tree answers, in the lower
/// case without the `A_` prefix, the way the table of the built-in
/// variables of the tree carries a name.
///
/// The four of them are the ones the tree can answer honestly on every
/// machine: the two clocks read the clock of the machine, and the two
/// spellings are the ones the platform writes. The rest of the accessors
/// of KeySharp ask for a state the tree does not keep yet, and they are
/// not in the table until they answer.
pub const VARIABLES: &[&str] = &[
    "nowms",
    "hotif",
    "timers",
    "realthread",
    "nowutcms",
    "dirseparator",
    "newline",
    // The defaults of the hotstrings, the ones the KeySharp manager starts
    // with and the ones the documentation of AHK names.
    "defaulthotstringcasesensitive",
    "defaulthotstringconformtocase",
    "defaulthotstringdetectwheninsideword",
    "defaulthotstringdobackspace",
    "defaulthotstringdoreset",
    "defaulthotstringendcharrequired",
    "defaulthotstringendchars",
    "defaulthotstringkeydelay",
    "defaulthotstringnomouse",
    "defaulthotstringomitendchar",
    "defaulthotstringpriority",
    "defaulthotstringsendmode",
    "defaulthotstringsendraw",
    // The settings of the hotkeys and the threads, read out of the
    // defaults KeySharp starts with.
    "clipboardtimeout",
    "hotiftimeout",
    "maxthreads",
    "maxthreadsbuffer",
    "maxthreadsperhotkey",
    "peekfrequency",
    "persistent",
    "winactivateforce",
    "notrayicon",
    // The machine and the build.
    "osarch",
    "processarch",
    "ostype",
    "ksversion",
    "kscorepath",
    "guitheme",
    // The two booleans, the thread of the script, the two hooks and the
    // value of the last `Loop Reg`.
    "true",
    "false",
    "thread",
    "keybdhookinstalled",
    "mousehookinstalled",
    "loopregvalue",
    // The debugger and the modules, the ones KeySharp v0.0.0.19 adds: the
    // name of the attached DBGp debugger (none on this runtime), the module
    // of the active context, and the map of every module object.
    "debuggername",
    "thismodule",
    "modules",
];

/// The variables the v2.1 adds beside the table of the v2.0.33.
///
/// Measured on the documentation of v2.1-alpha.39: `A_HotIf` is the
/// condition of the last `HotIf`, and the two hook variables say whether
/// the keyboard and the mouse hooks are installed. The tree keeps the
/// first one and answers zero for the two hooks, which is the state of
/// this runtime.
pub const V2_1_VARIABLES: &[&str] = &[
    "hotif",
    "keybdhookinstalled",
    "mousehookinstalled",
];

/// Whether the v2.1 carries the variable of this name.
/// Requires the `A_` prefix so bare user variables (`hotif`, `keybdhookinstalled`,
/// `mousehookinstalled`) do not collide with built-ins.
pub fn carries_the_variable_v2_1(name: &str) -> bool {
    let lowered = name.to_lowercase();
    let Some(bare) = lowered.strip_prefix("a_") else {
        return false;
    };
    V2_1_VARIABLES.contains(&bare)
}

/// Whether the `ks` dialect carries the variable of this name.
/// Requires the `A_` prefix (except `True` and `False`) so bare user variables
/// (`newline`, `timers`, `dirseparator`, `modules`, ...) do not collide with built-ins.
pub fn carries_the_variable(name: &str) -> bool {
    let lowered = name.to_lowercase();
    if matches!(lowered.as_str(), "true" | "false") {
        return true;
    }
    let Some(bare) = lowered.strip_prefix("a_") else {
        return false;
    };
    VARIABLES.contains(&bare)
}

/// The rows of the surface that the `ks` dialect adds to the surface of the
/// v2.0.19.
///
/// The shape of a row is the one of the table of the v2: the kind, the
/// class, the name, and the columns the kinds after the method do not use.
/// The variables carry the `A_` prefix, because that is the spelling the
/// scripts write and the one the audit reads; the state of every row is
/// answered at the run, the way the state of a name of the v2 is.
pub const SURFACE_ROWS: &str = concat!(
    "method\tArray\tContains\t\t\t\n",
    "method\tArray\tFilter\t\t\t\n",
    "method\tArray\tFindIndex\t\t\t\n",
    "method\tArray\tIndexOf\t\t\t\n",
    "method\tArray\tJoin\t\t\t\n",
    "method\tArray\tMap\t\t\t\n",
    "method\tArray\tRemove\t\t\t\n",
    "method\tArray\tSort\t\t\t\n",
    "method\tArray\tToString\t\t\t\n",
    "method\tMap\tToString\t\t\t\n",
    "method\tFunc\tIsClosure\t\t\t\n",
    "method\tFunc\tIsMethod\t\t\t\n",
    "method\tFunc\tParams\t\t\t\n",
    "method\tFile\tFlush\t\t\t\n",
    "variable\t\tA_DirSeparator\t\t\t\n",
    "variable\t\tA_NewLine\t\t\t\n",
    "variable\t\tA_NowMs\t\t\t\n",
    "variable\t\tA_HotIf\t\t\t\n",
    "variable\t\tA_Timers\t\t\t\n",
    "variable\t\tA_RealThread\t\t\t\n",
    "variable\t\tA_NowUTCMs\t\t\t\n",
    "class\t\tThread\t\t\t\n",
    "method\tThread\tId\t\t\t\n",
    "method\tThread\tIndex\t\t\t\n",
    "method\tThread\tIsActive\t\t\t\n",
    "method\tThread\tKind\t\t\t\n",
    "method\tThread\tElapsed\t\t\t\n",
    "method\tThread\tPriority\t\t\t\n",
    "method\tThread\tAllowTimers\t\t\t\n",
    "method\tThread\tCritical\t\t\t\n",
    "method\tThread\tPaused\t\t\t\n",
    "method\tThread\tIsInterruptible\t\t\t\n",
    "method\tThread\tUnderlying\t\t\t\n",
    "method\tThread\tExitCode\t\t\t\n",
    "method\tThread\tExit\t\t\t\n",
    "method\tInputHook\tBeforeHotkeys\t\t\t\n",
    "method\tString\tStartsWith\t\t\t\n",
    "method\tString\tEndsWith\t\t\t\n",
    "class\t\tScriptProcess\t\t\t\n",
    "method\tScriptProcess\tHasExited\t\t\t\n",
    "method\tScriptProcess\tExitCode\t\t\t\n",
    "method\tScriptProcess\tExitTime\t\t\t\n",
    "method\tScriptProcess\tKill\t\t\t\n",
    "method\tScriptProcess\tStdOut\t\t\t\n",
    "method\tScriptProcess\tStdErr\t\t\t\n",
    "method\tScriptProcess\tStdIn\t\t\t\n",
    "method\tInputHook\tBufferLengthMax\t\t\t\n",
    "method\tInputHook\tEndCharMode\t\t\t\n",
    "method\tInputHook\tOnMouseDown\t\t\t\n",
    "method\tInputHook\tOnMouseMove\t\t\t\n",
    "method\tInputHook\tOnMouseUp\t\t\t\n",
    "method\tInputHook\tTranscribeModifiedKeys\t\t\t\n",
    "method\tInputHook\tVisibleMouseMove\t\t\t\n",
    "variable\t\tA_ClipboardTimeout\t\t\t\n",
    "variable\t\tA_DefaultHotstringCaseSensitive\t\t\t\n",
    "variable\t\tA_DefaultHotstringConformToCase\t\t\t\n",
    "variable\t\tA_DefaultHotstringDetectWhenInsideWord\t\t\t\n",
    "variable\t\tA_DefaultHotstringDoBackspace\t\t\t\n",
    "variable\t\tA_DefaultHotstringDoReset\t\t\t\n",
    "variable\t\tA_DefaultHotstringEndCharRequired\t\t\t\n",
    "variable\t\tA_DefaultHotstringEndChars\t\t\t\n",
    "variable\t\tA_DefaultHotstringKeyDelay\t\t\t\n",
    "variable\t\tA_DefaultHotstringNoMouse\t\t\t\n",
    "variable\t\tA_DefaultHotstringOmitEndChar\t\t\t\n",
    "variable\t\tA_DefaultHotstringPriority\t\t\t\n",
    "variable\t\tA_DefaultHotstringSendMode\t\t\t\n",
    "variable\t\tA_DefaultHotstringSendRaw\t\t\t\n",
    "variable\t\tA_GuiTheme\t\t\t\n",
    "variable\t\tA_HotIfTimeout\t\t\t\n",
    "variable\t\tA_KsCorePath\t\t\t\n",
    "variable\t\tA_KsVersion\t\t\t\n",
    "variable\t\tA_MaxThreads\t\t\t\n",
    "variable\t\tA_MaxThreadsBuffer\t\t\t\n",
    "variable\t\tA_MaxThreadsPerHotkey\t\t\t\n",
    "variable\t\tA_NoTrayIcon\t\t\t\n",
    "variable\t\tA_OSArch\t\t\t\n",
    "variable\t\tA_OSType\t\t\t\n",
    "variable\t\tA_PeekFrequency\t\t\t\n",
    "variable\t\tA_Persistent\t\t\t\n",
    "variable\t\tA_ProcessArch\t\t\t\n",
    "variable\t\tA_WinActivateForce\t\t\t\n",
    "variable\t\tA_KeybdHookInstalled\t\t\t\n",
    "variable\t\tA_LoopRegValue\t\t\t\n",
    "variable\t\tA_MouseHookInstalled\t\t\t\n",
    "variable\t\tA_Thread\t\t\t\n",
    "variable\t\tFalse\t\t\t\n",
    "variable\t\tTrue\t\t\t\n",
    "function\t\tProps\t\t\t\n",
    "function\t\tCompileScript\t\t\t\n",
    "function\t\tGetKeyInfo\t\t\t\n",
    "function\t\tObjCreateWithDataPtr\t\t\t\n",
    "function\t\tObjGetDataPtr\t\t\t\n",
    "function\t\tObjGetDataSize\t\t\t\n",
    "function\t\tObjSetDataPtr\t\t\t\n",
    "function\t\tShowDebug\t\t\t\n",
    "function\t\tMail\t\t\t\n",
    "function\t\tRunScript\t\t\t\n",
    "method\tStruct\tAt\t\t\t\n",
    "function\t\tGetKeyboardLayout\t\t\t\n",
    "function\t\tClipCursor\t\t\t\n",
    "function\t\tWinFromPoint\t\t\t\n",
    "function\t\tWinGetAlwaysOnTop\t\t\t\n",
    "function\t\tWinGetEnabled\t\t\t\n",
    "function\t\tWinGetCapability\t\t\t\n",
    "function\t\tThrow\t\t\t\n",
    "function\t\tIsComponentAvailable\t\t\t\n",
    "function\t\tValidateScript\t\t\t\n",
    "function\t\tRequestCapabilities\t\t\t\n",
    "class\t\tVarRef\t\t\t\n",
    "method\tVarRef\tEmpty\t\t\t\n",
    "class\t\tPropRef\t\t\t\n",
    "class\t\tArgumentError\t\t\t\n",
    "class\t\tUnsupportedError\t\t\t\n",
    "method\tPropRef\tTarget\t\t\t\n",
    "method\tPropRef\tArgs\t\t\t\n",
    "class\t\tInt8\t\t\t\n",
    "class\t\tUInt8\t\t\t\n",
    "class\t\tInt16\t\t\t\n",
    "class\t\tUInt16\t\t\t\n",
    "class\t\tInt32\t\t\t\n",
    "class\t\tUInt32\t\t\t\n",
    "class\t\tInt64\t\t\t\n",
    "class\t\tIntPtr\t\t\t\n",
    "class\t\tFloat32\t\t\t\n",
    "class\t\tFloat64\t\t\t\n",
    "class\t\tStruct\t\t\t\n",
    "function\t\tATan2\t\t\t\n",
    "function\t\tSinh\t\t\t\n",
    "function\t\tCosh\t\t\t\n",
    "function\t\tTanh\t\t\t\n",
    "function\t\tRandomSeed\t\t\t\n",
    "function\t\tReplaceLineEndings\t\t\t\n",
    "function\t\tFileFullPath\t\t\t\n",
    "function\t\tFileCreateTemp\t\t\t\n",
    "function\t\tOutputDebugLine\t\t\t\n",
    "function\t\tCollect\t\t\t\n",
    // The ones KeySharp v0.0.0.19 adds: the clearing of the debug tab, the
    // name of the debugger, the module objects and the import at run time,
    // the `Timer` of the timers, and the `IsExited` of the process.
    "function\t\tClearDebug\t\t\t\n",
    "variable\t\tA_DebuggerName\t\t\t\n",
    "variable\t\tA_ThisModule\t\t\t\n",
    "variable\t\tA_Modules\t\t\t\n",
    "class\t\tTimer\t\t\t\n",
    "method\tTimer\tCallback\t\t\t\n",
    "method\tTimer\tPeriod\t\t\t\n",
    "method\tTimer\tPriority\t\t\t\n",
    "method\tTimer\tRealThread\t\t\t\n",
    "method\tTimer\tElapsed\t\t\t\n",
    "method\tTimer\tInProgress\t\t\t\n",
    "method\tTimer\tEndReason\t\t\t\n",
    "method\tScriptProcess\tIsExited\t\t\t\n",
    "method\tModule\tImport\t\t\t\n",
    // The messaging of the scripts, the ones KeySharp v0.0.0.19 adds.
    "class\t\tScript\t\t\t\n",
    "method\tScript\tPID\t\t\t\n",
    "method\tScript\tName\t\t\t\n",
    "method\tScript\tFullPath\t\t\t\n",
    "method\tScript\tIsExited\t\t\t\n",
    "method\tScript\tSend\t\t\t\n",
    "method\tScript\tPost\t\t\t\n",
    "method\tScript\tExit\t\t\t\n",
    "method\tScript\tRunning\t\t\t\n",
    "method\tScript\tOnMessage\t\t\t\n",
    "method\tScript\tCallbacks\t\t\t\n",
    "class\t\tTask\t\t\t\n",
    "method\tTask\tStatus\t\t\t\n",
    "method\tTask\tIsPending\t\t\t\n",
    "method\tTask\tIsSucceeded\t\t\t\n",
    "method\tTask\tIsFailed\t\t\t\n",
    "method\tTask\tResult\t\t\t\n",
    "method\tTask\tError\t\t\t\n",
    "method\tTask\tWait\t\t\t\n",
    "function\t\tAwait\t\t\t\n",
    "method\tScriptProcess\tPID\t\t\t\n",
    "method\tScriptProcess\tName\t\t\t\n",
    "method\tScriptProcess\tFullPath\t\t\t\n",
    "method\tScriptProcess\tSend\t\t\t\n",
    "method\tScriptProcess\tPost\t\t\t\n",
    "method\tScriptProcess\tExit\t\t\t\n",
);

/// The rows of the surface that the v2.1 dialect adds to the surface of the
/// v2.0.33.
///
/// The v2.1 keeps the names of the v2 and adds the function form of `Throw`
/// (alpha.39). The statement of the same name is unchanged: the words that
/// begin a statement are not names of the surface. The row lives here and
/// not in the table of the v2 so that the surface of the v2 stays the 843
/// entries of the 2.0.33, and the one of the v2.1 says what the gate adds.
pub const V2_1_SURFACE_ROWS: &str = concat!(
    "function\t\tThrow\t\t\t\n",
    "function\t\tProps\t\t\t\n",
    "function\t\tDefineProp\t\t\t\n",
    "method\tObject\tProps\t\t\t\n",
    "variable\t\tA_HotIf\t\t\t\n",
    "variable\t\tA_KeybdHookInstalled\t\t\t\n",
    "variable\t\tA_MouseHookInstalled\t\t\t\n",
    "function\t\tATan2\t\t\t\n",
    "function\t\tWinGetAlwaysOnTop\t\t\t\n",
    "function\t\tWinGetEnabled\t\t\t\n",
    "class\t\tModule\t\t\t\n",
    "class\t\tStruct\t\t\t\n",
    "class\t\tInt8\t\t\t\n",
    "class\t\tUInt8\t\t\t\n",
    "class\t\tInt16\t\t\t\n",
    "class\t\tUInt16\t\t\t\n",
    "class\t\tInt32\t\t\t\n",
    "class\t\tUInt32\t\t\t\n",
    "class\t\tInt64\t\t\t\n",
    "class\t\tIntPtr\t\t\t\n",
    "class\t\tFloat32\t\t\t\n",
    "class\t\tFloat64\t\t\t\n",
    "class\t\tPropRef\t\t\t\n",
    "class\t\tVarRef\t\t\t\n",
    "function\t\tObjCreateWithDataPtr\t\t\t\n",
    "function\t\tObjGetDataPtr\t\t\t\n",
    "function\t\tObjGetDataSize\t\t\t\n",
    "function\t\tObjSetDataPtr\t\t\t\n",
    "method\tError\tShow\t\t\t\n",
    "method\tGui\tOnMessage\t\t\t\n",
    "method\tGui\tFontHandle\t\t\t\n",
    "method\tGui.Control\tOnMessage\t\t\t\n",
    "method\tGui.Edit\tSetCue\t\t\t\n",
    "method\tGui.ComboBox\tSetCue\t\t\t\n",
);

/// The functions the `ks` dialect adds beside the table of the v2.0.19.
///
/// They are the functions of the `Ks` module of KeySharp that the tree can
/// answer honestly on every machine: the four of the mathematics and the
/// three of the text and the paths are pure, and the three that touch the
/// machine ask the desktop. The rest of the module -- the ones that need a
/// network, a mailer, a compiler of scripts or a component of Windows --
/// is not in the table until it answers, the rule of the tree being that a
/// name in the table answers or refuses with the reason.
/// The functions the v2.1 dialect adds beside the table of the v2.0.33.
///
/// The handler is the one of the KeySharp extension: the value is thrown,
/// and the caller of the built-in takes the failure with it. The same
/// handler serves the function of the v2.1 and the one of the ks; the two
/// gates only decide whether the name is in the dialect at all.
pub static V2_1_BUILTINS: &[crate::builtins::Builtin] = &[
    crate::builtins::Builtin {
        name: "Throw",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_throw,
    },
    crate::builtins::Builtin {
        name: "Props",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_props,
    },
    // The row of the v2 has one required parameter, the way the binary
    // has it. The v2.1 allows the omission, and the handler answers
    // "unset" then.
    crate::builtins::Builtin {
        name: "Type",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::type_of,
    },
    crate::builtins::Builtin {
        name: "DefineProp",
        kind: crate::builtins::BuiltinKind::Function,
        min: 3,
        max: 3,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_define_prop,
    },
    // The three names below are in the table of KeySharp as well. The
    // handlers are the same ones: the two dialects only decide whether the
    // name is carried at all.
    crate::builtins::Builtin {
        name: "ATan2",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_atan2,
    },
    crate::builtins::Builtin {
        name: "WinGetAlwaysOnTop",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_win_get_always_on_top,
    },
    crate::builtins::Builtin {
        name: "WinGetEnabled",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_win_get_enabled,
    },
    crate::builtins::Builtin {
        name: "ControlGetPos",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 9,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::control_get_pos,
    },
    crate::builtins::Builtin {
        name: "ControlMove",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 9,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::control_move,
    },
    crate::builtins::Builtin {
        name: "ListViewGetContent",
        kind: crate::builtins::BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::list_view_get_content,
    },
    crate::builtins::Builtin {
        name: "MenuSelect",
        kind: crate::builtins::BuiltinKind::Command,
        min: 3,
        max: 11,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::menu_select,
    },
    crate::builtins::Builtin {
        name: "MouseClickDrag",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 7,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::mouse_click_drag,
    },
    crate::builtins::Builtin {
        name: "ObjCreateWithDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::v21_obj_create_with_data_ptr,
    },
    crate::builtins::Builtin {
        name: "ObjGetDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_obj_get_data_ptr,
    },
    crate::builtins::Builtin {
        name: "ObjGetDataSize",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_obj_get_data_size,
    },
    crate::builtins::Builtin {
        name: "ObjSetDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::v21_obj_set_data_ptr,
    },
    // The v2.1 `HotIf` answers the previous condition and can be called as
    // a function, the way the command of the older table cannot.
    crate::builtins::Builtin {
        name: "HotIf",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::hotkeys::hotif,
    },
    // The v2.1 allows the X and Y output parameters of the two searches to
    // be left out; the shims give the handlers the empty references.
    crate::builtins::Builtin {
        name: "PixelSearch",
        kind: crate::builtins::BuiltinKind::Function,
        min: 5,
        max: 8,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Reference,
            crate::builtins::Parameter::Reference,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::v21_pixel_search,
    },
    crate::builtins::Builtin {
        name: "ImageSearch",
        kind: crate::builtins::BuiltinKind::Function,
        min: 5,
        max: 8,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Reference,
            crate::builtins::Parameter::Reference,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::v21_image_search,
    },
    // The v2.1 reads the leading modifier letters of the shortcut key and
    // gives the shell a combination that carries them.
    crate::builtins::Builtin {
        name: "FileCreateShortcut",
        kind: crate::builtins::BuiltinKind::Command,
        min: 2,
        max: 9,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_file_create_shortcut,
    },
    // The v2.1 puts the icon of `TraySetIcon` on the main window too.
    crate::builtins::Builtin {
        name: "TraySetIcon",
        kind: crate::builtins::BuiltinKind::Command,
        min: 0,
        max: 3,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_tray_set_icon,
    },
    // The v2.1 accepts an optional file name for `Edit`; the v2 takes none.
    // The shim hands the name to the desktop's editor-open facility, or the
    // script of the run when the name is left out.
    crate::builtins::Builtin {
        name: "Edit",
        kind: crate::builtins::BuiltinKind::Command,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_edit,
    },
    // The v2.1 accepts a callback in place of the text of the replacement.
    // The arity is the one of the v2, and the handler tells the two apart by
    // the value of the third parameter.
    crate::builtins::Builtin {
        name: "RegExReplace",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Reference,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::v21_regex_replace,
    },
    // The v2.1 accepts an array of types as the third argument of a
    // `CallbackCreate`. The arity is the one of the v2 and the handler
    // tells the two forms apart by the value of that argument.
    crate::builtins::Builtin {
        name: "CallbackCreate",
        kind: crate::builtins::BuiltinKind::Command,
        min: 1,
        max: 3,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::v21_callback_create,
    },
];

/// The functions the `ks` dialect adds beside the table of the v2.0.19.
pub static KS_BUILTINS: &[crate::builtins::Builtin] = &[
    crate::builtins::Builtin {
        name: "ATan2",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_atan2,
    },
    crate::builtins::Builtin {
        name: "Sinh",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_hyperbolic,
    },
    crate::builtins::Builtin {
        name: "Cosh",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 1,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_hyperbolic,
    },
    crate::builtins::Builtin {
        name: "Tanh",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 2,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_hyperbolic,
    },
    crate::builtins::Builtin {
        name: "RandomSeed",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_random_seed,
    },
    crate::builtins::Builtin {
        name: "ReplaceLineEndings",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_replace_line_endings,
    },
    crate::builtins::Builtin {
        name: "FileFullPath",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_file_full_path,
    },
    crate::builtins::Builtin {
        name: "FileCreateTemp",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: crate::builtins::ks_file_create_temp,
    },
    crate::builtins::Builtin {
        name: "OutputDebugLine",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_output_debug_line,
    },
    crate::builtins::Builtin {
        name: "Collect",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: crate::builtins::ks_collect,
    },
    crate::builtins::Builtin {
        name: "Throw",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_throw,
    },
    crate::builtins::Builtin {
        name: "Props",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_props,
    },
    crate::builtins::Builtin {
        name: "CompileScript",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_validate_script,
    },
    crate::builtins::Builtin {
        name: "GetKeyInfo",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_get_key_info,
    },
    crate::builtins::Builtin {
        name: "ObjCreateWithDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_obj_create_with_data_ptr,
    },
    crate::builtins::Builtin {
        name: "ObjGetDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_obj_get_data_ptr,
    },
    crate::builtins::Builtin {
        name: "ObjGetDataSize",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_obj_get_data_size,
    },
    crate::builtins::Builtin {
        name: "ObjSetDataPtr",
        kind: crate::builtins::BuiltinKind::Function,
        min: 2,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_obj_set_data_ptr,
    },
    crate::builtins::Builtin {
        name: "ShowDebug",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: crate::builtins::ks_show_debug,
    },
    crate::builtins::Builtin {
        name: "ClearDebug",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: crate::builtins::ks_clear_debug,
    },
    crate::builtins::Builtin {
        name: "Await",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_await,
    },
    crate::builtins::Builtin {
        name: "Mail",
        kind: crate::builtins::BuiltinKind::Function,
        min: 3,
        max: 4,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_mail,
    },
    crate::builtins::Builtin {
        name: "RunScript",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 6,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_run_script,
    },
    crate::builtins::Builtin {
        name: "GetKeyboardLayout",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[],
        handler: crate::builtins::ks_get_keyboard_layout,
    },
    crate::builtins::Builtin {
        name: "ClipCursor",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_clip_cursor,
    },
    crate::builtins::Builtin {
        name: "WinFromPoint",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 2,
        variant: 0,
        parameters: &[
            crate::builtins::Parameter::Value,
            crate::builtins::Parameter::Value,
        ],
        handler: crate::builtins::ks_win_from_point,
    },
    crate::builtins::Builtin {
        name: "WinGetAlwaysOnTop",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_win_get_always_on_top,
    },
    crate::builtins::Builtin {
        name: "WinGetEnabled",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 4,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_win_get_enabled,
    },
    crate::builtins::Builtin {
        name: "ControlGetPos",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 9,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::control_get_pos,
    },
    crate::builtins::Builtin {
        name: "ControlMove",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 9,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::control_move,
    },
    crate::builtins::Builtin {
        name: "ListViewGetContent",
        kind: crate::builtins::BuiltinKind::Command,
        min: 2,
        max: 6,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::list_view_get_content,
    },
    crate::builtins::Builtin {
        name: "MenuSelect",
        kind: crate::builtins::BuiltinKind::Command,
        min: 3,
        max: 11,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::menu_select,
    },
    crate::builtins::Builtin {
        name: "MouseClickDrag",
        kind: crate::builtins::BuiltinKind::Command,
        min: 5,
        max: 7,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::mouse_click_drag,
    },
    crate::builtins::Builtin {
        name: "WinGetCapability",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_win_get_capability,
    },
    crate::builtins::Builtin {
        name: "IsComponentAvailable",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_is_component_available,
    },
    crate::builtins::Builtin {
        name: "ValidateScript",
        kind: crate::builtins::BuiltinKind::Function,
        min: 1,
        max: 1,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_validate_script,
    },
    crate::builtins::Builtin {
        name: "RequestCapabilities",
        kind: crate::builtins::BuiltinKind::Function,
        min: 0,
        max: 255,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::builtins::ks_request_capabilities,
    },
    crate::builtins::Builtin {
        name: "EnvUpdate",
        kind: crate::builtins::BuiltinKind::Command,
        min: 0,
        max: 0,
        variant: 0,
        parameters: &[crate::builtins::Parameter::Value],
        handler: crate::v1::env_update,
    },
];
