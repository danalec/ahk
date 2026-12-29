#!/usr/bin/env python3
"""Executable audit registry and ahk-mcp pipeline_run orchestrator.

Tracks per-symbol review status, oracle parity evidence, test references, and
Rust handler source hashes across all six AHK dialects (`v1`, `v2`, `v2.1`,
`h1`, `h2`, `ks`), preventing stale documentation by failing checks when
surface items are missing or verified handlers drift in Rust code.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
SCRIPTS_DIR = REPO_ROOT / "scripts"
REF_DIR = REPO_ROOT / "crates" / "ahk" / "reference"
AUDIT_DIR = REF_DIR / "audit"
SRC_DIR = REPO_ROOT / "crates" / "ahk" / "src"
TESTS_DIR = REPO_ROOT / "crates" / "ahk" / "tests"

if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import surface_areas  # noqa: E402

AUDIT_COLUMNS = [
    "symbol",
    "kind",
    "class",
    "family",
    "min",
    "max",
    "status",
    "oracle",
    "test_ref",
    "handler_sha",
    "notes",
]

VALID_STATUSES = {"unreviewed", "verified", "bug", "host-only"}

DIALECT_SPECS: dict[str, dict[str, Any]] = {
    "v1": {
        "surface": "ahk-v1.1.37.02.surface.tsv",
        "rust_dialect": "v1",
        "mcp_interpreter": "v1",
        "oracle_label": "v1:1.1.37.02",
        "area_dialect": "v1",
        "h_filter": None,
    },
    "v2": {
        "surface": "ahk-v2.0.34.surface.tsv",
        "rust_dialect": "v2",
        "mcp_interpreter": "v2",
        "oracle_label": "v2:2.0.34",
        "area_dialect": "v2",
        "h_filter": None,
    },
    "v2.1": {
        "surface": "ahk-v2.1.surface.tsv",
        "rust_dialect": "v2.1",
        "mcp_interpreter": "v2.1",
        "oracle_label": "v2.1:2.1-alpha.40",
        "area_dialect": "v2.1",
        "h_filter": None,
    },
    "h1": {
        "surface": "ahk-h.surface.tsv",
        "rust_dialect": "h1",
        "mcp_interpreter": "h-v1",
        "oracle_label": "h-v1:1.1.37.02-H",
        "area_dialect": "v1",
        "h_filter": {"h1", "both"},
    },
    "h2": {
        "surface": "ahk-h.surface.tsv",
        "rust_dialect": "h2",
        "mcp_interpreter": "h-v2",
        "oracle_label": "h-v2:2.0-H",
        "area_dialect": "v2",
        "h_filter": {"h2", "both"},
    },
    "ks": {
        "surface": "ahk-ks.surface.tsv",
        "rust_dialect": "ks",
        "mcp_interpreter": "keysharp",
        "oracle_label": "keysharp:0.0.0.19",
        "area_dialect": "ks",
        "h_filter": None,
    },
}

CLASS_MODULE_MAP = {
    "Array": "classes/array.rs",
    "Buffer": "classes/buffer.rs",
    "ClipboardAll": "classes/clipboard.rs",
    "ComValue": "classes/comvalue.rs",
    "ComObject": "classes/comvalue.rs",
    "ComObjArray": "classes/comvalue.rs",
    "ComObjRef": "classes/comvalue.rs",
    "Enumerator": "classes/enumerator.rs",
    "Error": "classes/error.rs",
    "MemoryError": "classes/error.rs",
    "OSError": "classes/error.rs",
    "TargetError": "classes/error.rs",
    "TimeoutError": "classes/error.rs",
    "IndexError": "classes/error.rs",
    "MemberError": "classes/error.rs",
    "MethodError": "classes/error.rs",
    "PropertyError": "classes/error.rs",
    "UnsetError": "classes/error.rs",
    "UnsetItemError": "classes/error.rs",
    "ValueError": "classes/error.rs",
    "ZeroDivisionError": "classes/error.rs",
    "File": "classes/file.rs",
    "Func": "classes/func.rs",
    "BoundFunc": "classes/func.rs",
    "Closure": "classes/func.rs",
    "Gui": "classes/gui.rs",
    "Hotkey": "classes/hotkey.rs",
    "InputHook": "classes/inputhook.rs",
    "JSON": "classes/json.rs",
    "KeyInfo": "classes/keyinfo.rs",
    "Map": "classes/map.rs",
    "Menu": "classes/menu.rs",
    "MenuBar": "classes/menu.rs",
    "Module": "classes/module.rs",
    "ObjByRef": "classes/objbyref.rs",
    "PropRef": "classes/propref.rs",
    "RealThread": "classes/realthread.rs",
    "RegExMatchInfo": "classes/regexmatchinfo.rs",
    "Script": "classes/script.rs",
    "ScriptProcess": "classes/scriptprocess.rs",
    "Task": "classes/task.rs",
    "Thread": "classes/thread.rs",
    "Timer": "classes/timer.rs",
    "VarRef": "classes/varref.rs",
    "Typed": "classes/typed.rs",
    "Struct": "h/struct_object.rs",
}

# Built-ins/commands/classes that mutate OS/filesystem/input/GUI/clipboard state
# or block interactively and must never be invoked inside automated headless batches.
UNSAFE_SIDE_EFFECT_NAMES = {
    "addfile",
    "addscript",
    "ahkassign",
    "ahkdllexec",
    "ahkexec",
    "ahkexecuteline",
    "ahkfindfunc",
    "ahkfindlabel",
    "ahkfunction",
    "ahkgetvar",
    "ahklabel",
    "ahkpause",
    "ahkpostfunction",
    "ahkready",
    "ahkthread",
    "binrun",
    "blockinput",
    "callbackcreate",
    "callbackfree",
    "click",
    "clipwait",
    "comcall",
    "comobjactive",
    "comobjconnect",
    "comobjcreate",
    "comobjdll",
    "comobject",
    "comobjget",
    "control",
    "controlchooseindex",
    "controlchoosestring",
    "controlclick",
    "controlfocus",
    "controlget",
    "controlhide",
    "controlhidedropdown",
    "controlmove",
    "controlsend",
    "controlsendtext",
    "controlsetchecked",
    "controlsettext",
    "controlshow",
    "controlshowdropdown",
    "createscript",
    "critical",
    "dircopy",
    "dircreate",
    "dirdelete",
    "dirmove",
    "dirselect",
    "dllcall",
    "download",
    "driveeject",
    "drivelock",
    "drivesetlabel",
    "driveunlock",
    "dynacall",
    "dynarun",
    "edit",
    "editpaste",
    "envset",
    "envupdate",
    "exit",
    "exitapp",
    "fileappend",
    "filecopy",
    "filecopydir",
    "filecreatedir",
    "filecreateshortcut",
    "filedelete",
    "fileinstall",
    "filemove",
    "filemovedir",
    "fileopen",
    "filerecycle",
    "filerecycleempty",
    "fileremovedir",
    "filereplace",
    "fileselect",
    "fileselectfile",
    "fileselectfolder",
    "filesetattrib",
    "filesettime",
    "groupactivate",
    "groupadd",
    "groupclose",
    "groupdeactivate",
    "gui",
    "guicontrol",
    "hotkey",
    "hotif",
    "hotifwinactive",
    "hotifwinexist",
    "hotifwinnotactive",
    "hotifwinnotexist",
    "hotstring",
    "il_add",
    "il_create",
    "il_destroy",
    "imagesearch",
    "inidelete",
    "iniwrite",
    "inputbox",
    "inputhook",
    "installkeybdhook",
    "installmousehook",
    "keyhistory",
    "keywait",
    "listlines",
    "listhotkeys",
    "listvars",
    "menu",
    "mouseclick",
    "mouseclickdrag",
    "mousemove",
    "msgbox",
    "numput",
    "outputdebug",
    "pause",
    "persistent",
    "pixelgetcolor",
    "pixelsearch",
    "postmessage",
    "regcreatekey",
    "processclose",
    "processsetpriority",
    "processwait",
    "processwaitclose",
    "progress",
    "regdelete",
    "regdeletekey",
    "regwrite",
    "reload",
    "rtlmovememory",
    "run",
    "runas",
    "runwait",
    "send",
    "sendevent",
    "sendinput",
    "sendlevel",
    "sendmessage",
    "sendplay",
    "sendraw",
    "sendtext",
    "setcapslockstate",
    "setnumlockstate",
    "setscrolllockstate",
    "settimer",
    "setworkingdir",
    "shutdown",
    "sleep",
    "soundbeep",
    "soundplay",
    "soundset",
    "soundsetmute",
    "soundsetvolume",
    "splashimage",
    "splashtextoff",
    "splashtexton",
    "statusbargettext",
    "statusbarwait",
    "suspend",
    "thread",
    "threadcall",
    "tooltip",
    "trayseticon",
    "traytip",
    "urldownloadtofile",
    "winactivate",
    "winactivatebottom",
    "winclose",
    "winhide",
    "winkill",
    "winmaximize",
    "winminimize",
    "winminimizeall",
    "winminimizeallundo",
    "winmove",
    "winrestore",
    "winsetalwaysontop",
    "winsetenabled",
    "winsetexstyle",
    "winsetregion",
    "winsetstyle",
    "winsettitle",
    "winsettranscolor",
    "winsettransparent",
    "winshow",
    "winwait",
    "winwaitactive",
    "winwaitclose",
    "winwaitnotactive",
}

UNSAFE_CLASSES = {
    "Gui",
    "InputHook",
    "Menu",
    "MenuBar",
    "Hotkey",
    "Timer",
    "ClipboardAll",
    "Script",
    "ScriptProcess",
    "Task",
    "ComValue",
    "ComObject",
    "ComObjArray",
    "ComObjRef",
}

# Variables whose values naturally differ across machines/processes/clocks and are
# checked for type + non-emptiness instead of literal string equality.
HOST_DYNAMIC_VARS = {
    "a_ahkdir",
    "a_ahkpath",
    "a_ahkversion",
    "a_appdata",
    "a_appdatacommon",
    "a_args",
    "a_argsmap",
    "a_caretx",
    "a_carety",
    "a_clipboard",
    "a_computername",
    "a_comspec",
    "a_control",
    "a_cursor",
    "a_dd",
    "a_ddd",
    "a_dddd",
    "a_defaultgui",
    "a_desktop",
    "a_desktopcommon",
    "a_dlldir",
    "a_dllpath",
    "a_endchar",
    "a_eventinfo",
    "a_globalstruct",
    "a_guicontrol",
    "a_guiheight",
    "a_guiwidth",
    "a_guix",
    "a_guiy",
    "a_hour",
    "a_iconfile",
    "a_iconhidden",
    "a_iconnumber",
    "a_icontip",
    "a_initialworkingdir",
    "a_ipaddress1",
    "a_ipaddress2",
    "a_ipaddress3",
    "a_ipaddress4",
    "a_is64bitos",
    "a_isadmin",
    "a_language",
    "a_lasterror",
    "a_linefile",
    "a_linenumber",
    "a_mainthreadid",
    "a_mday",
    "a_min",
    "a_mm",
    "a_mmm",
    "a_mmmm",
    "a_modulehandle",
    "a_msec",
    "a_mydocuments",
    "a_now",
    "a_nowms",
    "a_nowutc",
    "a_nowutcms",
    "a_ostype",
    "a_osversion",
    "a_priorhotkey",
    "a_priorkey",
    "a_programfiles",
    "a_programs",
    "a_programscommon",
    "a_ptrsize",
    "a_screenheight",
    "a_screenwidth",
    "a_screendpi",
    "a_scriptdir",
    "a_scriptfullpath",
    "a_scripthwnd",
    "a_scriptname",
    "a_scriptstruct",
    "a_sec",
    "a_startmenu",
    "a_startmenucommon",
    "a_startup",
    "a_startupcommon",
    "a_temp",
    "a_thisfunc",
    "a_thishotkey",
    "a_thislabel",
    "a_thismenu",
    "a_thismenuitem",
    "a_thismenuitempos",
    "a_threadid",
    "a_tickcount",
    "a_timeidle",
    "a_timeidlekeyboard",
    "a_timeidlemouse",
    "a_timeidlephysical",
    "a_timesincepriorhotkey",
    "a_timesincethishotkey",
    "a_traymenu",
    "a_username",
    "a_wday",
    "a_windir",
    "a_workingdir",
    "a_yday",
    "a_year",
    "a_yweek",
    "a_yyyy",
    "clipboard",
    "comspec",
    "programfiles",
}

HOST_TYPE_ONLY_VARS = {
    "clipboard",
    "a_clipboard",
}

SYNTAX_KEYWORDS = {
    "throw",
    "isset",
    "else",
    "if",
    "loop",
    "for",
    "while",
    "until",
    "try",
    "catch",
    "finally",
    "return",
    "break",
    "continue",
    "goto",
    "gosub",
    "switch",
    "macro",
}

# Pure, deterministic edge-case probe expressions per symbol for v2 / v2.1 / h2.
SAFE_EDGE_PROBES_V2: dict[str, list[tuple[str, str]]] = {
    "Abs": [("neg", "Abs(-42)"), ("float", "Abs(-3.5)"), ("zero", "Abs(0)")],
    "Chr": [("ascii", "Chr(65)"), ("zero", "Chr(0) == ''"), ("bmp", "Ord(Chr(0x3042))")],
    "Format": [
        ("basic", 'Format("{2}-{1:03d}", 7, "ok")'),
        ("upper", 'Format("{:U}", "Abc")'),
        ("hex", 'Format("0x{:X}", 255)'),
        ("float", 'Format("{:.2f}", 3.14159)'),
    ],
    "ACos": [("one", "_Round4(ACos(1))"), ("half", "_Round4(ACos(0.5))"), ("oob", "ACos(2)")],
    "ASin": [("zero", "_Round4(ASin(0))"), ("half", "_Round4(ASin(0.5))"), ("oob", "ASin(2)")],
    "ATan": [("zero", "_Round4(ATan(0))"), ("one", "_Round4(ATan(1))"), ("neg", "_Round4(ATan(-1))")],
    "Ceil": [("pos", "Ceil(1.2)"), ("neg", "Ceil(-1.2)"), ("int", "Ceil(5)")],
    "Cos": [("zero", "_Round4(Cos(0))"), ("one", "_Round4(Cos(1))")],
    "Exp": [("zero", "_Round4(Exp(0))"), ("one", "_Round4(Exp(1))")],
    "Floor": [("pos", "Floor(1.8)"), ("neg", "Floor(-1.2)"), ("int", "Floor(5)")],
    "Ln": [("one", "_Round4(Ln(1))"), ("ten", "_Round4(Ln(10))"), ("zero_err", "Ln(0)"), ("neg_err", "Ln(-1)")],
    "Log": [("ten", "_Round4(Log(10))"), ("hundred", "_Round4(Log(100))"), ("zero_err", "Log(0)")],
    "Max": [("nums", "Max(3, -1, 10, 4.5)"), ("single", "Max(-7)"), ("str_err", 'Max(1, "abc")')],
    "Min": [("nums", "Min(3, -1, 10, 4.5)"), ("single", "Min(-7)")],
    "Mod": [("pos", "Mod(17, 5)"), ("neg_dvd", "Mod(-17, 5)"), ("float", "_Round4(Mod(5.5, 2))"), ("zero_div", "Mod(1, 0)")],
    "Random": [("range", "_RandomProbe()"), ("float_range", "_RandomFloatProbe()")],
    "Round": [
        ("int", "Round(3.5)"),
        ("neg", "Round(-3.5)"),
        ("digits2", "Round(3.14159, 2)"),
        ("neg_digits", "Round(1234, -2)"),
    ],
    "Sin": [("zero", "_Round4(Sin(0))"), ("one", "_Round4(Sin(1))")],
    "Sqrt": [("four", "Sqrt(4)"), ("zero", "Sqrt(0)"), ("neg_err", "Sqrt(-1)")],
    "Tan": [("zero", "_Round4(Tan(0))"), ("one", "_Round4(Tan(1))")],
    "InStr": [
        ("basic", 'InStr("hello world", "world")'),
        ("neg_start", 'InStr("ababa", "ba", , -1)'),
        ("case", 'InStr("Hello", "hello", true)'),
        ("empty_needle", 'InStr("abc", "")'),
        ("occ2", 'InStr("banana", "a", , , 2)'),
    ],
    "LTrim": [
        ("ws", 'LTrim("  `t hi  ")'),
        ("custom", 'LTrim("xxxyhi", "xy")'),
    ],
    "Ord": [
        ("ascii", 'Ord("A")'),
        ("empty", 'Ord("")'),
        ("multi", 'Ord("AB")'),
    ],
    "RTrim": [
        ("ws", 'RTrim("  hi `t ")'),
        ("custom", 'RTrim("hixxxy", "xy")'),
    ],
    "Sort": [
        ("num", 'Sort("10,2,1", "N D,")'),
        ("rev_uniq", 'Sort("b`na`nb`nc", "R U")'),
        ("empty", 'Sort("")'),
    ],
    "SplitPath": [
        ("full", '_SplitPathProbe("C:\\dir\\sub\\file.tar.gz")'),
        ("unc_rel", '_SplitPathProbe("folder\\name")'),
    ],
    "StrCompare": [
        ("ci_eq", 'StrCompare("abc", "ABC")'),
        ("cs_ne", 'StrCompare("abc", "ABC", true) != 0'),
        ("num", 'StrCompare("2", "10", "Logical") < 0'),
    ],
    "StrGet": [("roundtrip", "_StrBufRoundTrip()")],
    "StrLen": [
        ("ascii", 'StrLen("hello")'),
        ("empty", 'StrLen("")'),
        ("unicode", 'StrLen("áéí")'),
    ],
    "StrLower": [
        ("basic", 'StrLower("Hello WORLD")'),
        ("empty", 'StrLower("")'),
    ],
    "StrPut": [("utf8_len", 'StrPut("hello", "UTF-8")'), ("roundtrip", "_StrBufRoundTrip()")],
    "StrPtr": [("nonzero", 'StrPtr("abc") != 0'), ("type", 'Type(StrPtr("abc"))')],
    "StrReplace": [
        ("all", 'StrReplace("foo bar foo", "foo", "baz")'),
        ("limit1", 'StrReplace("aaa", "a", "b", , &cnt, 1) . ":" . cnt'),
        ("empty", 'StrReplace("abc", "", "x")'),
    ],
    "StrSplit": [
        ("csv", 'StrJoin_Helper(StrSplit("a,b,,c", ","))'),
        ("omit", 'StrJoin_Helper(StrSplit(" a , b ", ",", " "))'),
        ("chars", 'StrSplit("abc").Length'),
        ("maxparts", 'StrSplit("a:b:c", ":", , 2).Length'),
    ],
    "StrTitle": [("basic", 'StrTitle("hello WORLD test")')],
    "StrUpper": [("basic", 'StrUpper("Hello world")')],
    "SubStr": [
        ("basic", 'SubStr("abcdef", 2, 3)'),
        ("neg_start", 'SubStr("abcdef", -2)'),
        ("neg_len", 'SubStr("abcdef", 2, -1)'),
        ("oob", 'SubStr("abc", 10)'),
    ],
    "Trim": [
        ("ws", 'Trim(" `t hello `r`n ")'),
        ("custom", 'Trim("__hi__", "_")'),
        ("empty", 'Trim("")'),
    ],
    "VarSetStrCapacity": [("grow", "_VarCapProbe()")],
    "NumGet": [("roundtrip", "_BufRoundTrip()")],
    "Buffer": [("roundtrip", "_BufRoundTrip()"), ("fill", '_BufNewProbe()')],
    "Buffer.__New": [("fill", "_BufNewProbe()")],
    "Buffer.Size": [("resize", "_BufResizeProbe()")],
    "Buffer.Ptr": [("nonzero", "Buffer(8, 0).Ptr != 0")],
    "VerCompare": [
        ("lt", 'VerCompare("2.0.1", "2.0.10")'),
        ("eq", 'VerCompare("1.2.3", "1.2.3")'),
    ],
    "RegExMatch": [
        ("basic", r'RegExMatch("abc123", "(\d+)", &m) . ":" . m[1]'),
        ("no_match", r'RegExMatch("abc", "\d+")'),
    ],
    "RegExReplace": [
        ("basic", r'RegExReplace("a1b2", "\d", "#")'),
        ("backref", 'RegExReplace("xy", "(.)(.)", "$2$1")'),
    ],
    "RegExMatchInfo": [("groups", '_RegExInfoProbe("groups")'), ("named", '_RegExInfoProbe("named")')],
    "Type": [("int", "Type(42)"), ("float", "Type(1.5)"), ("str", 'Type("x")'), ("arr", "Type([])")],
    "Integer": [("from_str", 'Integer("42")'), ("hex", 'Integer("0xFF")'), ("from_float", "Integer(-3.9)"), ("bad", 'Integer("nope")')],
    "Float": [("from_str", 'Float("3.25")'), ("from_int", "Float(7)"), ("bad", 'Float("nope")')],
    "Number": [("int", 'Type(Number("5")) . ":" . Number("5")'), ("flt", 'Type(Number("5.5")) . ":" . Number("5.5")')],
    "String": [("int", "String(123)"), ("empty", 'String("")')],
    "IsAlnum": [("pos", 'IsAlnum("Abc123")'), ("neg", 'IsAlnum("abc_1")'), ("empty", 'IsAlnum("")')],
    "IsAlpha": [("pos", 'IsAlpha("AbcZ")'), ("neg", 'IsAlpha("Ab1")'), ("empty", 'IsAlpha("")')],
    "IsDigit": [("pos", 'IsDigit("0123456789")'), ("neg", 'IsDigit("-12")'), ("empty", 'IsDigit("")')],
    "IsFloat": [("pos", 'IsFloat("1.5")'), ("neg", 'IsFloat("12")'), ("num", "IsFloat(1.5)")],
    "IsInteger": [("pos", 'IsInteger("-42")'), ("hex", 'IsInteger("0x10")'), ("neg", 'IsInteger("1.5")')],
    "IsLower": [("pos", 'IsLower("abc")'), ("neg", 'IsLower("Abc")'), ("empty", 'IsLower("")')],
    "IsNumber": [("int", 'IsNumber("123")'), ("flt", 'IsNumber("-3.5")'), ("hex", 'IsNumber("0x10")'), ("bad", 'IsNumber("12a")')],
    "IsObject": [("arr", "IsObject([])"), ("int", "IsObject(1)"), ("str", 'IsObject("x")')],
    "IsSetRef": [("probe", "_IsSetRefProbe()")],
    "IsSpace": [("pos", 'IsSpace(" `t`r`n")'), ("neg", 'IsSpace(" a ")'), ("empty", 'IsSpace("")')],
    "IsTime": [("valid", 'IsTime("20261213")'), ("bad", 'IsTime("20269999")'), ("empty", 'IsTime("")')],
    "IsUpper": [("pos", 'IsUpper("ABC")'), ("neg", 'IsUpper("ABc")'), ("empty", 'IsUpper("")')],
    "IsXDigit": [("pos", 'IsXDigit("0x1A2f")'), ("no_prefix", 'IsXDigit("DEADBEEF")'), ("bad", 'IsXDigit("xyz")')],
    "IsLabel": [("missing", 'IsLabel("NoSuchAuditLabel_XYZ")')],
    "DateAdd": [("days", 'DateAdd("20260101000000", 5, "Days")'), ("hours", 'DateAdd("20260101120000", -3, "Hours")')],
    "DateDiff": [("days", 'DateDiff("20260110", "20260101", "Days")'), ("sec", 'DateDiff("20260101000105", "20260101000000", "Seconds")')],
    "FormatTime": [("fixed", 'FormatTime("20261213153045", "yyyy-MM-dd HH:mm:ss")')],
    "Object": [("ownprops", '_ObjProbe("ownprops")'), ("define", '_ObjProbe("define")')],
    "Object.Base": [("chain", '_ObjProbe("base_chain")')],
    "Object.Clone": [("clone", '_ObjProbe("clone")')],
    "Object.DefineProp": [("getset", '_ObjProbe("define")')],
    "Object.DeleteProp": [("del", '_ObjProbe("delete_prop")')],
    "Object.GetOwnPropDesc": [("desc", '_ObjProbe("desc")')],
    "Object.HasOwnProp": [("has", '_ObjProbe("has_own")')],
    "Object.OwnProps": [("enum", '_ObjProbe("ownprops")')],
    "Object.GetMethod": [("m", 'IsObject(Object.GetMethod([], "Push"))')],
    "Object.HasBase": [("b", "HasBase([], Object.Prototype) . HasBase([], Array.Prototype)")],
    "Object.HasMethod": [("m", 'HasMethod([], "Push") . HasMethod([], "NoSuchMethod")')],
    "Object.HasProp": [("p", 'HasProp([], "Length") . HasProp([], "NoSuchProp")')],
    "HasBase": [("arr", "HasBase([], Any.Prototype) . HasBase([], Array.Prototype)")],
    "HasMethod": [("arr", 'HasMethod([], "Push") . HasMethod([], "Nope")')],
    "HasProp": [("arr", 'HasProp([], "Length") . HasProp([], "Nope")')],
    "GetMethod": [("arr", 'GetMethod([], "Push").Name')],
    "ObjBindMethod": [("call", '_ObjProbe("bind_method")')],
    "ObjGetBase": [("arr", "ObjGetBase([]) == Array.Prototype")],
    "ObjSetBase": [("set", '_ObjProbe("set_base")')],
    "ObjOwnPropCount": [("cnt", "_ObjProbe(\"own_count\")")],
    "ObjOwnProps": [("enum", '_ObjProbe("ownprops")')],
    "ObjHasOwnProp": [("has", '_ObjProbe("has_own")')],
    "ObjGetCapacity": [("cap", "_ObjProbe(\"capacity\")")],
    "ObjSetCapacity": [("cap", "_ObjProbe(\"capacity\")")],
    "ObjPtr": [("roundtrip", '_ObjProbe("ptr")')],
    "ObjPtrAddRef": [("roundtrip", '_ObjProbe("ptr_addref")')],
    "ObjFromPtr": [("roundtrip", '_ObjProbe("ptr")')],
    "ObjFromPtrAddRef": [("roundtrip", '_ObjProbe("ptr_addref")')],
    "Class.Base": [("type", "Class.Base == Object")],
    "Class.Call": [("inst", "Type(Array.Call(1, 2)) . Array.Call(1, 2).Length")],
    "Class.Prototype": [("proto", "Array.Prototype.__Class")],
    "Array": [("ops", '_ArrProbe("basic")'), ("holes", '_ArrProbe("holes")')],
    "Array.__Item": [("neg", '_ArrProbe("neg")')],
    "Array.Capacity": [("cap", '_ArrProbe("cap")')],
    "Array.Length": [("shrink", '_ArrProbe("shrink")')],
    "Array.__New": [("ctor", '_ArrProbe("basic")')],
    "Array.__Enum": [("enum", '_ArrProbe("enum")')],
    "Array.Clone": [("clone", '_ArrProbe("clone")')],
    "Array.Delete": [("del", '_ArrProbe("holes")')],
    "Array.Get": [("get", '_ArrProbe("holes")')],
    "Array.Has": [("has", '_ArrProbe("holes")')],
    "Array.InsertAt": [("ins", '_ArrProbe("insert_remove")')],
    "Array.Pop": [("pop", '_ArrProbe("push_pop")'), ("empty_err", '_ArrProbe("empty_pop")')],
    "Array.Push": [("push", '_ArrProbe("push_pop")')],
    "Array.RemoveAt": [("rem", '_ArrProbe("insert_remove")')],
    "Map": [("basic", '_MapProbe("basic")'), ("int_str", '_MapProbe("int_str")')],
    "Map.__Item": [("missing_err", '_MapProbe("missing")')],
    "Map.Capacity": [("cap", '_MapProbe("cap")')],
    "Map.CaseSense": [("off_on", '_MapProbe("casesense")')],
    "Map.Count": [("cnt", '_MapProbe("basic")')],
    "Map.__Enum": [("enum", '_MapProbe("enum")')],
    "Map.__New": [("pairs", '_MapProbe("basic")')],
    "Map.Clear": [("clr", '_MapProbe("clear")')],
    "Map.Clone": [("cln", '_MapProbe("clone")')],
    "Map.Delete": [("del", '_MapProbe("clear")')],
    "Map.Get": [("def", '_MapProbe("get_default")')],
    "Map.Has": [("has", '_MapProbe("basic")')],
    "Map.Set": [("set", '_MapProbe("int_str")')],
    "Map.DefineProp": [("def", '_MapProbe("ownprops")')],
    "Map.DeleteProp": [("del", '_MapProbe("ownprops")')],
    "Map.GetOwnPropDesc": [("desc", '_MapProbe("ownprops")')],
    "Map.HasOwnProp": [("has", '_MapProbe("ownprops")')],
    "Map.OwnProps": [("own", '_MapProbe("ownprops")')],
    "Func": [("call", '_FuncProbe("bind")')],
    "Func.Bind": [("call", '_FuncProbe("bind")')],
    "Func.Call": [("call", '_FuncProbe("call")')],
    "Func.IsByRef": [("chk", '_FuncProbe("byref")')],
    "Func.IsOptional": [("chk", '_FuncProbe("opt")')],
    "Func.IsBuiltIn": [("chk", "Abs.IsBuiltIn . ':' . _FuncProbe('is_script')")],
    "Func.IsVariadic": [("chk", "Format.IsVariadic . ':' . Abs.IsVariadic")],
    "Func.MinParams": [("chk", "SubStr.MinParams . ':' . Format.MinParams")],
    "Func.MaxParams": [("chk", "SubStr.MaxParams . ':' . Format.MaxParams")],
    "Func.Name": [("chk", "_FuncProbe('name')")],
    "BoundFunc": [("call", '_FuncProbe("bind")')],
    "Closure": [("cap", '_FuncProbe("closure")')],
    "Enumerator": [("call", '_FuncProbe("enum")')],
    "Enumerator.Call": [("call", '_FuncProbe("enum")')],
    "Error": [("props", '_ErrorProbe("error")')],
    "ValueError": [("props", '_ErrorProbe("value")')],
    "OSError": [("props", '_ErrorProbe("os")')],
    "Error.Message": [("msg", '_ErrorProbe("message")')],
    "Error.What": [("what", '_ErrorProbe("what")')],
    "Error.Extra": [("extra", '_ErrorProbe("extra")')],
    "Error.File": [("file", '_ErrorProbe("file")')],
    "Error.Line": [("line", '_ErrorProbe("line")')],
    "Error.Stack": [("stk", '_ErrorProbe("stack")')],
    "File": [("rw", '_FileProbe("text")')],
    "File.AtEOF": [("eof", '_FileProbe("text")')],
    "File.Close": [("cls", '_FileProbe("text")')],
    "File.Encoding": [("enc", '_FileProbe("encoding")')],
    "File.Handle": [("hdl", '_FileProbe("handle")')],
    "File.Length": [("len", '_FileProbe("seek")')],
    "File.Pos": [("pos", '_FileProbe("seek")')],
    "File.RawRead": [("raw", '_FileProbe("raw")')],
    "File.RawWrite": [("raw", '_FileProbe("raw")')],
    "File.Read": [("rd", '_FileProbe("text")')],
    "File.ReadChar": [("bin", '_FileProbe("bin1")')],
    "File.ReadDouble": [("bin", '_FileProbe("bin2")')],
    "File.ReadFloat": [("bin", '_FileProbe("bin2")')],
    "File.ReadInt": [("bin", '_FileProbe("bin1")')],
    "File.ReadInt64": [("bin", '_FileProbe("bin2")')],
    "File.ReadLine": [("rd", '_FileProbe("text")')],
    "File.ReadShort": [("bin", '_FileProbe("bin1")')],
    "File.ReadUChar": [("bin", '_FileProbe("bin1")')],
    "File.ReadUInt": [("bin", '_FileProbe("bin1")')],
    "File.ReadUShort": [("bin", '_FileProbe("bin1")')],
    "File.Seek": [("sk", '_FileProbe("seek")')],
    "File.Write": [("wr", '_FileProbe("text")')],
    "File.WriteChar": [("bin", '_FileProbe("bin1")')],
    "File.WriteDouble": [("bin", '_FileProbe("bin2")')],
    "File.WriteFloat": [("bin", '_FileProbe("bin2")')],
    "File.WriteInt": [("bin", '_FileProbe("bin1")')],
    "File.WriteInt64": [("bin", '_FileProbe("bin2")')],
    "File.WriteLine": [("wr", '_FileProbe("text")')],
    "File.WriteShort": [("bin", '_FileProbe("bin1")')],
    "File.WriteUChar": [("bin", '_FileProbe("bin1")')],
    "File.WriteUInt": [("bin", '_FileProbe("bin1")')],
    "File.WriteUShort": [("bin", '_FileProbe("bin1")')],
    "CoordMode": [("rt", '_Setting2RoundTrip((a, b) => CoordMode(a, b), "Mouse", "Screen")')],
    "DetectHiddenText": [("rt", '_Setting1RoundTrip((v) => DetectHiddenText(v), false)')],
    "DetectHiddenWindows": [("rt", '_Setting1RoundTrip((v) => DetectHiddenWindows(v), true)')],
    "FileEncoding": [("rt", '_Setting1RoundTrip((v) => FileEncoding(v), "UTF-8")')],
    "SetControlDelay": [("rt", '_Setting1RoundTrip((v) => SetControlDelay(v), 5)')],
    "SetDefaultMouseSpeed": [("rt", '_Setting1RoundTrip((v) => SetDefaultMouseSpeed(v), 3)')],
    "SetKeyDelay": [
        ("update_restore", "_SetKeyDelayProbe(\"norm\")"),
        ("play_restore", "_SetKeyDelayProbe(\"play\")"),
        ("bad_dur", "SetKeyDelay(10, \"bad\")"),
        ("bad_mode", "SetKeyDelay(10, 5, \"bad\")"),
    ],
    "SetMouseDelay": [("rt", '_Setting1RoundTrip((v) => SetMouseDelay(v), 7)')],
    "SetRegView": [("rt", '_Setting1RoundTrip((v) => SetRegView(v), 64)')],
    "SetStoreCapsLockMode": [("rt", '_Setting1RoundTrip((v) => SetStoreCapsLockMode(v), false)')],
    "SetTitleMatchMode": [("rt", '_Setting1RoundTrip((v) => SetTitleMatchMode(v), 2)')],
    "SetWinDelay": [("rt", '_Setting1RoundTrip((v) => SetWinDelay(v), 15)')],
    "EnvGet": [("path_nonempty", 'EnvGet("PATH") != ""'), ("missing", 'EnvGet("AHK_NONEXISTENT_ENV_VAR_XYZ") == ""')],
    "DirExist": [("temp", 'DirExist(A_Temp) != ""'), ("missing", 'DirExist("Z:\\__no_such_dir__") == ""')],
    "FileExist": [("self", 'FileExist(A_ScriptFullPath) != ""'), ("missing", 'FileExist("Z:\\__no_such_file__") == ""')],
    "GetKeyName": [("vk0d", 'GetKeyName("vk0D")'), ("enter", 'GetKeyName("Enter")')],
    "GetKeyVK": [("enter", 'GetKeyVK("Enter")'), ("space", 'GetKeyVK("Space")')],
    "GetKeySC": [("enter", 'GetKeySC("Enter") > 0')],
    "MonitorGetCount": [("pos", "MonitorGetCount() >= 1")],
    "MonitorGetPrimary": [("pos", "MonitorGetPrimary() >= 1")],
    "SysGet": [("monitors", "SysGet(80) >= 1")],
    "SysGetIPAddresses": [("arr", 'Type(SysGetIPAddresses()) . ":" . (SysGetIPAddresses().Length >= 1)')],
    # AHK_H h2 behavioral edge probes
    "Between": [("in", "Between(5, 1, 10)"), ("out", "Between(11, 1, 10)")],
    "HIBYTE": [("v", "HIBYTE(0x1234)")],
    "LOBYTE": [("v", "LOBYTE(0x1234)")],
    "HIWORD": [("v", "HIWORD(0x12345678)")],
    "LOWORD": [("v", "LOWORD(0x12345678)")],
    "MAKEWORD": [("v", "MAKEWORD(0x34, 0x12)")],
    "MAKELONG": [("v", "MAKELONG(0x5678, 0x1234)")],
    "MAKELPARAM": [("v", "MAKELPARAM(10, 20)")],
    "MAKELRESULT": [("v", "MAKELRESULT(10, 20)")],
    "MAKEWPARAM": [("v", "MAKEWPARAM(10, 20)")],
    "MAKELANGID": [("v", "MAKELANGID(9, 1)")],
    "MAKELCID": [("v", "MAKELCID(0x0409, 0)")],
    "ToChar": [("v", "ToChar(255) . ':' . ToChar(-128)")],
    "ToUChar": [("v", "ToUChar(-1) . ':' . ToUChar(256)")],
    "ToShort": [("v", "ToShort(65535) . ':' . ToShort(-32768)")],
    "ToUShort": [("v", "ToUShort(-1) . ':' . ToUShort(65536)")],
    "ToInt": [("v", "ToInt(0xFFFFFFFF) . ':' . ToInt(-1)")],
    "ToUInt": [("v", "ToUInt(-1) . ':' . ToUInt(42)")],
    "UObject": [("order", '_ObjProbe("ownprops") . ":" . ObjOwnPropCount(UObject("z", 1, "a", 2))')],
    "JSON": [("parse_str", 'JSON.Parse(\'{"a":1,"b":[2,3]}\')["b"][2] . ":" . (InStr(JSON.Stringify({x: 1}), "1") > 0)')],
}

SAFE_EDGE_PROBES_V1: dict[str, list[tuple[str, str]]] = {
    "Abs": [('neg', 'Abs(-42)'), ('flt', 'Abs(-3.5)'), ('zero', 'Abs(0)')],
    "ACos": [('one', '_Round4(ACos(1))'), ('half', '_Round4(ACos(0.5))')],
    "ASin": [('zero', '_Round4(ASin(0))'), ('half', '_Round4(ASin(0.5))')],
    "ATan": [('zero', '_Round4(ATan(0))'), ('one', '_Round4(ATan(1))')],
    "Ceil": [('pos', 'Ceil(1.2)'), ('neg', 'Ceil(-1.2)')],
    "Cos": [('zero', '_Round4(Cos(0))'), ('one', '_Round4(Cos(1))')],
    "Exp": [('zero', '_Round4(Exp(0))'), ('one', '_Round4(Exp(1))')],
    "Floor": [('pos', 'Floor(1.8)'), ('neg', 'Floor(-1.2)')],
    "Ln": [('one', '_Round4(Ln(1))'), ('ten', '_Round4(Ln(10))')],
    "Log": [('ten', '_Round4(Log(10))'), ('hundred', '_Round4(Log(100))')],
    "Max": [('nums', 'Max(3, -1, 10, 4.5)'), ('single', 'Max(-7)')],
    "Min": [('nums', 'Min(3, -1, 10, 4.5)'), ('single', 'Min(-7)')],
    "Mod": [('pos', 'Mod(17, 5)'), ('neg', 'Mod(-17, 5)'), ('flt', '_Round4(Mod(5.5, 2))')],
    "Round": [('int', 'Round(3.5)'), ('neg', 'Round(-3.5)'), ('d2', 'Round(3.14159, 2)'), ('nd', 'Round(1234, -2)')],
    "Sin": [('zero', '_Round4(Sin(0))'), ('one', '_Round4(Sin(1))')],
    "Sqrt": [('four', 'Sqrt(4)'), ('zero', 'Sqrt(0)')],
    "Tan": [('zero', '_Round4(Tan(0))'), ('one', '_Round4(Tan(1))')],
    "Asc": [('ascii', 'Asc("A")'), ('empty', 'Asc("")')],
    "Chr": [('ascii', 'Chr(65)'), ('zero', 'Chr(0) = ""')],
    "Ord": [('ascii', 'Ord("A")'), ('empty', 'Ord("")'), ('multi', 'Ord("AB")')],
    "Format": [('basic', 'Format("{2}-{1:03d}", 7, "ok")'), ('hex', 'Format("0x{:X}", 255)')],
    "InStr": [('basic', 'InStr("hello world", "world")'), ('empty', 'InStr("abc", "")'), ('occ2', 'InStr("banana", "a", , , 2)')],
    "LTrim": [('ws', 'LTrim("  `t hi")'), ('custom', 'LTrim("xxxyhi", "xy")')],
    "RTrim": [('ws', 'RTrim("hi  `t ")'), ('custom', 'RTrim("hixxxy", "xy")')],
    "Trim": [('ws', 'Trim(" `t hello `r`n ")'), ('custom', 'Trim("__hi__", "_")')],
    "StrLen": [('ascii', 'StrLen("hello")'), ('empty', 'StrLen("")')],
    "StrReplace": [('all', 'StrReplace("foo bar foo", "foo", "baz")')],
    "StrSplit": [('csv', 'StrSplit("a,b,,c", ",").Length()'), ('omit', 'StrSplit(" a , b ", ",", " ")[2]')],
    "SubStr": [('basic', 'SubStr("abcdef", 2, 3)'), ('neg', 'SubStr("abcdef", 0)')],
    "RegExMatch": [('basic', r'_RegExV1("abc123", "(\d+)")'), ('nomatch', r'RegExMatch("abc", "\d+")')],
    "RegExReplace": [('basic', r'RegExReplace("a1b2", "\d", "#")'), ('backref', 'RegExReplace("xy", "(.)(.)", "$2$1")')],
    "Array": [('ops', '_ArrV1()')],
    "Object": [('ops', '_ObjV1()')],
    "IsObject": [('arr', 'IsObject([1])'), ('int', 'IsObject(5)')],
    "IsFunc": [('builtin', 'IsFunc("StrLen")'), ('miss', 'IsFunc("NoSuchFunc_XYZ")')],
    "Func": [('meta', 'Func("SubStr").MinParams . ":" . Func("SubStr").MaxParams')],
    "Exception": [('basic', '_ExcV1()')],
    "ObjBindMethod": [('call', '_BindV1()')],
    "ObjHasKey": [('has', 'ObjHasKey({a: 1}, "a") . ":" . ObjHasKey({a: 1}, "z")')],
    "ObjCount": [('cnt', 'ObjCount({a: 1, b: 2})')],
    "ObjLength": [('len', 'ObjLength([10, 20, 30])')],
    "ObjClone": [('cln', 'ObjClone({a: 5}).a')],
    "ObjRawGet": [('get', 'ObjRawGet({a: 42}, "a")')],
    "ObjGetBase": [('base', 'ObjGetBase({base: {k: 9}}).k')],
    "ObjSetBase": [('base', '_SetBaseV1()')],
}


def canonical_symbol(kind: str, cls: str, name: str) -> str:
    return f"{cls}.{name}" if cls else name


def infer_family(name: str, kind: str, cls: str, area_dialect: str) -> str:
    area = surface_areas.area_of(name, area_dialect, cls)
    if area:
        return area
    if kind == "directive":
        return "directives"
    if name.startswith("A_"):
        return "variables"
    if cls:
        return f"class-{cls.lower()}"
    return "misc"


def load_surface_rows(dialect: str) -> list[dict[str, str]]:
    spec = DIALECT_SPECS[dialect]
    path = REF_DIR / spec["surface"]
    if not path.exists():
        raise FileNotFoundError(f"Surface TSV not found: {path}")

    lines = [
        line for line in path.read_text(encoding="utf-8-sig").splitlines()
        if line.strip() and not line.startswith("#")
    ]
    if not lines:
        return []
    header = lines[0].split("\t")
    col_idx = {name: i for i, name in enumerate(header)}

    seen: set[tuple[str, str, str]] = set()
    rows: list[dict[str, str]] = []
    for raw in lines[1:]:
        parts = raw.split("\t")
        while len(parts) < len(header):
            parts.append("")
        kind = parts[col_idx["kind"]].strip()
        cls = parts[col_idx["class"]].strip()
        name = parts[col_idx["name"]].strip()
        if spec["h_filter"] is not None:
            row_dialect = parts[col_idx["dialect"]].strip()
            if row_dialect not in spec["h_filter"]:
                continue

        dedup_key = (kind, cls, name)
        if dedup_key in seen:
            continue
        seen.add(dedup_key)

        sym = canonical_symbol(kind, cls, name)
        min_v = parts[col_idx["min"]].strip() if "min" in col_idx else ""
        max_v = parts[col_idx["max"]].strip() if "max" in col_idx else ""
        rows.append({
            "symbol": sym,
            "kind": kind,
            "class": cls,
            "name": name,
            "family": infer_family(name, kind, cls, spec["area_dialect"]),
            "min": min_v,
            "max": max_v,
        })
    return rows


def _extract_brace_block(text: str, start_pos: int) -> str:
    """Extract a balanced `{ ... }` block starting at or before `start_pos`."""
    brace_start = text.find("{", start_pos)
    if brace_start < 0:
        return text[start_pos : start_pos + 300]
    depth = 0
    in_str = False
    escape = False
    i = brace_start
    n = len(text)
    while i < n:
        ch = text[i]
        if in_str:
            if escape:
                escape = False
            elif ch == "\\":
                escape = True
            elif ch == '"':
                in_str = False
        else:
            if ch == "/" and i + 1 < n and text[i + 1] == "/":
                nl = text.find("\n", i)
                if nl < 0:
                    break
                i = nl
            elif ch == '"':
                in_str = True
            elif ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
                if depth == 0:
                    return text[start_pos : i + 1]
        i += 1
    return text[start_pos : min(n, start_pos + 1200)]


class HandlerHasher:
    """Computes deterministic short SHA-256 digests of Rust symbol handlers."""

    def __init__(self) -> None:
        self._file_cache: dict[Path, str] = {}
        v2_table = SRC_DIR / "builtins" / "table.rs"
        if not v2_table.is_file():
            v2_table = SRC_DIR / "builtins.rs"
        self._v2_handlers = self._parse_builtin_table(v2_table)
        self._v1_handlers = self._parse_builtin_table(SRC_DIR / "v1" / "table.rs")
        self._fn_bodies: dict[str, str] = {}
        self._index_rs_functions()

    def _read(self, path: Path) -> str:
        if path not in self._file_cache:
            self._file_cache[path] = path.read_text(encoding="utf-8")
        return self._file_cache[path]

    def _parse_builtin_table(self, path: Path) -> dict[str, tuple[str, str]]:
        """Return `{lowercase_name: (handler_expr, raw_struct_text)}`."""
        if not path.exists():
            return {}
        text = self._read(path)
        pat = re.compile(
            r'Builtin\s*\{(?P<body>.*?)\n\s*\}',
            re.DOTALL,
        )
        mapping: dict[str, tuple[str, str]] = {}
        for m in pat.finditer(text):
            body = m.group("body")
            nm = re.search(r'name:\s*"([^"]+)"', body)
            hm = re.search(r'handler:\s*([A-Za-z0-9_:]+)', body)
            if nm and hm:
                mapping[nm.group(1).lower()] = (hm.group(1), m.group(0))
        return mapping

    def _index_rs_functions(self) -> None:
        fn_pat = re.compile(
            r'^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+([A-Za-z0-9_]+)\s*\(',
            re.MULTILINE,
        )
        for rs_path in sorted(SRC_DIR.rglob("*.rs")):
            rel = rs_path.relative_to(SRC_DIR).as_posix()
            text = self._read(rs_path)
            for m in fn_pat.finditer(text):
                fn_name = m.group(1)
                block = _extract_brace_block(text, m.start())
                key_full = f"{rel}:{fn_name}"
                self._fn_bodies[key_full] = block
                self._fn_bodies.setdefault(fn_name, block)

    def _hash_snippet(self, snippet: str) -> str:
        return hashlib.sha256(snippet.encode("utf-8")).hexdigest()[:12]

    def _resolve_handler_fn(self, handler_expr: str, v1_mode: bool) -> str | None:
        parts = handler_expr.split("::")
        tail = parts[-1]
        if len(parts) >= 3 and parts[-3] == "core_ops":
            core_key = f"core_ops/{parts[-2]}.rs:{tail}"
            if core_key in self._fn_bodies:
                return self._fn_bodies[core_key]
        if v1_mode:
            v1_dir = SRC_DIR / "v1"
            v1_candidates = [
                f"v1/{parts[-2]}.rs:{tail}" if len(parts) >= 2 else "",
                f"v1.rs:{tail}",
                *(
                    [f"v1/{p.name}:{tail}" for p in sorted(v1_dir.glob("*.rs"))]
                    if v1_dir.is_dir()
                    else []
                ),
            ]
            for mod_candidate in v1_candidates:
                if mod_candidate and mod_candidate in self._fn_bodies:
                    return self._fn_bodies[mod_candidate]
        core_dir = SRC_DIR / "core_ops"
        core_candidates = (
            [f"core_ops/{p.name}:{tail}" for p in sorted(core_dir.glob("*.rs"))]
            if core_dir.is_dir()
            else []
        )
        builtins_dir = SRC_DIR / "builtins"
        v2_candidates = (
            [f"builtins/{p.name}:{tail}" for p in sorted(builtins_dir.glob("*.rs"))]
            if builtins_dir.is_dir()
            else []
        )
        v2_candidates.extend([*core_candidates, f"builtins.rs:{tail}", tail])
        for candidate in v2_candidates:
            if candidate in self._fn_bodies:
                return self._fn_bodies[candidate]
        return None

    def sha_for(self, dialect: str, kind: str, cls: str, name: str) -> str:
        key = name.lower()
        chunks: list[str] = []

        # 1. Class methods / properties / class constructors.
        if cls or kind == "class":
            target_cls = cls or name
            mod_rel = CLASS_MODULE_MAP.get(target_cls)
            if not mod_rel and target_cls.startswith("Gui."):
                mod_rel = "classes/gui.rs"
            mod_path = SRC_DIR / (mod_rel or "classes/mod.rs")
            if mod_path.exists():
                text = self._read(mod_path)
                # Prefer a direct match arm `"MethodName"` inside the class module.
                arm = re.search(rf'"{re.escape(name)}"\s*=>[^\n]*', text)
                if arm and kind != "class":
                    chunks.append(arm.group(0))
                    block = _extract_brace_block(text, arm.start())
                    chunks.append(block)
                    for helper in re.findall(r"(the_[a-z0-9_]+)\s*\(", arm.group(0)):
                        helper_body = self._fn_bodies.get(f"{mod_rel}:{helper}")
                        if helper_body:
                            chunks.append(helper_body)
                else:
                    chunks.append(hashlib.sha256(text.encode("utf-8")).hexdigest())

        # 2. v1 / h1 table lookup.
        if dialect in ("v1", "h1") and key in self._v1_handlers:
            expr, spec_txt = self._v1_handlers[key]
            chunks.append(spec_txt)
            body = self._resolve_handler_fn(expr, v1_mode=True)
            if body:
                chunks.append(body)

        # 3. v2 / v2.1 / h2 / ks builtin table lookup.
        if not chunks and key in self._v2_handlers:
            expr, spec_txt = self._v2_handlers[key]
            chunks.append(spec_txt)
            body = self._resolve_handler_fn(expr, v1_mode=False)
            if body:
                chunks.append(body)

        # 4. H extensions fallback.
        if dialect in ("h1", "h2") and not chunks:
            h_path = SRC_DIR / "h.rs"
            if h_path.exists():
                text = self._read(h_path)
                m = re.search(rf'"{re.escape(name)}"', text, re.IGNORECASE)
                if m:
                    chunks.append(text[max(0, m.start() - 80) : m.end() + 400])

        # 5. Builtin variables & KS extensions.
        if not chunks and kind == "variable":
            bare = name[2:] if name.lower().startswith("a_") else name
            for var_file in (
                SRC_DIR / "variables.rs",
                SRC_DIR / "v1" / "variables.rs",
                SRC_DIR / "extensions.rs",
            ):
                if not var_file.exists():
                    continue
                text = self._read(var_file)
                m = re.search(rf'"{re.escape(bare)}"|"{re.escape(name)}"', text, re.IGNORECASE)
                if m:
                    chunks.append(text[max(0, m.start() - 40) : m.end() + 360])
                    break

        # 6. Directives & structural fallback.
        if not chunks:
            parser_files = (
                [p for p in sorted((SRC_DIR / "parser").glob("*.rs")) if p.name != "tests.rs"]
                if (SRC_DIR / "parser").is_dir()
                else [SRC_DIR / "parser.rs"]
            )
            search_files = [
                SRC_DIR / "extensions.rs" if dialect == "ks" else None,
                *([] if dialect == "ks" else parser_files),
                SRC_DIR / "lexer.rs",
                *(
                    sorted((SRC_DIR / "builtins").glob("*.rs"))
                    if (SRC_DIR / "builtins").is_dir()
                    else [SRC_DIR / "builtins.rs"]
                ),
                *(
                    [p for p in sorted((SRC_DIR / "runtime").glob("*.rs")) if p.name != "tests.rs"]
                    if (SRC_DIR / "runtime").is_dir()
                    else [SRC_DIR / "runtime.rs"]
                ),
            ]
            for path in search_files:
                if path is None or not path.exists():
                    continue
                text = self._read(path)
                m = re.search(re.escape(name), text, re.IGNORECASE)
                if m:
                    chunks.append(f"{path.name}:{text[max(0, m.start() - 40) : m.end() + 240]}")
                    break

        if not chunks:
            return self._hash_snippet(f"unmapped:{dialect}:{kind}:{cls}:{name}")
        return self._hash_snippet("\n".join(chunks))


def audit_tsv_path(dialect: str) -> Path:
    return AUDIT_DIR / f"{dialect}.tsv"


def read_audit_tsv(dialect: str) -> list[dict[str, str]]:
    path = audit_tsv_path(dialect)
    if not path.exists():
        return []
    lines = [line for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    if not lines:
        return []
    header = lines[0].split("\t")
    if header != AUDIT_COLUMNS:
        raise ValueError(f"{path}: unexpected header {header!r}, expected {AUDIT_COLUMNS!r}")
    rows: list[dict[str, str]] = []
    for raw in lines[1:]:
        parts = raw.split("\t")
        while len(parts) < len(AUDIT_COLUMNS):
            parts.append("")
        rows.append(dict(zip(AUDIT_COLUMNS, parts[: len(AUDIT_COLUMNS)])))
    return rows


def write_audit_tsv(dialect: str, rows: list[dict[str, str]]) -> Path:
    AUDIT_DIR.mkdir(parents=True, exist_ok=True)
    path = audit_tsv_path(dialect)
    out = ["\t".join(AUDIT_COLUMNS)]
    for row in rows:
        vals = [str(row.get(col, "")).replace("\t", " ").replace("\n", " ").replace("\r", "") for col in AUDIT_COLUMNS]
        out.append("\t".join(vals))
    path.write_text("\n".join(out) + "\n", encoding="utf-8")
    return path


def is_row_stale(row: dict[str, str], current_sha: str) -> bool:
    if row["status"] != "verified":
        return False
    stored = row.get("handler_sha", "").strip()
    return bool(stored) and stored != current_sha


def _target_dialects(arg: str | None) -> list[str]:
    if not arg or arg == "all":
        return list(DIALECT_SPECS.keys())
    items = [d.strip() for d in arg.split(",") if d.strip()]
    for d in items:
        if d not in DIALECT_SPECS:
            raise ValueError(f"Unknown dialect {d!r}; valid: {list(DIALECT_SPECS.keys())}")
    return items


def cmd_init_or_sync(dialects: list[str], hasher: HandlerHasher) -> None:
    for d in dialects:
        surf_rows = load_surface_rows(d)
        existing_map: dict[tuple[str, str], dict[str, str]] = {
            (r["symbol"], r["kind"]): r for r in read_audit_tsv(d)
        }
        merged: list[dict[str, str]] = []
        added = 0
        kept = 0
        for s in surf_rows:
            k = (s["symbol"], s["kind"])
            cur_sha = hasher.sha_for(d, s["kind"], s["class"], s["name"])
            if k in existing_map:
                prev = existing_map[k]
                merged.append({
                    "symbol": s["symbol"],
                    "kind": s["kind"],
                    "class": s["class"],
                    "family": s["family"],
                    "min": s["min"],
                    "max": s["max"],
                    "status": prev["status"],
                    "oracle": prev["oracle"],
                    "test_ref": prev["test_ref"],
                    "handler_sha": prev["handler_sha"] or cur_sha,
                    "notes": prev["notes"],
                })
                kept += 1
            else:
                merged.append({
                    "symbol": s["symbol"],
                    "kind": s["kind"],
                    "class": s["class"],
                    "family": s["family"],
                    "min": s["min"],
                    "max": s["max"],
                    "status": "unreviewed",
                    "oracle": "",
                    "test_ref": "",
                    "handler_sha": cur_sha,
                    "notes": "",
                })
                added += 1
        out_path = write_audit_tsv(d, merged)
        print(f"{d}: total={len(merged)} added={added} preserved={kept} -> {out_path.relative_to(REPO_ROOT)}")


def _compute_stats(dialect: str, hasher: HandlerHasher) -> dict[str, Any]:
    rows = read_audit_tsv(dialect)
    counts = Counter()
    stale = 0
    by_family: dict[str, Counter[str]] = defaultdict(Counter)
    for row in rows:
        st = row["status"]
        counts[st] += 1
        by_family[row["family"]][st] += 1
        # Extract base name cleanly for handler lookup.
        base_name = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
        cur_sha = hasher.sha_for(dialect, row["kind"], row["class"], base_name)
        if is_row_stale(row, cur_sha):
            stale += 1
            by_family[row["family"]]["stale"] += 1
    return {
        "dialect": dialect,
        "total": len(rows),
        "verified": counts["verified"],
        "unreviewed": counts["unreviewed"],
        "bug": counts["bug"],
        "host_only": counts["host-only"],
        "stale": stale,
        "by_family": {k: dict(v) for k, v in sorted(by_family.items())},
    }


def cmd_summary(dialects: list[str], hasher: HandlerHasher, as_json: bool) -> None:
    stats = [_compute_stats(d, hasher) for d in dialects]
    if as_json:
        print(json.dumps(stats, indent=2))
        return
    tot = Counter()
    for st in stats:
        print(
            f"{st['dialect']:<5} total={st['total']:<4} "
            f"verified={st['verified']:<4} stale={st['stale']:<3} "
            f"bug={st['bug']:<3} host-only={st['host_only']:<3} "
            f"unreviewed={st['unreviewed']}"
        )
        for k in ("total", "verified", "stale", "bug", "host_only", "unreviewed"):
            tot[k] += st[k]
    if len(stats) > 1:
        print(
            f"{'ALL':<5} total={tot['total']:<4} "
            f"verified={tot['verified']:<4} stale={tot['stale']:<3} "
            f"bug={tot['bug']:<3} host-only={tot['host_only']:<3} "
            f"unreviewed={tot['unreviewed']}"
        )
    elif len(stats) == 1:
        print("\nBy family:")
        for fam, fc in stats[0]["by_family"].items():
            print(
                f"  {fam:<14} verified={fc.get('verified', 0):<3} "
                f"stale={fc.get('stale', 0):<2} bug={fc.get('bug', 0):<2} "
                f"host-only={fc.get('host-only', 0):<3} unreviewed={fc.get('unreviewed', 0)}"
            )


def _skip_reason(row: dict[str, str]) -> str | None:
    kind = row["kind"]
    cls = row["class"]
    sym = row["symbol"]
    base = sym.split(".")[-1] if cls else sym
    lower = base.lower()

    if kind == "directive":
        return "directive_not_inline_callable"
    if kind in ("function", "command") and lower in SYNTAX_KEYWORDS:
        return f"syntax_keyword:{base}"
    if cls in UNSAFE_CLASSES or (kind == "class" and sym in UNSAFE_CLASSES):
        return f"unsafe_or_ui_class:{cls or sym}"
    if lower in UNSAFE_SIDE_EFFECT_NAMES:
        return f"unsafe_side_effect:{base}"
    if lower.startswith(("win", "control", "gui", "menu", "tray", "process", "regread", "regwrite", "regdelete", "ini", "drive", "sound", "mouse", "send", "memory", "resource", "zip", "unzip")):
        return f"host_or_side_effect_prefix:{base}"
    return None


# The classes whose rows a batched script cannot answer: the batch runner is
# headless, so a window that a `Gui` makes has nowhere to be. Each row of one
# of them is run on its own, in the isolated desktop that `probe_matrix` runs,
# against the official interpreter and the one of the tree.
ISOLATED_CONSTRUCTORS: dict[str, str] = {
    "Gui": "Gui()",
    "Menu": "Menu()",
    "MenuBar": "MenuBar()",
    "InputHook": "InputHook()",
    "ClipboardAll": "ClipboardAll()",
}

# The arguments of a member, when the member does not run without them. A member
# that is absent from the table is called with none: the answer of the official
# for the empty call is the answer that is compared, refusal included.
ISOLATED_CALLS: dict[str, str] = {
    "Gui.Add": '"Text", "x10 y10", "the text"',
    "Gui.AddText": '"x10 y10", "the text"',
    "Gui.AddButton": '"x10 y10", "the button"',
    "Gui.AddEdit": '"x10 y10"',
    "Gui.Show": '"w200 h120"',
    "Gui.Opt": '"+AlwaysOnTop"',
    "Gui.Move": '"100, 100"',
    "Gui.SetFont": '"s12"',
    "Gui.OnEvent": '"Close", () => 0',
    "Menu.Add": '"the item"',
    "MenuBar.Add": '"the menu", "the item"',
}

# The prologue of every isolated probe. The outcome of a member is read as `OK`
# with its value, or as `ERR` with the type of the error: the text of a refusal
# differs between the two languages, and it is not what is compared.
ISOLATED_PROLOGUE = """_Repr(v) {
    try {
        if IsObject(v)
            return "OBJ:" . Type(v)
        return Type(v) . ":" . String(v)
    } catch {
        return "UNSET"
    }
}
"""


# The rows whose member a single call cannot express: the body of the probe is
# written, and `v` is what the outcome of the row is read from.
ISOLATED_SPECIALS: dict[str, list[str]] = {
    "Gui.__Enum": ["n := 0", "for c in Gui()", "    n += 1", "v := n"],
    "Gui.__Item": ['g := Gui()', 'g.Add("Text", "vTXT", "hi")', 'v := Type(g["TXT"])'],
    "Gui.Control.Gui": ['v := Gui().Add("Text", "", "").Gui'],
}


def _isolated_probe_source(dialect: str, row: dict[str, str]) -> str | None:
    """The script of one row of an unsafe class, or `None` when it has no shape.

    A member is called on an object of its class, a property is read, a class is
    made, and the class of a control is the control that is added. A row that a
    script cannot name answers `None`.

    The v1 writes a window with a command of commas and not with a member, so
    the rows of the v1 keep their skip reason: the sweep does not guess the
    script of a `Gui, Add, Text, x10 y10, hello`.
    """
    if dialect not in ("v2", "v2.1"):
        return None
    symbol = row["symbol"]
    cls = row["class"]
    body = ISOLATED_SPECIALS.get(symbol)
    if body is None:
        body = _isolated_body(row, cls)
    if body is None:
        return None
    return ISOLATED_PROLOGUE + "\n".join(
        [
            "; isolated desktop probe",
            "try {",
            *(f"    {line}" for line in body),
            f'    FileAppend("PROBEROW|{symbol}|member|OK|" . _Repr(v) . "`n", "*", "UTF-8")',
            "} catch as e {",
            f'    FileAppend("PROBEROW|{symbol}|member|ERR|" . Type(e) . "`n", "*", "UTF-8")',
            "}",
        ]
    )


def _isolated_body(row: dict[str, str], cls: str) -> list[str] | None:
    """The statements that make the object of a row and read its member."""
    symbol = row["symbol"]
    if row["kind"] == "class":
        if symbol in ISOLATED_CONSTRUCTORS:
            return [f"v := {ISOLATED_CONSTRUCTORS[symbol]}"]
        if symbol.startswith("Gui."):
            kind_name = symbol[len("Gui.") :]
            return [f'v := Gui().Add("{kind_name}", "", "")']
        return None
    if cls not in ISOLATED_CONSTRUCTORS:
        return None
    base = symbol.split(".")[-1]
    if base == "__New":
        return [f"obj := {ISOLATED_CONSTRUCTORS[cls]}", "v := obj"]
    if base.startswith("__"):
        return None
    if row["kind"] == "property":
        return [f"obj := {ISOLATED_CONSTRUCTORS[cls]}", f"v := obj.{base}"]
    call = ISOLATED_CALLS.get(symbol, "")
    return [f"obj := {ISOLATED_CONSTRUCTORS[cls]}", f"v := obj.{base}({call})"]


def _isolated_outcome(text: str) -> str | None:
    """The outcome of an isolated probe, out of the output of a run."""
    for raw in (text or "").splitlines():
        if raw.startswith("PROBEROW|"):
            parts = raw.split("|", 3)
            if len(parts) == 4:
                return parts[3]
    return None


def _select_isolated_rows(
    dialect: str,
    hasher: HandlerHasher,
    wanted_statuses: set[str],
    family: str | None,
    wanted_symbols: set[str] | None,
    limit: int,
) -> list[dict[str, str]]:
    """The rows of the unsafe classes that the isolated desktop can answer."""
    selected: list[dict[str, str]] = []
    for row in read_audit_tsv(dialect):
        if _isolated_probe_source(dialect, row) is None:
            continue
        if family and row["family"] != family:
            continue
        base = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
        if wanted_symbols is not None and not (
            row["symbol"].lower() in wanted_symbols or base.lower() in wanted_symbols
        ):
            continue
        stale = is_row_stale(
            row, hasher.sha_for(dialect, row["kind"], row["class"], base)
        )
        if row["status"] not in wanted_statuses and not (
            "stale" in wanted_statuses and stale
        ):
            continue
        selected.append(row)
        if limit and len(selected) >= limit:
            break
    return selected


def _run_isolated_desktop(
    client: AhkMcpClient,
    dialect: str,
    rows: list[dict[str, str]],
    chunk: int,
) -> dict[tuple[str, str], dict[str, Any]]:
    """Every row is one script, run on the official interpreter and on the tree."""
    oracle = DIALECT_SPECS[dialect]["mcp_interpreter"]
    rust = f"rust-{DIALECT_SPECS[dialect]['rust_dialect']}"
    results: dict[tuple[str, str], dict[str, Any]] = {}
    entries = [(row, _isolated_probe_source(dialect, row)) for row in rows]
    # A case whose interpreter dies takes the answers of the cases around it
    # with it, so the wave of one call stays short.
    chunk = min(chunk, 4)
    for start in range(0, len(entries), max(1, chunk)):
        part = entries[start : start + max(1, chunk)]
        payload = {
            "cases": [
                {"name": f"{dialect}:{row['symbol']}", "source": source}
                for row, source in part
            ],
            "interpreters": [oracle, rust],
            "mode": "run",
        }
        answer = client.probe_matrix(payload)
        by_name = {case["name"]: case for case in answer.get("results") or []}
        for row, _source in part:
            case = by_name.get(f"{dialect}:{row['symbol']}") or {}
            outcomes = case.get("outcomes") or {}
            found = _isolated_outcome((outcomes.get(oracle) or {}).get("output") or "")
            made = _isolated_outcome((outcomes.get(rust) or {}).get("console") or "")
            if found is None or made is None:
                # The interpreter did not answer the case at all -- a batch that
                # ran out of its time, an interpreter that died. Nothing is
                # claimed of a row that was not measured.
                results[(row["symbol"], row["kind"])] = {
                    "symbol": row["symbol"],
                    "kind": row["kind"],
                    "status": "unmeasured",
                    "checks": 0,
                    "mismatches": [],
                    "detail": f"official={found!r},rust={made!r}",
                }
                continue
            mismatches: list[str] = []
            if found != made:
                mismatches.append(f"member:oracle={found!r},rust={made!r}")
            results[(row["symbol"], row["kind"])] = {
                "symbol": row["symbol"],
                "kind": row["kind"],
                "status": "verified" if not mismatches else "bug",
                "checks": 1,
                "mismatches": mismatches,
            }
    return results

def _build_v2_probe_source(dialect: str, rows: list[dict[str, str]]) -> str:
    lines = [
        f"; Auto-generated audit batch for {dialect}",
        '_Out(s) {',
        '    FileAppend(s . "`n", "*", "UTF-8")',
        '}',
        '_Repr(v) {',
        '    if IsObject(v)',
        '        return "OBJ:" . Type(v)',
        '    s := String(v)',
        '    s := StrReplace(s, "\\", "\\\\")',
        '    s := StrReplace(s, "`r", "\\r")',
        '    s := StrReplace(s, "`n", "\\n")',
        '    s := StrReplace(s, "|", "\\p")',
        '    return s',
        '}',
        '_ProbeEval(sym, tag, fn) {',
        '    try {',
        '        v := fn.Call()',
        '        _Out("PROBEROW|" . sym . "|" . tag . "|OK|" . _Repr(v))',
        '    } catch as e {',
        '        _Out("PROBEROW|" . sym . "|" . tag . "|ERR|" . Type(e))',
        '    }',
        '}',
        '_ProbeVar(sym, val, mode := "exact") {',
        '    t := Type(val)',
        '    if mode == "type_only"',
        '        _Out("PROBEROW|" . sym . "|var|OK|" . t)',
        '    else if mode == "dynamic"',
        '        _Out("PROBEROW|" . sym . "|var|OK|" . t . ":" . (String(val) != "" ? "NONEMPTY" : "EMPTY"))',
        '    else if mode == "hook_bit"',
        '        _Out("PROBEROW|" . sym . "|var|OK|" . t . ":" . (val & 1))',
        '    else',
        '        _Out("PROBEROW|" . sym . "|var|OK|" . t . ":" . _Repr(val))',
        '}',
        'StrJoin_Helper(arr) {',
        '    out := ""',
        '    for i, item in arr',
        '        out .= (i > 1 ? ";" : "") . item',
        '    return out',
        '}',
        '_Round4(n) {',
        '    return Round(n, 4)',
        '}',
        '_SplitPathProbe(p) {',
        '    SplitPath(p, &fn, &dir, &ext, &noext, &drv)',
        '    return fn . "|" . dir . "|" . ext . "|" . noext . "|" . drv',
        '}',
        '_RandomProbe() {',
        '    r := Random(1, 10)',
        '    return Type(r) . ":" . (r >= 1 && r <= 10)',
        '}',
        '_RandomFloatProbe() {',
        '    r := Random(0.0, 1.0)',
        '    return Type(r) . ":" . (r >= 0.0 && r <= 1.0)',
        '}',
        '_Setting1RoundTrip(fn, val) {',
        '    old := fn.Call(val)',
        '    cur := fn.Call(old)',
        '    return String(old) . "->" . String(cur)',
        '}',
        '_Setting2RoundTrip(fn, a, b) {',
        '    old := fn.Call(a, b)',
        '    cur := fn.Call(a, old)',
        '    return String(old) . "->" . String(cur)',
        '}',
        '_SetKeyDelayProbe(mode) {',
        '    if mode == "play" {',
        '        old_d := A_KeyDelayPlay',
        '        old_u := A_KeyDurationPlay',
        '        r := SetKeyDelay(20, 5, "Play")',
        '        res := Type(r) . ":" . r . ":" . A_KeyDelayPlay . ":" . A_KeyDurationPlay',
        '        SetKeyDelay(old_d, old_u, "Play")',
        '        return res',
        '    }',
        '    old_d := A_KeyDelay',
        '    old_u := A_KeyDuration',
        '    r := SetKeyDelay(12, 4)',
        '    res := Type(r) . ":" . r . ":" . A_KeyDelay . ":" . A_KeyDuration',
        '    SetKeyDelay(old_d, old_u)',
        '    return res',
        '}',
        '_BufRoundTrip() {',
        '    b := Buffer(16, 0)',
        '    NumPut("int", -42, "uint", 300, "double", 3.25, b)',
        '    return NumGet(b, 0, "int") . ":" . NumGet(b, 4, "uint") . ":" . NumGet(b, 8, "double")',
        '}',
        '_BufNewProbe() {',
        '    b := Buffer(4, 0x41)',
        '    return b.Size . ":" . NumGet(b, 0, "uchar") . ":" . NumGet(b, 3, "uchar")',
        '}',
        '_BufResizeProbe() {',
        '    b := Buffer(4, 0)',
        '    b.Size := 12',
        '    return b.Size',
        '}',
        '_StrBufRoundTrip() {',
        '    b := Buffer(32, 0)',
        '    n := StrPut("hello", b, "UTF-8")',
        '    return n . ":" . StrGet(b, "UTF-8")',
        '}',
        '_VarCapProbe() {',
        '    s := "abc"',
        '    c := VarSetStrCapacity(&s, 64)',
        '    return (c >= 64) . ":" . StrLen(s)',
        '}',
        '_IsSetRefTarget(&r) {',
        '    return IsSetRef(&r)',
        '}',
        '_IsSetRefProbe() {',
        '    x := 1',
        '    return _IsSetRefTarget(&x)',
        '}',
        '_ArrProbe(op) {',
        '    a := [10, 20, 30]',
        '    if op == "basic"',
        '        return a.Length . ":" . a[1] . ":" . a[-1]',
        '    if op == "push_pop" {',
        '        a.Push(40, 50)',
        '        p := a.Pop()',
        '        return p . ":" . a.Length . ":" . a[4]',
        '    }',
        '    if op == "insert_remove" {',
        '        a.InsertAt(2, 99, 100)',
        '        r := a.RemoveAt(2)',
        '        return r . ":" . a.Length . ":" . a[2]',
        '    }',
        '    if op == "holes" {',
        '        old := a.Delete(2)',
        '        return String(old) . ":" . a.Has(2) . ":" . a.Get(2, "DEF") . ":" . a.Has(1)',
        '    }',
        '    if op == "neg"',
        '        return a[-1] . ":" . a[-3]',
        '    if op == "clone" {',
        '        c := a.Clone()',
        '        c[1] := 999',
        '        return a[1] . ":" . c[1]',
        '    }',
        '    if op == "enum" {',
        '        out := ""',
        '        for i, v in a',
        '            out .= i . "=" . v . ";"',
        '        return out',
        '    }',
        '    if op == "shrink" {',
        '        a.Length := 2',
        '        return a.Length . ":" . a.Has(3)',
        '    }',
        '    if op == "cap" {',
        '        a.Capacity := 16',
        '        return (a.Capacity >= 16)',
        '    }',
        '    if op == "empty_pop"',
        '        return [].Pop()',
        '    return ""',
        '}',
        '_MapProbe(op) {',
        '    m := Map("Alpha", 1, "Beta", 2)',
        '    if op == "basic"',
        '        return m.Count . ":" . m["alpha"] . ":" . m.Has("BETA")',
        '    if op == "int_str" {',
        '        m2 := Map(1, "int", "1", "str")',
        '        return m2[1] . ":" . m2["1"] . ":" . m2.Count',
        '    }',
        '    if op == "casesense" {',
        '        m2 := Map()',
        '        m2.CaseSense := "On"',
        '        m2["Key"] := 7',
        '        return m2.CaseSense . ":" . m2.Has("key") . ":" . m2["Key"]',
        '    }',
        '    if op == "get_default"',
        '        return m.Get("Alpha", 0) . ":" . m.Get("Missing", "NONE")',
        '    if op == "missing"',
        '        return m["Missing"]',
        '    if op == "clear" {',
        '        d := m.Delete("alpha")',
        '        c1 := m.Count',
        '        m.Clear()',
        '        return d . ":" . c1 . ":" . m.Count',
        '    }',
        '    if op == "clone" {',
        '        c := m.Clone()',
        '        c["Alpha"] := 99',
        '        return m["Alpha"] . ":" . c["Alpha"]',
        '    }',
        '    if op == "enum" {',
        '        out := ""',
        '        for k, v in m',
        '            out .= k . "=" . v . ";"',
        '        return out',
        '    }',
        '    if op == "cap" {',
        '        m.Capacity := 16',
        '        return (m.Capacity >= 16)',
        '    }',
        '    if op == "ownprops" {',
        '        o := Map()',
        '        o.DefineProp("Tag", {Value: 42})',
        '        d := o.GetOwnPropDesc("Tag").Value',
        '        cnt := 0',
        '        for _ in o.OwnProps()',
        '            cnt += 1',
        '        old := o.DeleteProp("Tag")',
        '        return d . ":" . cnt . ":" . old . ":" . o.HasOwnProp("Tag")',
        '    }',
        '    return ""',
        '}',
        '_DummyAdd(self, x, y := 10) {',
        '    return x + y',
        '}',
        '_ByRefTarget(&a, b := 2) {',
        '    return a + b',
        '}',
        '_FuncProbe(op) {',
        '    if op == "bind" {',
        '        bf := _DummyAdd.Bind(0, 5)',
        '        return Type(bf) . ":" . bf.Call(3)',
        '    }',
        '    if op == "call"',
        '        return _DummyAdd.Call(0, 4, 6)',
        '    if op == "byref"',
        '        return _ByRefTarget.IsByRef(1) . ":" . _ByRefTarget.IsByRef(2)',
        '    if op == "opt"',
        '        return _ByRefTarget.IsOptional(1) . ":" . _ByRefTarget.IsOptional(2)',
        '    if op == "is_script"',
        '        return _DummyAdd.IsBuiltIn',
        '    if op == "name"',
        '        return _DummyAdd.Name',
        '    if op == "closure" {',
        '        x := 11',
        '        fn := (y) => x + y',
        '        return Type(fn) . ":" . fn.Call(4)',
        '    }',
        '    if op == "enum" {',
        '        en := [10, 20].__Enum(2)',
        '        r1 := en(&k, &v)',
        '        return Type(en) . ":" . r1 . ":" . k . "=" . v',
        '    }',
        '    return ""',
        '}',
        '_ObjProbe(op) {',
        '    o := {a: 1, b: 2}',
        '    if op == "ownprops" {',
        '        out := ""',
        '        for k, v in ObjOwnProps(o)',
        '            out .= k . "=" . v . ";"',
        '        return out',
        '    }',
        '    if op == "own_count"',
        '        return ObjOwnPropCount(o)',
        '    if op == "has_own"',
        '        return ObjHasOwnProp(o, "a") . ":" . ObjHasOwnProp(o, "z")',
        '    if op == "define" {',
        '        o.DefineProp("Sum", {Get: (this) => this.a + this.b})',
        '        return o.Sum',
        '    }',
        '    if op == "delete_prop"',
        '        return o.DeleteProp("a") . ":" . o.HasOwnProp("a")',
        '    if op == "desc" {',
        '        d := o.GetOwnPropDesc("a")',
        '        return d.Value',
        '    }',
        '    if op == "base_chain"',
        '        return (o.Base == Object.Prototype) . ":" . (Object.Base == Class)',
        '    if op == "set_base" {',
        '        b := {z: 77}',
        '        ObjSetBase(o, b)',
        '        return o.z . ":" . (ObjGetBase(o) == b)',
        '    }',
        '    if op == "clone" {',
        '        c := o.Clone()',
        '        c.a := 99',
        '        return o.a . ":" . c.a',
        '    }',
        '    if op == "bind_method" {',
        '        arr := [1, 2]',
        '        fn := ObjBindMethod(arr, "Push", 3)',
        '        fn.Call()',
        '        return arr.Length . ":" . arr[3]',
        '    }',
        '    if op == "capacity" {',
        '        ObjSetCapacity(o, 16)',
        '        return (ObjGetCapacity(o) >= 16)',
        '    }',
        '    if op == "ptr" {',
        '        p := ObjPtr(o)',
        '        c1 := ObjAddRef(p)',
        '        o2 := ObjFromPtr(p)',
        '        return (p != 0) . ":" . (c1 >= 2) . ":" . (o2 == o)',
        '    }',
        '    if op == "ptr_addref" {',
        '        p := ObjPtrAddRef(o)',
        '        o2 := ObjFromPtrAddRef(p)',
        '        c1 := ObjRelease(p)',
        '        return (p != 0) . ":" . (c1 >= 1) . ":" . (o2 == o)',
        '    }',
        '    return ""',
        '}',
        '_RegExInfoProbe(op) {',
        '    if op == "groups" {',
        '        RegExMatch("foo-123-bar", "([a-z]+)-(\\d+)", &m)',
        '        return Type(m) . ":" . m.Count . ":" . m[0] . ":" . m[1] . ":" . m[2] . ":" . m.Pos[2] . ":" . m.Len[2]',
        '    }',
        '    if op == "named" {',
        '        RegExMatch("id=42", "(?P<k>\\w+)=(?P<v>\\d+)", &m)',
        '        return m.Name[1] . "=" . m["k"] . ":" . m.Name[2] . "=" . m["v"]',
        '    }',
        '    return ""',
        '}',
        '_ErrorProbe(op) {',
        '    e := Error("boom", "MyFunc", "extra_val")',
        '    if op == "error"',
        '        return Type(e) . ":" . e.Message . ":" . e.What . ":" . e.Extra . ":" . (e.Line > 0)',
        '    if op == "value" {',
        '        ve := ValueError("bad", -1, "x")',
        '        return Type(ve) . ":" . ve.Message . ":" . ve.Extra',
        '    }',
        '    if op == "os" {',
        '        oe := OSError(0)',
        '        return Type(oe) . ":" . (oe.Number == 0)',
        '    }',
        '    if op == "message"',
        '        return e.Message',
        '    if op == "what"',
        '        return e.What',
        '    if op == "extra"',
        '        return e.Extra',
        '    if op == "file"',
        '        return (e.File == A_LineFile)',
        '    if op == "line"',
        '        return (e.Line > 0)',
        '    if op == "stack"',
        '        return (Type(e.Stack) == "String" && StrLen(e.Stack) > 0)',
        '    return ""',
        '}',
        '_FileProbe(op) {',
        '    Static seq := 0',
        '    seq += 1',
        '    p := A_Temp . "\\ahk_audit_" . ProcessExist() . "_" . A_TickCount . "_" . Random(100000, 999999) . "_" . seq . ".tmp"',
        '    f := ""',
        '    try {',
        '        if op == "text" {',
        '            f := FileOpen(p, "w", "UTF-8")',
        '            f.Write("ab")',
        '            f.WriteLine("cd")',
        '            f.Close()',
        '            f := FileOpen(p, "r", "UTF-8")',
        '            l1 := f.ReadLine()',
        '            eof1 := f.AtEOF',
        '            f.Close()',
        '            return l1 . ":" . eof1',
        '        }',
        '        if op == "encoding" {',
        '            f := FileOpen(p, "w", "UTF-8-RAW")',
        '            enc := f.Encoding',
        '            f.Close()',
        '            return enc',
        '        }',
        '        if op == "handle" {',
        '            f := FileOpen(p, "w")',
        '            h := f.Handle',
        '            f.Close()',
        '            return (h != 0 && h != -1)',
        '        }',
        '        if op == "seek" {',
        '            f := FileOpen(p, "w", "UTF-8-RAW")',
        '            f.Write("abcdef")',
        '            len := f.Length',
        '            f.Seek(2, 0)',
        '            pos := f.Pos',
        '            f.Close()',
        '            return len . ":" . pos',
        '        }',
        '        if op == "bin1" {',
        '            f := FileOpen(p, "w", "UTF-8-RAW")',
        '            f.WriteChar(-5)',
        '            f.WriteUChar(250)',
        '            f.WriteShort(-1234)',
        '            f.WriteUShort(65000)',
        '            f.WriteInt(-99999)',
        '            f.WriteUInt(3000000000)',
        '            f.Close()',
        '            f := FileOpen(p, "r", "UTF-8-RAW")',
        '            res := f.ReadChar() . ":" . f.ReadUChar() . ":" . f.ReadShort() . ":" . f.ReadUShort() . ":" . f.ReadInt() . ":" . f.ReadUInt()',
        '            f.Close()',
        '            return res',
        '        }',
        '        if op == "bin2" {',
        '            f := FileOpen(p, "w", "UTF-8-RAW")',
        '            f.WriteInt64(-123456789012)',
        '            f.WriteFloat(1.5)',
        '            f.WriteDouble(3.25)',
        '            f.Close()',
        '            f := FileOpen(p, "r", "UTF-8-RAW")',
        '            res := f.ReadInt64() . ":" . f.ReadFloat() . ":" . f.ReadDouble()',
        '            f.Close()',
        '            return res',
        '        }',
        '        if op == "raw" {',
        '            wb := Buffer(4, 0)',
        '            NumPut("uchar", 11, "uchar", 22, "uchar", 33, "uchar", 44, wb)',
        '            f := FileOpen(p, "w", "UTF-8-RAW")',
        '            nw := f.RawWrite(wb, 4)',
        '            f.Close()',
        '            rb := Buffer(4, 0)',
        '            f := FileOpen(p, "r", "UTF-8-RAW")',
        '            nr := f.RawRead(rb, 4)',
        '            f.Close()',
        '            return nw . ":" . nr . ":" . NumGet(rb, 0, "uchar") . ":" . NumGet(rb, 3, "uchar")',
        '        }',
        '    } finally {',
        '        try {',
        '            if IsObject(f)',
        '                f.Close()',
        '        }',
        '        try {',
        '            FileDelete(p)',
        '        }',
        '    }',
        '    return ""',
        '}',
        '_RunBatch() {',
    ]

    for row in rows:
        sym = row["symbol"]
        kind = row["kind"]
        cls = row["class"]
        base = sym.split(".")[-1] if cls else sym
        if kind in ("function", "command") and not cls:
            lines.append(f'    _ProbeEval("{sym}", "type", () => IsObject({base}) ? Type({base}) : "NONOBJ")')
            if dialect == "h2":
                # Official AHK_H v2 embeds ~27 stdlib functions as scripted library
                # functions (IsBuiltIn=0, lowercase name) while Rust exposes them
                # as native built-ins; verify lowercase name and exact arity/variadic flags.
                lines.append(f'    _ProbeEval("{sym}", "meta", () => StrLower({base}.Name) . ":" . {base}.MinParams . ":" . {base}.MaxParams . ":" . {base}.IsVariadic)')
            else:
                lines.append(f'    _ProbeEval("{sym}", "meta", () => {base}.Name . ":" . {base}.MinParams . ":" . {base}.MaxParams . ":" . {base}.IsBuiltIn . ":" . {base}.IsVariadic)')
            if row["min"].isdigit() and int(row["min"]) > 0:
                too_few = ", ".join(["0"] * (int(row["min"]) - 1))
                lines.append(f'    _ProbeEval("{sym}", "arity_low", () => {base}.Call({too_few}))')
            if row["max"].isdigit() and 0 < int(row["max"]) < 8:
                too_many = ", ".join(["0"] * (int(row["max"]) + 1))
                lines.append(f'    _ProbeEval("{sym}", "arity_high", () => {base}.Call({too_many}))')
            for tag, expr in SAFE_EDGE_PROBES_V2.get(base, []):
                lines.append(f'    _ProbeEval("{sym}", "edge_{tag}", () => {expr})')
        elif kind == "variable" and not cls:
            var_expr = base if (dialect not in ("v2", "v2.1") or base.startswith("A_")) else f"A_{base}"
            if base.lower() in ("a_keybdhookinstalled", "a_mousehookinstalled") or var_expr.lower() in ("a_keybdhookinstalled", "a_mousehookinstalled"):
                var_mode = "hook_bit"
            elif base.lower() in HOST_TYPE_ONLY_VARS or var_expr.lower() in HOST_TYPE_ONLY_VARS:
                var_mode = "type_only"
            elif base.lower() in HOST_DYNAMIC_VARS or var_expr.lower() in HOST_DYNAMIC_VARS:
                var_mode = "dynamic"
            else:
                var_mode = "exact"
            lines.extend([
                "    try {",
                f'        _ProbeVar("{sym}", {var_expr}, "{var_mode}")',
                "    } catch as e {",
                f'        _Out("PROBEROW|{sym}|var|ERR|" . Type(e))',
                "    }",
            ])
        elif kind == "class":
            lines.append(f'    _ProbeEval("{sym}", "class_type", () => IsObject({base}) ? Type({base}) . ":" . {base}.Prototype.__Class : "NONOBJ")')
            for tag, expr in SAFE_EDGE_PROBES_V2.get(sym, []):
                lines.append(f'    _ProbeEval("{sym}", "edge_{tag}", () => {expr})')
        elif cls and kind in ("method", "property"):
            lines.append(f'    _ProbeEval("{sym}", "has_member", () => HasProp({cls}.Prototype, "{base}") || HasMethod({cls}.Prototype, "{base}") || HasProp({cls}, "{base}") || HasMethod({cls}, "{base}"))')
            for tag, expr in SAFE_EDGE_PROBES_V2.get(sym, []):
                lines.append(f'    _ProbeEval("{sym}", "edge_{tag}", () => {expr})')

    lines.append('}')
    lines.append('_RunBatch()')
    return "\n".join(lines) + "\n"


def _build_v1_probe_source(dialect: str, rows: list[dict[str, str]]) -> str:
    lines = [
        f"; Auto-generated v1 audit batch for {dialect}",
        "#NoEnv",
        "SetBatchLines, -1",
        "_RunBatch()",
        "ExitApp",
        "_Out(s) {",
        '    FileAppend, % s . "`n", *, UTF-8',
        "}",
        "_Repr(v) {",
        '    if IsObject(v)',
        '        return "OBJ"',
        '    StringReplace, v, v, \\, \\\\, All',
        '    StringReplace, v, v, `r, \\r, All',
        '    StringReplace, v, v, `n, \\n, All',
        '    StringReplace, v, v, |, \\p, All',
        '    return v',
        "}",
        "_Round4(n) {",
        "    return Round(n, 4)",
        "}",
        "_RegExV1(s, pat) {",
        "    p := RegExMatch(s, pat, m)",
        '    return p . ":" . m1',
        "}",
        "_ArrV1() {",
        "    a := [10, 20, 30]",
        "    a.Push(40)",
        '    return a.Length() . ":" . a[4] . ":" . a.Pop()',
        "}",
        "_ObjV1() {",
        "    o := {a: 1, b: 2}",
        '    return o.Count() . ":" . o.HasKey("a") . ":" . o["b"]',
        "}",
        "_ExcV1() {",
        '    e := Exception("msg", "what", "extra")',
        '    return e.Message . ":" . e.What . ":" . e.Extra',
        "}",
        "_BindTargetV1(self, x) {",
        "    return self.v + x",
        "}",
        "_BindV1() {",
        '    o := {v: 10, m: Func("_BindTargetV1")}',
        '    fn := ObjBindMethod(o, "m", 5)',
        "    return fn.Call()",
        "}",
        "_SetBaseV1() {",
        "    o := {}",
        "    ObjSetBase(o, {k: 77})",
        "    return o.k",
        "}",
        "_RunBatch() {",
    ]
    for row in rows:
        sym = row["symbol"]
        kind = row["kind"]
        cls = row["class"]
        base = sym.split(".")[-1] if cls else sym
        if kind in ("function", "command") and not cls:
            lines.extend([
                f'    f := Func("{base}")',
                f'    if IsObject(f)',
                f'        _Out("PROBEROW|{sym}|meta|OK|" . f.Name . ":" . f.MinParams . ":" . f.MaxParams . ":" . f.IsBuiltIn . ":" . f.IsVariadic)',
                f'    else',
                f'        _Out("PROBEROW|{sym}|meta|OK|NONFUNC")',
            ])
            for tag, expr in SAFE_EDGE_PROBES_V1.get(base, []):
                lines.extend([
                    "    try {",
                    f'        val := {expr}',
                    f'        _Out("PROBEROW|{sym}|edge_{tag}|OK|" . _Repr(val))',
                    "    } catch e {",
                    f'        _Out("PROBEROW|{sym}|edge_{tag}|ERR|" . e.Message)',
                    "    }",
                ])
        elif kind == "variable" and not cls:
            if base.lower() in HOST_TYPE_ONLY_VARS:
                lines.append(f'    _Out("PROBEROW|{sym}|var|OK|TYPE_ONLY")')
            else:
                dyn = base.lower() in HOST_DYNAMIC_VARS
                lines.extend([
                    "    try {",
                    f"        val := {base}",
                    f'        _Out("PROBEROW|{sym}|var|OK|" . ({"true" if dyn else "false"} ? (val != "" ? "NONEMPTY" : "EMPTY") : _Repr(val)))',
                    "    } catch e {",
                    f'        _Out("PROBEROW|{sym}|var|ERR|ERR")',
                    "    }",
                ])
    lines.append("}")
    return "\n".join(lines) + "\n"


def _select_plan_batches(
    dialect: str,
    hasher: HandlerHasher,
    wanted_statuses: set[str],
    family: str | None = None,
    wanted_symbols: set[str] | None = None,
    limit: int = 0,
    batch_size: int = 10,
) -> tuple[list[dict[str, Any]], list[dict[str, str]], int]:
    spec = DIALECT_SPECS[dialect]
    rows = read_audit_tsv(dialect)
    if not rows:
        raise RuntimeError(f"Audit TSV missing for {dialect}. Run `init` first.")

    selected: list[dict[str, str]] = []
    skipped: list[dict[str, str]] = []
    for row in rows:
        base = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
        cur_sha = hasher.sha_for(dialect, row["kind"], row["class"], base)
        stale = is_row_stale(row, cur_sha)
        if wanted_symbols is not None:
            if row["symbol"].lower() not in wanted_symbols and base.lower() not in wanted_symbols:
                continue
        else:
            if family and row["family"] != family:
                continue
            status_ok = (row["status"] in wanted_statuses) or ("stale" in wanted_statuses and stale)
            if not status_ok:
                continue

        reason = _skip_reason(row)
        if reason:
            skipped.append({"symbol": row["symbol"], "kind": row["kind"], "reason": reason})
            continue
        selected.append(row)
        if limit and len(selected) >= limit:
            break

    bs = max(1, batch_size)
    batches: list[dict[str, Any]] = []
    for idx in range(0, len(selected), bs):
        chunk = selected[idx : idx + bs]
        batches.append(_make_batch(dialect, f"batch_{(idx // bs) + 1}", chunk))
    return batches, skipped, len(selected)


def _make_batch(dialect: str, batch_id: str, chunk: list[dict[str, str]]) -> dict[str, Any]:
    spec = DIALECT_SPECS[dialect]
    if spec["rust_dialect"] in ("v1", "h1"):
        src = _build_v1_probe_source(dialect, chunk)
    else:
        src = _build_v2_probe_source(dialect, chunk)
    return {
        "id": batch_id,
        "rows": chunk,
        "symbols": [{"symbol": r["symbol"], "kind": r["kind"]} for r in chunk],
        "source": src,
    }


def _mcp_nodes_for_batches(dialect: str, batches: list[dict[str, Any]]) -> list[dict[str, Any]]:
    interp = DIALECT_SPECS[dialect]["mcp_interpreter"]
    if not interp:
        return []
    return [
        {
            "id": b["id"],
            "tool": "run",
            "args": {"interpreter": interp, "source": b["source"]},
        }
        for b in batches
    ]


def cmd_plan(args: argparse.Namespace, hasher: HandlerHasher) -> None:
    dialect = args.dialect
    spec = DIALECT_SPECS[dialect]
    wanted_statuses = {s.strip() for s in args.status.split(",") if s.strip()}
    wanted_symbols = {s.strip().lower() for s in args.symbols.split(",") if s.strip()} if args.symbols else None
    batches, skipped, selected_count = _select_plan_batches(
        dialect,
        hasher,
        wanted_statuses=wanted_statuses,
        family=args.family,
        wanted_symbols=wanted_symbols,
        limit=args.limit,
        batch_size=args.batch_size,
    )
    serial_batches = [
        {"id": b["id"], "symbols": b["symbols"], "source": b["source"]} for b in batches
    ]
    mcp_nodes = _mcp_nodes_for_batches(dialect, batches)

    plan_doc: dict[str, Any] = {
        "dialect": dialect,
        "rust_dialect": spec["rust_dialect"],
        "mcp_interpreter": spec["mcp_interpreter"],
        "oracle_label": spec["oracle_label"],
        "selected_count": selected_count,
        "skipped_count": len(skipped),
        "skipped": skipped,
        "batches": serial_batches,
        "mcp_pipeline_run": (
            {"max_concurrency": min(4, max(1, len(mcp_nodes))), "nodes": mcp_nodes}
            if mcp_nodes
            else None
        ),
    }

    payload = json.dumps(plan_doc, indent=2)
    if args.out:
        Path(args.out).write_text(payload + "\n", encoding="utf-8")
        print(
            f"Wrote plan for {dialect}: {selected_count} executable symbols in "
            f"{len(batches)} batch(es) ({len(skipped)} skipped) -> {args.out}"
        )
    else:
        print(payload)


def find_rust_binary(explicit: str | None) -> str | None:
    if explicit:
        return explicit
    env_bin = os.environ.get("AHK_BIN")
    if env_bin and Path(env_bin).exists():
        return env_bin
    candidates = [
        REPO_ROOT / "target" / "debug" / "ahk.exe",
        REPO_ROOT / "target" / "release" / "ahk.exe",
        Path("/tmp/ahk-bugfix-target/debug/ahk"),
        REPO_ROOT / "target" / "release" / "ahk",
        REPO_ROOT / "target" / "debug" / "ahk",
    ]
    found = next((c for c in candidates if c.exists()), None)
    return str(found) if found else None


def find_ahk_mcp_binary(explicit: str | None) -> str:
    if explicit:
        p = Path(explicit)
        if not p.exists():
            raise FileNotFoundError(f"ahk-mcp binary not found: {p}")
        return str(p)
    env_bin = os.environ.get("AHK_MCP_BIN")
    candidates = [Path(env_bin)] if env_bin else []
    candidates.extend([
        REPO_ROOT.parent / "ahk-mcp" / "bin" / "ahk-mcp.exe",
        REPO_ROOT.parent / "ahk-mcp" / "bin" / "ahk-mcp",
    ])
    found = next((c for c in candidates if c.exists()), None)
    if found is None:
        raise FileNotFoundError(
            "Could not locate ahk-mcp binary; pass --ahk-mcp or set AHK_MCP_BIN."
        )
    return str(found)


class AhkMcpClient:
    """Minimal stdio JSON-RPC 2.0 client reusing one `ahk-mcp` process across waves."""

    def __init__(self, binary: str) -> None:
        self._binary = binary
        self._proc: subprocess.Popen[str] | None = None
        self._req_id = 0

    def __enter__(self) -> AhkMcpClient:
        self.start()
        return self

    def __exit__(self, *_exc: Any) -> None:
        self.close()

    def start(self) -> None:
        cmd = [self._binary, "--tool-profile", "compact"]
        oracles_cfg = REPO_ROOT.parent / "ahk-mcp" / "oracles.json"
        if oracles_cfg.is_file():
            cfg_str = str(oracles_cfg)
            if self._binary.lower().endswith(".exe") and os.name != "nt":
                m = re.match(r"^/mnt/([a-zA-Z])/(.*)$", cfg_str)
                if m:
                    cfg_str = f"{m.group(1).upper()}:\\{m.group(2).replace('/', '\\')}"
            cmd.extend(["--config", cfg_str])
        self._proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        init_resp = self._rpc(
            "initialize",
            {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "ahk-audit-registry", "version": "1.0"},
            },
        )
        if "result" not in init_resp:
            raise RuntimeError(f"ahk-mcp initialize failed: {init_resp!r}")
        self._notify("notifications/initialized")

    def close(self) -> None:
        if self._proc is None:
            return
        try:
            if self._proc.stdin:
                self._proc.stdin.close()
        except OSError:
            pass
        if self._proc.poll() is None:
            self._proc.terminate()
            try:
                self._proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self._proc.kill()
        self._proc = None

    def _notify(self, method: str, params: dict[str, Any] | None = None) -> None:
        assert self._proc and self._proc.stdin
        msg: dict[str, Any] = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        self._proc.stdin.write(json.dumps(msg) + "\n")
        self._proc.stdin.flush()

    def _rpc(self, method: str, params: dict[str, Any]) -> dict[str, Any]:
        assert self._proc and self._proc.stdin and self._proc.stdout
        self._req_id += 1
        rid = self._req_id
        self._proc.stdin.write(
            json.dumps({"jsonrpc": "2.0", "id": rid, "method": method, "params": params}) + "\n"
        )
        self._proc.stdin.flush()
        while True:
            line = self._proc.stdout.readline()
            if not line:
                rc = self._proc.poll()
                raise RuntimeError(f"ahk-mcp stdout EOF during {method} (exit={rc})")
            raw = line.strip()
            if not raw:
                continue
            try:
                obj = json.loads(raw)
            except json.JSONDecodeError:
                continue
            if obj.get("id") == rid:
                return obj

    def _tool(self, name: str, payload: dict[str, Any]) -> dict[str, Any]:
        try:
            resp = self._rpc("tools/call", {"name": name, "arguments": payload})
        except RuntimeError:
            self.close()
            self.start()
            resp = self._rpc("tools/call", {"name": name, "arguments": payload})
        if "error" in resp:
            raise RuntimeError(f"ahk-mcp {name} error: {resp['error']!r}")
        content = (resp.get("result") or {}).get("content") or []
        if not content or not isinstance(content[0].get("text"), str):
            raise RuntimeError(f"Unexpected ahk-mcp response shape: {resp!r}")
        return json.loads(content[0]["text"])

    def pipeline_run(self, payload: dict[str, Any]) -> dict[str, Any]:
        return self._tool("pipeline_run", payload)

    def probe_matrix(self, payload: dict[str, Any]) -> dict[str, Any]:
        return self._tool("probe_matrix", payload)


def _parse_probe_lines(output_text: str) -> dict[tuple[str, str], tuple[str, str]]:
    parsed: dict[tuple[str, str], tuple[str, str]] = {}
    for raw in output_text.splitlines():
        if not raw.startswith("PROBEROW|"):
            continue
        parts = raw.split("|", 4)
        if len(parts) < 5:
            continue
        _, sym, tag, kind_res, val = parts
        parsed[(sym, tag)] = (kind_res, val)
    return parsed


def _run_rust_batch(binary: str, rust_dialect: str, source: str) -> tuple[bool, str, str]:
    is_win_exe = binary.lower().endswith(".exe") and os.name != "nt"
    if is_win_exe:
        win_temp = Path("/mnt/c/Users/danalec/AppData/Local/Temp")
        win_temp.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(
            "w", suffix=".ahk", encoding="utf-8", dir=str(win_temp), delete=False
        ) as tf:
            tf.write(source)
            tmp_path = Path(tf.name)
        arg_path = rf"C:\Users\danalec\AppData\Local\Temp\{tmp_path.name}"
    else:
        with tempfile.NamedTemporaryFile("w", suffix=".ahk", encoding="utf-8", delete=False) as tf:
            tf.write(source)
            tmp_path = Path(tf.name)
        arg_path = str(tmp_path)
    try:
        proc = subprocess.run(
            [binary, f"--dialect={rust_dialect}", "--headless", arg_path],
            capture_output=True,
            text=True,
            timeout=30,
        )
        raw_out = proc.stdout.strip()
        if not raw_out:
            return False, "", proc.stderr.strip() or f"exit={proc.returncode}"
        data = json.loads(raw_out)
        console = data.get("console")
        if not isinstance(console, str):
            out_list = data.get("output") or []
            console = "\n".join(str(x) for x in out_list)
        err = data.get("error") or ""
        return bool(data.get("ok")), console, str(err)
    finally:
        tmp_path.unlink(missing_ok=True)


def _evaluate_batch_symbols(
    batch: dict[str, Any],
    oracle_step: dict[str, Any] | None,
    rust_outcome: tuple[bool, str, str] | None,
) -> dict[tuple[str, str], dict[str, Any]]:
    oracle_ok = bool(oracle_step.get("ok", True)) if oracle_step is not None else False
    oracle_rows = _parse_probe_lines((oracle_step or {}).get("output") or "")
    has_oracle = oracle_step is not None

    has_rust = rust_outcome is not None
    rust_ok, rust_text, rust_err = rust_outcome if rust_outcome is not None else (True, "", "")
    rust_rows = _parse_probe_lines(rust_text) if has_rust else {}

    out: dict[tuple[str, str], dict[str, Any]] = {}
    for entry in batch["symbols"]:
        sym = entry["symbol"]
        kind = entry["kind"]
        sym_oracle = {tag: val for (s, tag), val in oracle_rows.items() if s == sym}
        sym_rust = {tag: val for (s, tag), val in rust_rows.items() if s == sym}

        mismatches: list[str] = []
        if has_oracle and not oracle_ok and not sym_oracle:
            mismatches.append(f"oracle_batch_err:{(oracle_step or {}).get('errors', [])}")
        if has_rust and not rust_ok and not sym_rust:
            mismatches.append(f"rust_batch_err:{rust_err[:120]}")

        all_tags = sorted(set(sym_oracle.keys()) | set(sym_rust.keys()))
        if has_oracle and has_rust:
            if not all_tags:
                mismatches.append("no_probe_output")
            for tag in all_tags:
                ov = sym_oracle.get(tag)
                rv = sym_rust.get(tag)
                if ov != rv:
                    mismatches.append(f"{tag}:oracle={ov!r},rust={rv!r}")
        elif has_oracle and not sym_oracle:
            mismatches.append("missing_oracle_output")

        out[(sym, kind)] = {
            "symbol": sym,
            "kind": kind,
            "status": "verified" if not mismatches else "bug",
            "checks": len(all_tags),
            "mismatches": mismatches,
        }
    return out


def _apply_results_to_tsv(
    dialect: str,
    hasher: HandlerHasher,
    symbol_results: dict[tuple[str, str], dict[str, Any]],
    source: str = "pipeline_run",
) -> None:
    oracle_label = DIALECT_SPECS[dialect]["oracle_label"]
    rows = read_audit_tsv(dialect)
    for row in rows:
        res = symbol_results.get((row["symbol"], row["kind"]))
        if not res:
            continue
        base = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
        cur_sha = hasher.sha_for(dialect, row["kind"], row["class"], base)
        row["status"] = res["status"]
        row["oracle"] = oracle_label
        row["handler_sha"] = cur_sha
        if res["status"] == "verified":
            row["notes"] = f"{source}:{res['checks']}_checks"
        else:
            row["notes"] = "; ".join(res["mismatches"][:3])
    write_audit_tsv(dialect, rows)


def cmd_ingest(args: argparse.Namespace, hasher: HandlerHasher) -> None:
    plan = json.loads(Path(args.plan).read_text(encoding="utf-8"))
    dialect = plan["dialect"]
    rust_dialect = plan["rust_dialect"]
    oracle_label = plan["oracle_label"]
    rust_bin = find_rust_binary(args.binary)

    mcp_steps: dict[str, Any] = {}
    if args.mcp_result:
        mcp_data = json.loads(Path(args.mcp_result).read_text(encoding="utf-8"))
        mcp_steps = mcp_data.get("steps") or {}

    symbol_results: dict[tuple[str, str], dict[str, Any]] = {}
    for batch in plan["batches"]:
        bid = batch["id"]
        oracle_step = mcp_steps.get(bid) if mcp_steps else None
        rust_out = _run_rust_batch(rust_bin, rust_dialect, batch["source"]) if rust_bin else None
        symbol_results.update(_evaluate_batch_symbols(batch, oracle_step, rust_out))

    passed = sum(1 for v in symbol_results.values() if v["status"] == "verified")
    failed = sum(1 for v in symbol_results.values() if v["status"] != "verified")
    print(f"Ingest {dialect} ({oracle_label}): passed={passed} mismatches={failed}")
    for (sym, _kind), info in symbol_results.items():
        if info["mismatches"]:
            print(f"  BUG  {sym}: {'; '.join(info['mismatches'][:3])}")
        else:
            print(f"  OK   {sym} ({info['checks']} checks)")

    if args.out_diff:
        serial = {f"{k[0]}:{k[1]}": v for k, v in symbol_results.items()}
        Path(args.out_diff).write_text(json.dumps(serial, indent=2) + "\n", encoding="utf-8")

    if args.update:
        _apply_results_to_tsv(dialect, hasher, symbol_results)
        print(f"Updated {audit_tsv_path(dialect).relative_to(REPO_ROOT)}")


def _run_wave_with_bisect(
    client: AhkMcpClient,
    rust_bin: str,
    dialect: str,
    wave: list[dict[str, Any]],
    concurrency: int,
) -> dict[tuple[str, str], dict[str, Any]]:
    spec = DIALECT_SPECS[dialect]
    rust_dialect = spec["rust_dialect"]
    mcp_payload = {
        "max_concurrency": min(concurrency, max(1, len(wave))),
        "nodes": _mcp_nodes_for_batches(dialect, wave),
    }

    with ThreadPoolExecutor(max_workers=max(1, len(wave))) as pool:
        rust_futs = {
            b["id"]: pool.submit(_run_rust_batch, rust_bin, rust_dialect, b["source"])
            for b in wave
        }
        mcp_res = client.pipeline_run(mcp_payload)
        rust_outs = {bid: fut.result() for bid, fut in rust_futs.items()}

    mcp_steps = mcp_res.get("steps") or {}
    wave_results: dict[tuple[str, str], dict[str, Any]] = {}
    bisect_batches: list[dict[str, Any]] = []

    for b in wave:
        bid = b["id"]
        o_step = mcp_steps.get(bid, {})
        o_ok = bool(o_step.get("ok", False))
        o_rows = _parse_probe_lines(o_step.get("output") or "")
        r_ok, r_text, _ = rust_outs[bid]
        r_rows = _parse_probe_lines(r_text)

        needs_bisect = len(b["rows"]) > 1 and (not o_ok or not r_ok)
        if needs_bisect:
            for idx, single_row in enumerate(b["rows"], start=1):
                bisect_batches.append(
                    _make_batch(dialect, f"{bid}_iso_{idx}", [single_row])
                )
        else:
            wave_results.update(_evaluate_batch_symbols(b, o_step, rust_outs[bid]))

    if bisect_batches:
        for idx in range(0, len(bisect_batches), concurrency):
            sub_wave = bisect_batches[idx : idx + concurrency]
            wave_results.update(
                _run_wave_with_bisect(client, rust_bin, dialect, sub_wave, concurrency)
            )
    return wave_results


def cmd_sweep(args: argparse.Namespace, hasher: HandlerHasher) -> int:
    dialects = _target_dialects(args.dialect)
    wanted_statuses = {s.strip() for s in args.status.split(",") if s.strip()}
    wanted_symbols = {s.strip().lower() for s in args.symbols.split(",") if s.strip()} if args.symbols else None
    concurrency = max(1, min(8, args.concurrency))

    plans: list[tuple[str, list[dict[str, Any]], int, int]] = []
    for d in dialects:
        spec = DIALECT_SPECS[d]
        if not spec["mcp_interpreter"]:
            print(f"{d}: skipped (no external ahk-mcp oracle configured)")
            continue
        batches, skipped, selected_count = _select_plan_batches(
            d,
            hasher,
            wanted_statuses=wanted_statuses,
            family=args.family,
            wanted_symbols=wanted_symbols,
            limit=args.limit,
            batch_size=args.batch_size,
        )
        print(f"{d}: queued={selected_count} batch(es)={len(batches)} skipped={len(skipped)}")
        if batches:
            plans.append((d, batches, selected_count, len(skipped)))

    with_isolated = bool(getattr(args, "with_isolated_desktop", False))
    if args.dry_run:
        if with_isolated:
            _sweep_isolated_desktop(args, hasher, wanted_statuses, wanted_symbols)
        return 0
    if not plans and not with_isolated:
        return 0

    rust_bin = None
    if plans:
        rust_bin = find_rust_binary(args.binary)
        if not rust_bin:
            raise FileNotFoundError("Could not find compiled Rust ahk binary; pass --binary or set AHK_BIN.")
    mcp_bin = find_ahk_mcp_binary(args.ahk_mcp)

    full_report: dict[str, Any] = {}
    with AhkMcpClient(mcp_bin) as client:
        for d, batches, selected_count, skipped_count in plans:
            dialect_results: dict[tuple[str, str], dict[str, Any]] = {}
            total_waves = (len(batches) + concurrency - 1) // concurrency
            for w_idx in range(total_waves):
                wave = batches[w_idx * concurrency : (w_idx + 1) * concurrency]
                wave_res = _run_wave_with_bisect(client, rust_bin, d, wave, concurrency)
                dialect_results.update(wave_res)
                if not args.no_update:
                    _apply_results_to_tsv(d, hasher, wave_res)
                w_ok = sum(1 for v in wave_res.values() if v["status"] == "verified")
                w_bug = len(wave_res) - w_ok
                print(
                    f"  [{d}] wave {w_idx + 1}/{total_waves}: "
                    f"+{w_ok} verified, +{w_bug} mismatch"
                )

            passed = sum(1 for v in dialect_results.values() if v["status"] == "verified")
            failed = len(dialect_results) - passed
            print(f"Finished {d}: selected={selected_count} skipped={skipped_count} verified={passed} mismatches={failed}")
            bugs = [v for v in dialect_results.values() if v["mismatches"]]
            for item in bugs[:10]:
                print(f"    BUG {item['symbol']} ({item['kind']}): {'; '.join(item['mismatches'][:2])}")

            full_report[d] = {
                "oracle": DIALECT_SPECS[d]["oracle_label"],
                "selected": selected_count,
                "skipped": skipped_count,
                "verified": passed,
                "mismatches": failed,
                "bugs": bugs,
            }

    if with_isolated:
        isolated = _sweep_isolated_desktop(
            args, hasher, wanted_statuses, wanted_symbols
        )
        for d, part in isolated.items():
            full_report.setdefault(d, {}).update(part)

    if args.report:
        Path(args.report).write_text(json.dumps(full_report, indent=2) + "\n", encoding="utf-8")
        print(f"Wrote sweep report -> {args.report}")
    return 0


def _sweep_isolated_desktop(
    args: argparse.Namespace,
    hasher: HandlerHasher,
    wanted_statuses: set[str],
    wanted_symbols: set[str] | None,
) -> dict[str, Any]:
    """The rows of the unsafe classes, each one a script on the isolated desktop."""
    report: dict[str, Any] = {}
    selected: dict[str, list[dict[str, str]]] = {}
    for d in _target_dialects(args.dialect):
        if not DIALECT_SPECS[d]["mcp_interpreter"]:
            continue
        rows = _select_isolated_rows(
            d,
            hasher,
            wanted_statuses=wanted_statuses,
            family=args.family,
            wanted_symbols=wanted_symbols,
            limit=args.limit,
        )
        print(f"{d}: isolated desktop queued={len(rows)} row(s)")
        if rows:
            selected[d] = rows
    if args.dry_run or not selected:
        return report

    mcp_bin = find_ahk_mcp_binary(args.ahk_mcp)
    with AhkMcpClient(mcp_bin) as client:
        for d, rows in selected.items():
            results = _run_isolated_desktop(client, d, rows, chunk=args.batch_size)
            measured = {
                key: value for key, value in results.items() if value["status"] != "unmeasured"
            }
            if not args.no_update and measured:
                _apply_results_to_tsv(d, hasher, measured, source="isolated-desktop")
            passed = sum(1 for v in results.values() if v["status"] == "verified")
            unmeasured = len(results) - len(measured)
            failed = len(measured) - passed
            print(f"Finished {d} (isolated desktop): verified={passed} mismatches={failed} unmeasured={unmeasured}")
            for info in results.values():
                if info["mismatches"]:
                    print(f"    BUG {info['symbol']}: {'; '.join(info['mismatches'][:2])}")
            report[d] = {
                "oracle": DIALECT_SPECS[d]["oracle_label"],
                "isolated_desktop": {
                    "selected": len(rows),
                    "verified": passed,
                    "mismatches": failed,
                    "bugs": [v for v in results.values() if v["mismatches"]],
                },
            }
    return report


def _validate_test_ref(ref_spec: str) -> list[str]:
    missing: list[str] = []
    for item in [x.strip() for x in re.split(r"[;,]", ref_spec) if x.strip()]:
        file_part, _, fn_part = item.partition("::")
        rel = Path(file_part)
        candidates = [
            REPO_ROOT / rel,
            TESTS_DIR / rel,
            REPO_ROOT / "crates" / "ahk" / rel,
        ]
        found = next((c for c in candidates if c.exists()), None)
        if found is None:
            missing.append(f"missing test file {item!r}")
            continue
        if fn_part:
            txt = found.read_text(encoding="utf-8")
            if f"fn {fn_part}" not in txt:
                missing.append(f"missing test fn {fn_part!r} in {found.relative_to(REPO_ROOT)}")
    return missing


def cmd_mark(args: argparse.Namespace, hasher: HandlerHasher) -> None:
    dialect = args.dialect
    rows = read_audit_tsv(dialect)
    targets = {s.strip().lower() for s in args.symbols.split(",") if s.strip()}
    if args.test_ref:
        errs = _validate_test_ref(args.test_ref)
        if errs:
            raise ValueError("; ".join(errs))

    updated = 0
    for row in rows:
        base = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
        if row["symbol"].lower() in targets or base.lower() in targets:
            row["status"] = args.status
            if args.oracle is not None:
                row["oracle"] = args.oracle
            elif not row["oracle"]:
                row["oracle"] = DIALECT_SPECS[dialect]["oracle_label"]
            if args.test_ref is not None:
                row["test_ref"] = args.test_ref
            if args.notes is not None:
                row["notes"] = args.notes
            row["handler_sha"] = hasher.sha_for(dialect, row["kind"], row["class"], base)
            updated += 1
    if updated == 0:
        raise ValueError(f"No matching symbols for {sorted(targets)} in {dialect}")
    write_audit_tsv(dialect, rows)
    print(f"Marked {updated} row(s) in {dialect} as {args.status}")


def cmd_check(dialects: list[str], hasher: HandlerHasher, fail_stale: bool) -> int:
    errors: list[str] = []
    stale_rows: list[str] = []

    for d in dialects:
        path = audit_tsv_path(d)
        if not path.exists():
            errors.append(f"{d}: audit TSV missing ({path.relative_to(REPO_ROOT)})")
            continue
        audit_rows = read_audit_tsv(d)
        surf_rows = load_surface_rows(d)
        audit_keys = {(r["symbol"], r["kind"]) for r in audit_rows}
        surf_keys = {(r["symbol"], r["kind"]) for r in surf_rows}

        if len(audit_keys) != len(audit_rows):
            errors.append(f"{d}: duplicate (symbol, kind) rows in audit TSV")
        missing = surf_keys - audit_keys
        orphan = audit_keys - surf_keys
        if missing:
            errors.append(f"{d}: missing {len(missing)} surface rows (sample: {sorted(missing)[:3]})")
        if orphan:
            errors.append(f"{d}: {len(orphan)} orphaned audit rows (sample: {sorted(orphan)[:3]})")

        for row in audit_rows:
            if row["status"] not in VALID_STATUSES:
                errors.append(f"{d}: invalid status {row['status']!r} on {row['symbol']}")
            if row["test_ref"]:
                errors.extend(f"{d} ({row['symbol']}): {e}" for e in _validate_test_ref(row["test_ref"]))
            base = row["symbol"].split(".")[-1] if row["class"] else row["symbol"]
            cur_sha = hasher.sha_for(d, row["kind"], row["class"], base)
            if is_row_stale(row, cur_sha):
                stale_rows.append(f"{d}:{row['symbol']} ({row['handler_sha']} != {cur_sha})")

    if stale_rows:
        print(f"WARNING: {len(stale_rows)} stale verified symbol(s): {', '.join(stale_rows[:8])}")
        if fail_stale:
            errors.append(f"{len(stale_rows)} stale verified symbol(s)")

    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1

    print(f"audit_registry check passed across {len(dialects)} dialect(s): 0 missing, 0 orphans, {len(stale_rows)} stale.")
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="AHK audit registry & ahk-mcp pipeline_run orchestrator")
    sub = p.add_subparsers(dest="cmd", required=True)

    for name in ("init", "sync"):
        sp = sub.add_parser(name, help="Initialize or synchronize audit TSVs against surface TSVs")
        sp.add_argument("--dialect", default="all", help="Comma-separated dialects or 'all'")

    sp_sum = sub.add_parser("summary", help="Print status counts by dialect and family")
    sp_sum.add_argument("--dialect", default="all", help="Comma-separated dialects or 'all'")
    sp_sum.add_argument("--json", action="store_true", help="Emit JSON summary")

    sp_plan = sub.add_parser("plan", help="Generate batched probes and ahk-mcp pipeline_run JSON")
    sp_plan.add_argument("--dialect", required=True, choices=list(DIALECT_SPECS.keys()))
    sp_plan.add_argument("--family", default=None, help="Filter by family (e.g. strings, files)")
    sp_plan.add_argument("--status", default="unreviewed,stale", help="Comma-separated target statuses")
    sp_plan.add_argument("--symbols", default=None, help="Explicit comma-separated symbols")
    sp_plan.add_argument("--limit", type=int, default=20, help="Max executable symbols (0 = unlimited)")
    sp_plan.add_argument("--batch-size", type=int, default=10, help="Symbols per batched AHK script")
    sp_plan.add_argument("--out", default=None, help="Output JSON path (stdout if omitted)")

    sp_ing = sub.add_parser("ingest", help="Compare ahk-mcp pipeline_run output against Rust --binary")
    sp_ing.add_argument("--plan", required=True, help="Plan JSON emitted by `plan`")
    sp_ing.add_argument("--mcp-result", default=None, help="JSON returned by ahk-mcp:pipeline_run")
    sp_ing.add_argument("--binary", default=None, help="Path to compiled ahk binary for --headless diff")
    sp_ing.add_argument("--update", action="store_true", help="Write verified/bug verdicts back into audit TSV")
    sp_ing.add_argument("--out-diff", default=None, help="Optional JSON path for detailed diff")

    sp_mark = sub.add_parser("mark", help="Manually set status/test_ref/notes for specific symbols")
    sp_mark.add_argument("--dialect", required=True, choices=list(DIALECT_SPECS.keys()))
    sp_mark.add_argument("--symbols", required=True, help="Comma-separated symbol names")
    sp_mark.add_argument("--status", required=True, choices=sorted(VALID_STATUSES))
    sp_mark.add_argument("--test-ref", default=None, help="Test file or file::fn reference under crates/ahk/tests")
    sp_mark.add_argument("--oracle", default=None, help="Override oracle string")
    sp_mark.add_argument("--notes", default=None, help="Optional notes")

    sp_chk = sub.add_parser("check", help="Validate 100% surface coverage, test refs, and staleness")
    sp_chk.add_argument("--dialect", default="all", help="Comma-separated dialects or 'all'")
    sp_chk.add_argument("--fail-stale", action="store_true", help="Exit non-zero if verified symbols have drifted")

    sp_sw = sub.add_parser("sweep", help="Fully automate ahk-mcp pipeline_run differential sweep")
    sp_sw.add_argument("--dialect", default="v2.1,v2,v1,h1,h2,ks", help="Comma-separated dialects or 'all'")
    sp_sw.add_argument("--family", default=None, help="Filter by family")
    sp_sw.add_argument("--status", default="unreviewed,stale", help="Comma-separated target statuses")
    sp_sw.add_argument("--symbols", default=None, help="Explicit comma-separated symbols")
    sp_sw.add_argument("--limit", type=int, default=0, help="Max executable symbols per dialect (0 = all)")
    sp_sw.add_argument("--batch-size", type=int, default=12, help="Symbols per batched AHK script")
    sp_sw.add_argument("--concurrency", type=int, default=4, help="Parallel nodes per ahk-mcp pipeline_run wave (1..8)")
    sp_sw.add_argument("--binary", default=None, help="Path to compiled Rust ahk binary")
    sp_sw.add_argument("--ahk-mcp", default=None, help="Path to ahk-mcp binary")
    sp_sw.add_argument("--no-update", action="store_true", help="Evaluate without writing audit TSV updates")
    sp_sw.add_argument("--dry-run", action="store_true", help="Print plan counts without invoking ahk-mcp")
    sp_sw.add_argument(
        "--with-isolated-desktop",
        action="store_true",
        help="Also run the rows of the unsafe classes as one script each, on the "
        "isolated desktop that probe_matrix runs (Gui, Menu, MenuBar, InputHook, ClipboardAll)",
    )
    sp_sw.add_argument("--report", default=None, help="Optional JSON report path")

    return p


def main() -> int:
    parser = build_parser()
    args = parser.parse_args()
    hasher = HandlerHasher()

    if args.cmd in ("init", "sync"):
        cmd_init_or_sync(_target_dialects(args.dialect), hasher)
        return 0
    if args.cmd == "summary":
        cmd_summary(_target_dialects(args.dialect), hasher, args.json)
        return 0
    if args.cmd == "plan":
        cmd_plan(args, hasher)
        return 0
    if args.cmd == "ingest":
        cmd_ingest(args, hasher)
        return 0
    if args.cmd == "mark":
        cmd_mark(args, hasher)
        return 0
    if args.cmd == "check":
        return cmd_check(_target_dialects(args.dialect), hasher, args.fail_stale)
    if args.cmd == "sweep":
        return cmd_sweep(args, hasher)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
