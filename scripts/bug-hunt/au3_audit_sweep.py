#!/usr/bin/env python3
"""Automated differential audit sweep for `crates/ahk/reference/audit/au3.tsv`.

Compares AutoIt v3.3.18.0 probes against official `AutoIt3_x64.exe` and
`target/release/ahk.exe --dialect=au3 --auto-ok --headless-gui`, updating
`au3.tsv` honestly with `verified`, `bug`, or `host-only` plus `handler_sha`.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import au3_oracle_gate as gate  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parents[2]
AU3_TSV = REPO_ROOT / "crates" / "ahk" / "reference" / "audit" / "au3.tsv"
AU3_SRC_DIR = REPO_ROOT / "crates" / "ahk" / "src" / "au3"

# Symbols whose safe differential behavior can be checked as single-line AutoIt expressions.
# Each entry maps lowercase symbol -> (mode, snippet) where mode is:
#   "expr": snippet evaluates to a value printed via _P(sym, val)
#   "stmt": snippet calls _P(sym, ...) itself
#   "macro": compares @macro value/type
#   "option": checks Opt(name) get/set roundtrip
#   "directive": checks directive parses and executes cleanly
DYNAMIC_MACROS = {
    "appdatacommondir", "appdatadir", "autoitexe", "autoitpid", "autoitversion",
    "autoitx64", "commonfilesdir", "computername", "comspec", "cpuarch",
    "desktopcommondir", "desktopdepth", "desktopdir", "desktopheight", "desktoprefresh",
    "desktopwidth", "documentscommondir", "favoritescommondir", "favoritesdir",
    "homedrive", "homepath", "homeshare", "hour", "ipaddress1", "ipaddress2",
    "ipaddress3", "ipaddress4", "kblayout", "localappdatadir", "logondnsdomain",
    "logondomain", "logonserver", "mday", "min", "mon", "msec", "muilang",
    "mydocumentsdir", "osarch", "osbuild", "oslang", "osservicepack", "ostype",
    "osversion", "programfilesdir", "programscommondir", "programsdir",
    "scriptdir", "scriptfullpath", "scriptlinenumber", "scriptname", "sec",
    "startmenucommondir", "startmenudir", "startupcommondir", "startupdir",
    "systemdir", "tempdir", "userprofiledir", "username", "windowsdir", "wday",
    "yday", "year", "workingdir", "sw_showdefault", "sw_show", "sw_hide",
    "sw_minimize", "sw_maximize", "sw_restore", "sw_disable", "sw_enable",
    "sw_showminnoactive", "sw_showna", "sw_shownoactivate", "sw_shownormal",
    "sw_showminimized", "sw_showmaximized", "sw_lock", "sw_unlock",
}

HOST_ONLY_SYMBOLS = {
    # Hardware / destructive / interactive / OS-mutating functions
    "blockinput", "cdtray", "drivemapadd", "drivemapdel", "drivesetlabel",
    "filerecycle", "filerecycleempty", "ftpSetproxy".lower(), "httpsetproxy",
    "httpsetuseragent", "inetget", "inetgetinfo", "inetgetsize", "inetread",
    "inetclose", "inputbox", "mouseclick", "mouseclickdrag", "mousedown",
    "mousemove", "mouseup", "mousewheel", "msgbox", "ping", "processclose",
    "processsetpriority", "progressoff", "progresson", "progressset",
    "regdelete", "regwrite", "run", "runas", "runaswait", "runwait",
    "send", "sendkeepactive", "shellexecute", "shellexecutewait", "shutdown",
    "soundplay", "soundsetwavevolume", "splashimageon", "splashoff",
    "splashtexton", "beep", "clipput", "winactivate", "winclose", "winflash",
    "winkill", "winmenuselectitem", "winminimizeall", "winminimizeallundo",
    "winmove", "winsetontop", "winsetstate", "winsettitle", "winsettrans",
    "controlclick", "controlcommand", "controldisable", "controlenable",
    "controlfocus", "controlhide", "controllistview", "controlmove",
    "controlsend", "controlsettext", "controlshow", "controltreeview",
    "envset", "envupdate", "filechangedir", "filecopy", "filedelete",
    "fileinstall", "filemove", "filesetattrib", "filesettime", "dircopy",
    "dirmove", "dirremove", "inidelete", "iniwrite", "iniwritesection",
    "inirenamesection", "tooltip", "traytip", "trayseticon", "traysetpauseicon",
    "traysetstate", "traysettooltip", "traysetclick", "traysetonevent",
    "hotkeyset", "stderrread", "stdinwrite", "stdioclose", "stdoutread",
    "objget", "objevent", "objcreateinterface", "break",
    # Directives & context-only macros/calls
    "#requireadmin", "#include", "#include-once", "#onautoitstartregister",
    "dllcalladdress",
    "@com_eventobj", "@exitcode", "@exitmethod", "@gui_ctrlhandle", "@gui_ctrlid",
    "@gui_dragfile", "@gui_dragid", "@gui_dropid", "@gui_winhandle", "@tray_id",
}


def build_func_probes() -> dict[str, tuple[str, str]]:
    p: dict[str, tuple[str, str]] = {}
    exprs = {
        # binary
        "binary": 'Binary("ABC")',
        "binarylen": 'BinaryLen(Binary("ABCD"))',
        "binarymid": 'BinaryMid(Binary("ABCDEF"), 2, 3)',
        "binarytostring": 'BinaryToString(Binary("Hi"))',
        # bitwise
        "bitand": 'BitAND(0x0F, 0x36)',
        "bitnot": 'BitNOT(0)',
        "bitor": 'BitOR(0x01, 0x04)',
        "bitrotate": 'BitRotate(1, 3, "B")',
        "bitshift": 'BitShift(1, -4) & "|" & BitShift(16, 2)',
        "bitxor": 'BitXOR(0x0F, 0x05)',
        # types
        "isadmin": 'IsInt(IsAdmin())',
        "isarray": 'IsArray(StringSplit("a,b", ",")) & "|" & IsArray(1)',
        "isbinary": 'IsBinary(Binary("x")) & "|" & IsBinary("x")',
        "isbool": 'IsBool(True) & "|" & IsBool(1)',
        "isdeclared": 'IsDeclared("__no_var_xyz__")',
        "isdllstruct": 'IsDllStruct(DllStructCreate("int")) & "|" & IsDllStruct(1)',
        "isfloat": 'IsFloat(1.5) & "|" & IsFloat(1)',
        "isfunc": 'IsFunc(StringLen) & "|" & IsFunc(1)',
        "ishwnd": 'IsHWnd(HWnd(1)) & "|" & IsHWnd(Ptr(1))',
        "isint": 'IsInt(42) & "|" & IsInt(42.5)',
        "iskeyword": 'IsKeyword(Default) & "|" & IsKeyword(Null) & "|" & IsKeyword(1)',
        "ismap": 'IsMap(1)',
        "isnumber": 'IsNumber(1) & "|" & IsNumber(1.5) & "|" & IsNumber("1")',
        "isobj": 'IsObj(1)',
        "isptr": 'IsPtr(Ptr(1)) & "|" & IsPtr(HWnd(1))',
        "isstring": 'IsString("a") & "|" & IsString(1)',
        # strings
        "string": 'String(123) & "|" & String(1.5) & "|" & String(True)',
        "stringaddcr": 'StringLen(StringAddCR("a" & @LF & "b"))',
        "stringcompare": 'StringCompare("abc", "ABC") & "|" & StringCompare("abc", "ABC", 1)',
        "stringformat": 'StringFormat("%04d|%s|%.2f", 7, "ok", 3.5)',
        "stringfromasciiarray": 'StringFromASCIIArray(StringToASCIIArray("ABC"))',
        "stringinstr": 'StringInStr("Hello World", "world") & "|" & StringInStr("Hello World", "world", 1)',
        "stringisalnum": 'StringIsAlNum("Ab12") & "|" & StringIsAlNum("Ab!")',
        "stringisalpha": 'StringIsAlpha("Abc") & "|" & StringIsAlpha("Ab1")',
        "stringisascii": 'StringIsASCII("abc") & "|" & StringIsASCII(ChrW(260))',
        "stringisdigit": 'StringIsDigit("12345") & "|" & StringIsDigit("-12")',
        "stringisfloat": 'StringIsFloat("1.5") & "|" & StringIsFloat("1")',
        "stringisint": 'StringIsInt("-42") & "|" & StringIsInt("42.5")',
        "stringislower": 'StringIsLower("abc") & "|" & StringIsLower("Abc")',
        "stringisspace": 'StringIsSpace(" \t") & "|" & StringIsSpace(" a")',
        "stringisupper": 'StringIsUpper("ABC") & "|" & StringIsUpper("Abc")',
        "stringisxdigit": 'StringIsXDigit("deadBEEF") & "|" & StringIsXDigit("xyz")',
        "stringleft": 'StringLeft("abcdef", 3)',
        "stringlen": 'StringLen("hello")',
        "stringlower": 'StringLower("HeLLo")',
        "stringmid": 'StringMid("abcdef", 2, 3)',
        "stringregexp": 'StringRegExp("abc123", "\\d+")',
        "stringregexpreplace": 'StringRegExpReplace("a1b2", "(\\d)", "[$1]")',
        "stringreplace": 'StringReplace("a-b-c", "-", "_") & "|" & @extended',
        "stringright": 'StringRight("abcdef", 2)',
        "stringsplit": 'StringSplit("a,b,c", ",")[0] & "|" & StringSplit("a,b,c", ",")[2]',
        "stringstripcr": 'StringStripCR("a" & @CR & "b")',
        "stringstripws": 'StringStripWS("  a   b  ", 7)',
        "stringtoarray": 'StringToASCIIArray("A")[0]',
        "stringtoasciiarray": 'StringToASCIIArray("AB")[1]',
        "stringtobinary": 'StringToBinary("Hi")',
        "stringtrimleft": 'StringTrimLeft("abcdef", 2)',
        "stringtrimright": 'StringTrimRight("abcdef", 2)',
        "stringupper": 'StringUpper("HeLLo")',
        "stringreverse": 'StringReverse("abcd")',
        # core math & conversion & meta
        "abs": 'Abs(-42) & "|" & Abs(-3.5)',
        "acos": 'Round(ACos(1), 4)',
        "asc": 'Asc("A")',
        "ascw": 'AscW("A")',
        "asin": 'Round(ASin(0), 4)',
        "atan": 'Round(ATan(1), 4)',
        "ceiling": 'Ceiling(3.1) & "|" & Ceiling(-3.1)',
        "chr": 'Chr(65)',
        "chrw": 'ChrW(65)',
        "cos": 'Round(Cos(0), 4)',
        "dec": 'Dec("FF") & "|" & Dec("10")',
        "execute": 'Execute("1 + 2 * 3")',
        "exp": 'Round(Exp(0), 4)',
        "floor": 'Floor(3.9) & "|" & Floor(-3.1)',
        "funcname": 'FuncName(StringLen)',
        "hex": 'Hex(255, 4)',
        "hwnd": 'VarGetType(HWnd(1))',
        "int": 'Int(3.9) & "|" & Int(-3.9) & "|" & Int("42")',
        "log": 'Round(Log(1), 4)',
        "mod": 'Mod(10, 3)',
        "number": 'Number("42") & "|" & Number("3.5") & "|" & Number("abc")',
        "ptr": 'VarGetType(Ptr(1))',
        "random": 'IsNumber(Random(1, 10))',
        "round": 'Round(3.456, 2) & "|" & Round(3.6)',
        "sin": 'Round(Sin(0), 4)',
        "sqrt": 'Sqrt(9)',
        "srandom": 'VarGetType(SRandom(123))',
        "tan": 'Round(Tan(0), 4)',
        "ubound": 'UBound(StringSplit("a,b", ","))',
        "vargettype": 'VarGetType(1) & "|" & VarGetType(1.5) & "|" & VarGetType("a") & "|" & VarGetType(True) & "|" & VarGetType(Null)',
        "timerinit": 'IsNumber(TimerInit())',
        "timerdiff": 'TimerDiff(TimerInit()) >= 0',
        "seterror": 'SetError(7, 9, "ret") & "|" & @error & "|" & @extended',
        "setextended": 'SetExtended(5, "x") & "|" & @extended',
        "call": 'Call("StringLen", "abcd")',
        "eval": 'Eval("_nonexistent_xyz_") & "|" & @error',
        "autoitwingettitle": 'VarGetType(AutoItWinGetTitle())',
        "consoleread": 'VarGetType(ConsoleRead())',
        "consolewrite": 'ConsoleWrite("")',
        "consolewriteerror": 'IsInt(ConsoleWriteError(""))',
        "sleep": 'IsInt(Sleep(1))',
        "environment": '',
        "envget": 'VarGetType(EnvGet("PATH"))',
        "clipget": 'VarGetType(ClipGet())',
        "mousegetcursor": 'IsInt(MouseGetCursor())',
        "mousegetpos": 'UBound(MouseGetPos())',
        "pixelgetcolor": 'IsInt(PixelGetColor(0, 0))',
        "pixelchecksum": 'IsNumber(PixelChecksum(0, 0, 2, 2))',
        "processexists": 'ProcessExists("__no_such_proc_au3_audit__.exe")',
        "processlist": 'UBound(ProcessList()) > 0',
        "processwait": 'ProcessWait("__no_such_proc_au3_audit__.exe", 1)',
        "processwaitclose": 'ProcessWaitClose("__no_such_proc_au3_audit__.exe", 1)',
        "winexists": 'WinExists("__no_such_win_au3_audit__")',
        "winactive": 'WinActive("__no_such_win_au3_audit__")',
        "wingetstate": 'WinGetState("__no_such_win_au3_audit__")',
        "wingettitle": 'WinGetTitle("__no_such_win_au3_audit__")',
        "wingettext": 'WinGetText("__no_such_win_au3_audit__")',
        "wingetclasslist": 'WinGetClassList("__no_such_win_au3_audit__")',
        "wingethandle": 'WinGetHandle("__no_such_win_au3_audit__") & "|" & @error',
        "wingetprocess": 'WinGetProcess("__no_such_win_au3_audit__")',
        "wingetpos": 'WinGetPos("__no_such_win_au3_audit__") & "|" & @error',
        "wingetclientsize": 'WinGetClientSize("__no_such_win_au3_audit__") & "|" & @error',
        "winlist": 'IsArray(WinList())',
        "winwait": 'WinWait("__no_such_win_au3_audit__", "", 1)',
        "winwaitactive": 'WinWaitActive("__no_such_win_au3_audit__", "", 1)',
        "winwaitclose": 'WinWaitClose("__no_such_win_au3_audit__", "", 1)',
        "winwaitnotactive": 'WinWaitNotActive("__no_such_win_au3_audit__", "", 1)',
        "controlgetfocus": 'ControlGetFocus("__no_such_win_au3_audit__") & "|" & @error',
        "controlgethandle": 'ControlGetHandle("__no_such_win_au3_audit__", "", "Edit1") & "|" & @error',
        "controlgetpos": 'ControlGetPos("__no_such_win_au3_audit__", "", "Edit1") & "|" & @error',
        "controlgettext": 'ControlGetText("__no_such_win_au3_audit__", "", "Edit1") & "|" & @error',
        "statusbargettext": 'StatusbarGetText("__no_such_win_au3_audit__") & "|" & @error',
        "drivegetdrive": 'IsArray(DriveGetDrive("FIXED"))',
        "drivegetfilesystem": 'VarGetType(DriveGetFileSystem("C:\\"))',
        "drivegetlabel": 'VarGetType(DriveGetLabel("C:\\"))',
        "drivegetserial": 'VarGetType(DriveGetSerial("C:\\"))',
        "drivegettype": 'DriveGetType("C:\\")',
        "drivemapget": 'DriveMapGet("Q:") & "|" & @error',
        "drivespacefree": 'DriveSpaceFree("C:\\") > 0',
        "drivespacetotal": 'DriveSpaceTotal("C:\\") > 0',
        "drivestatus": 'DriveStatus("C:\\")',
        "fileexists": 'FileExists("C:\\") & "|" & FileExists("C:\\__no_such_au3_audit_999__")',
        "filegetattrib": 'FileGetAttrib("C:\\")',
        "filegetlongname": 'FileGetLongName("C:\\")',
        "filegetshortname": 'VarGetType(FileGetShortName("C:\\"))',
        "filegetsize": 'FileGetSize("C:\\__no_such_au3_audit_999__")',
        "filegettime": 'FileGetTime("C:\\__no_such_au3_audit_999__") & "|" & @error',
        "filegetversion": 'VarGetType(FileGetVersion("C:\\__no_such_au3_audit_999__"))',
        "filegetencoding": 'FileGetEncoding("C:\\__no_such_au3_audit_999__")',
        "filegetpos": 'FileGetPos(-1)',
        "dirgetsize": 'DirGetSize("C:\\__no_such_au3_audit_999__")',
        "iniread": 'IniRead("C:\\__no_such_au3_audit_999__.ini", "s", "k", "DEF")',
        "inireadsection": 'IniReadSection("C:\\__no_such_au3_audit_999__.ini", "s") & "|" & @error',
        "inireadsectionnames": 'IniReadSectionNames("C:\\__no_such_au3_audit_999__.ini") & "|" & @error',
        "regread": 'RegRead("HKCU\\Software\\__no_such_au3_audit_999__", "v") & "|" & @error',
        "regenumkey": 'RegEnumKey("HKCU\\Software\\__no_such_au3_audit_999__", 1) & "|" & @error',
        "regenumval": 'RegEnumVal("HKCU\\Software\\__no_such_au3_audit_999__", 1) & "|" & @error',
        "dllstructcreate": 'DllStructGetSize(DllStructCreate("int a;double b"))',
        "dllstructgetsize": 'DllStructGetSize(DllStructCreate("byte[12]"))',
        "dllstructgetptr": 'IsPtr(DllStructGetPtr(DllStructCreate("int")))',
        "dllstructgetdata": 'DllStructGetData(DllStructCreate("int"), 1)',
        "dllstructsetdata": 'DllStructSetData(DllStructCreate("int"), 1, 7)',
        "dllopen": 'DllOpen("__no_such_dll_au3_audit__.dll")',
        "dllclose": 'VarGetType(DllClose(-1))',
        "dllcallbackgetptr": 'DllCallbackGetPtr(-1)',
        "dllcallbackfree": 'VarGetType(DllCallbackFree(-1))',
        "objcreate": 'IsObj(ObjCreate("Scripting.Dictionary"))',
        "objname": 'ObjName(ObjCreate("Scripting.Dictionary"))',
        "memgetstats": 'UBound(MemGetStats())',
        "tcpstartup": 'VarGetType(TCPStartup())',
        "tcpshutdown": 'VarGetType(TCPShutdown())',
        "tcpnametoip": 'VarGetType(TCPNameToIP("127.0.0.1"))',
        "udpstartup": 'VarGetType(UDPStartup())',
        "udpshutdown": 'VarGetType(UDPShutdown())',
        "tcpaccept": 'TCPAccept(-1)',
        "tcpclosesocket": 'TCPCloseSocket(-1)',
        "tcprecv": 'TCPRecv(-1, 16) & "|" & @error',
        "tcpsend": 'TCPSend(-1, "x") & "|" & @error',
        "udpbind": 'UDPBind("127.0.0.1", 0)',
        "udpclosesocket": 'UDPCloseSocket(-1)',
        "udpopen": 'UDPOpen("127.0.0.1", 0)',
        "udprecv": 'UDPRecv(-1, 16) & "|" & @error',
        "udpsend": 'UDPSend(-1, "x") & "|" & @error',
        "tcpconnect": 'TCPConnect("127.0.0.1", 1) & "|" & (@error <> 0)',
        "tcplisten": 'VarGetType(TCPListen("127.0.0.1", 0))',
        "adlibregister": 'IsInt(AdlibRegister("_au3_nop", 5000))',
        "adlibunregister": 'IsInt(AdlibUnRegister("_au3_nop"))',
        "onautoitexitregister": 'VarGetType(OnAutoItExitRegister("_au3_nop"))',
        "onautoitexitunregister": 'VarGetType(OnAutoItExitUnRegister("_au3_nop"))',
        "autoitwinsettitle": 'VarGetType(AutoItWinSetTitle("AutoIt v3"))',
        "autoitsetoption": 'AutoItSetOption("WinTitleMatchMode", 1)',
        "opt": 'Opt("WinTitleMatchMode", 1)',
        "assign": 'Assign("_au3_tmp_var", 42) & "|" & Eval("_au3_tmp_var")',
        "guigetmsg": 'IsInt(GUIGetMsg())',
        "traygetmsg": 'IsInt(TrayGetMsg())',
    }
    for k, v in exprs.items():
        if v:
            p[k] = ("expr", v)

    stmts = {
        "mapappend": 'Local $m[]\nLocal $k = MapAppend($m, "v")\n_P("MapAppend", $k & "|" & $m[$k])',
        "mapexists": 'Local $m[]\n$m["a"] = 1\n_P("MapExists", MapExists($m, "a") & "|" & MapExists($m, "b"))',
        "mapkeys": 'Local $m[]\n$m["a"] = 1\n$m["b"] = 2\n_P("MapKeys", UBound(MapKeys($m)))',
        "mapremove": 'Local $m[]\n$m["a"] = 1\n_P("MapRemove", MapRemove($m, "a") & "|" & MapExists($m, "a"))',
        "redim": 'Local $a[2] = [1, 2]\nReDim $a[4]\n_P("ReDim", UBound($a) & "|" & $a[1])',
        "exit": 'Exit(0)',
        "fileopen": 'Local $f = FileOpen("C:\\__no_such_au3_audit_999__")\n_P("FileOpen", $f)',
        "fileclose": '_P("FileClose", FileClose(-1))',
        "fileread": '_P("FileRead", FileRead(-1) & "|" & @error)',
        "filereadline": '_P("FileReadLine", FileReadLine(-1) & "|" & @error)',
        "filereadtoarray": '_P("FileReadToArray", FileReadToArray("C:\\__no_such_au3_audit_999__") & "|" & @error)',
        "filewrite": '_P("FileWrite", FileWrite(-1, "x"))',
        "filewriteline": '_P("FileWriteLine", FileWriteLine(-1, "x"))',
        "fileflush": '_P("FileFlush", FileFlush(-1))',
        "filesetpos": '_P("FileSetPos", FileSetPos(-1, 0, 0))',
        "filesetend": '_P("FileSetEnd", FileSetEnd(-1))',
        "filefindfirstfile": 'Local $h = FileFindFirstFile("C:\\__no_such_au3_audit_999__*")\n_P("FileFindFirstFile", $h & "|" & @error)',
        "filefindnextfile": '_P("FileFindNextFile", FileFindNextFile(-1) & "|" & @error)',
        "dllcall": 'Local $r = DllCall("kernel32.dll", "dword", "GetCurrentProcessId")\n_P("DllCall", IsArray($r) & "|" & ($r[0] > 0))',
        "pixelsearch": 'Local $r = PixelSearch(0, 0, 2, 2, 0x123456)\nLocal $e = @error\n_P("PixelSearch", IsArray($r) & "|" & ($e <> 0))',
        "processgetstats": 'Local $r = ProcessGetStats(-1)\nLocal $e = @error\n_P("ProcessGetStats", IsArray($r) & "|" & $e)',
        "wingetcaretpos": 'Local $r = WinGetCaretPos()\nLocal $e = @error\n_P("WinGetCaretPos", IsArray($r) & "|" & $e)',
        "dllcallbackregister": 'Local $cb = DllCallbackRegister("_au3_nop", "int", "int")\nLocal $ok = ($cb > 0)\nDllCallbackFree($cb)\n_P("DllCallbackRegister", $ok)',
        "guicreate": 'Local $g = GUICreate("t", 100, 80)\nLocal $ok = ($g <> 0)\nGUIDelete($g)\n_P("GUICreate", $ok)',
        "guidelete": 'Local $g = GUICreate("t", 50, 50)\n_P("GUIDelete", GUIDelete($g))',
        "guictrlcreatebutton": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateButton("OK", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateButton", $ok)',
        "guictrlcreatelabel": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("L", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateLabel", $ok)',
        "guictrlcreateinput": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateInput("x", 5, 5)\nLocal $t = GUICtrlRead($c)\nGUIDelete($g)\n_P("GUICtrlCreateInput", ($c > 0) & "|" & $t)',
        "guictrlcreateedit": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateEdit("e", 5, 5)\nLocal $t = GUICtrlRead($c)\nGUIDelete($g)\n_P("GUICtrlCreateEdit", ($c > 0) & "|" & $t)',
        "guictrlcreatecheckbox": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateCheckbox("C", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateCheckbox", $ok)',
        "guictrlcreateradio": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateRadio("R", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateRadio", $ok)',
        "guictrlcreatecombo": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateCombo("A", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateCombo", $ok)',
        "guictrlcreatelist": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateList("A", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateList", $ok)',
        "guictrlcreatelistview": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateListView("C1|C2", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateListView", $ok)',
        "guictrlcreatetreeview": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateTreeView(5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateTreeView", $ok)',
        "guictrlcreatetab": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateTab(5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateTab", $ok)',
        "guictrlcreatetabitem": 'Local $g = GUICreate("t", 100, 80)\nGUICtrlCreateTab(5, 5)\nLocal $c = GUICtrlCreateTabItem("T1")\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateTabItem", $ok)',
        "guictrlcreateprogress": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateProgress(5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateProgress", $ok)',
        "guictrlcreateslider": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateSlider(5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateSlider", $ok)',
        "guictrlcreategroup": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateGroup("G", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateGroup", $ok)',
        "guictrlcreatedummy": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateDummy()\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateDummy", $ok)',
        "guictrlcreatemenu": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateMenu("F")\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateMenu", $ok)',
        "guictrlcreatemenuitem": 'Local $g = GUICreate("t", 100, 80)\nLocal $m = GUICtrlCreateMenu("F")\nLocal $c = GUICtrlCreateMenuItem("I", $m)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateMenuItem", $ok)',
        "guictrlread": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateInput("abc", 5, 5)\nLocal $v = GUICtrlRead($c)\nGUIDelete($g)\n_P("GUICtrlRead", $v)',
        "guictrlsetdata": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateInput("a", 5, 5)\nGUICtrlSetData($c, "xyz")\nLocal $v = GUICtrlRead($c)\nGUIDelete($g)\n_P("GUICtrlSetData", $v)',
        "guictrldelete": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("a", 5, 5)\nLocal $r = GUICtrlDelete($c)\nGUIDelete($g)\n_P("GUICtrlDelete", $r)',
        "guictrlgetstate": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("a", 5, 5)\nLocal $r = GUICtrlGetState($c)\nGUIDelete($g)\n_P("GUICtrlGetState", $r)',
        "guictrlgethandle": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("a", 5, 5)\nLocal $h = GUICtrlGetHandle($c)\nGUIDelete($g)\n_P("GUICtrlGetHandle", IsHWnd($h))',
        "traycreateitem": 'Local $t = TrayCreateItem("X")\nLocal $ok = ($t > 0)\nTrayItemDelete($t)\n_P("TrayCreateItem", $ok)',
        "traycreatemenu": 'Local $t = TrayCreateMenu("M")\nLocal $ok = ($t > 0)\nTrayItemDelete($t)\n_P("TrayCreateMenu", $ok)',
        "trayitemdelete": 'Local $t = TrayCreateItem("X")\n_P("TrayItemDelete", TrayItemDelete($t))',
        "trayitemgettext": 'Local $t = TrayCreateItem("Hello")\nLocal $s = TrayItemGetText($t)\nTrayItemDelete($t)\n_P("TrayItemGetText", $s)',
        "trayitemsettext": 'Local $t = TrayCreateItem("A")\nTrayItemSetText($t, "B")\nLocal $s = TrayItemGetText($t)\nTrayItemDelete($t)\n_P("TrayItemSetText", $s)',
        "trayitemgetstate": 'Local $t = TrayCreateItem("A")\nLocal $s = TrayItemGetState($t)\nTrayItemDelete($t)\n_P("TrayItemGetState", IsInt($s))',
        "trayitemsetstate": 'Local $t = TrayCreateItem("A")\nTrayItemSetState($t, 128)\nLocal $r = IsInt(TrayItemGetState($t))\nTrayItemDelete($t)\n_P("TrayItemSetState", $r)',
        "trayitemgethandle": 'Local $t = TrayCreateItem("A")\nLocal $h = TrayItemGetHandle($t)\nTrayItemDelete($t)\n_P("TrayItemGetHandle", VarGetType($h))',
        "trayitemsetonevent": 'Local $t = TrayCreateItem("A")\nLocal $r = TrayItemSetOnEvent($t, "_au3_nop")\nTrayItemDelete($t)\n_P("TrayItemSetOnEvent", IsInt($r))',
        "cmdline": '_P("$CmdLine", IsArray($CmdLine) & "|" & $CmdLine[0])',
        "cmdlineraw": '_P("$CmdLineRaw", IsString($CmdLineRaw))',
        # Safe temp-dir fixtures (cleaned up at the end of each probe).
        "dircreate": 'Local $d = @TempDir & "\\au3_aud_dc"\nDirRemove($d, 1)\nLocal $r = DirCreate($d)\nLocal $e = FileExists($d)\nDirRemove($d, 1)\n_P("DirCreate", $r & "|" & $e)',
        "dircopy": 'Local $d1 = @TempDir & "\\au3_aud_dcp1"\nLocal $d2 = @TempDir & "\\au3_aud_dcp2"\nDirRemove($d1, 1)\nDirRemove($d2, 1)\nDirCreate($d1)\nFileWrite($d1 & "\\a.txt", "ok")\nLocal $r = DirCopy($d1, $d2, 1)\nLocal $e = FileExists($d2 & "\\a.txt")\nDirRemove($d1, 1)\nDirRemove($d2, 1)\n_P("DirCopy", $r & "|" & $e)',
        "dirmove": 'Local $d1 = @TempDir & "\\au3_aud_dm1"\nLocal $d2 = @TempDir & "\\au3_aud_dm2"\nDirRemove($d1, 1)\nDirRemove($d2, 1)\nDirCreate($d1)\nLocal $r = DirMove($d1, $d2, 1)\nLocal $e = FileExists($d2) & FileExists($d1)\nDirRemove($d2, 1)\n_P("DirMove", $r & "|" & $e)',
        "dirremove": 'Local $d = @TempDir & "\\au3_aud_dr"\nDirCreate($d)\nLocal $r = DirRemove($d, 1)\n_P("DirRemove", $r & "|" & FileExists($d))',
        "filecopy": 'Local $f1 = @TempDir & "\\au3_aud_fc1.txt"\nLocal $f2 = @TempDir & "\\au3_aud_fc2.txt"\nFileDelete($f1)\nFileDelete($f2)\nFileWrite($f1, "hi")\nLocal $r = FileCopy($f1, $f2, 1)\nLocal $s = FileRead($f2)\nFileDelete($f1)\nFileDelete($f2)\n_P("FileCopy", $r & "|" & $s)',
        "filemove": 'Local $f1 = @TempDir & "\\au3_aud_fm1.txt"\nLocal $f2 = @TempDir & "\\au3_aud_fm2.txt"\nFileDelete($f1)\nFileDelete($f2)\nFileWrite($f1, "mv")\nLocal $r = FileMove($f1, $f2, 1)\nLocal $s = FileRead($f2) & "|" & FileExists($f1)\nFileDelete($f2)\n_P("FileMove", $r & "|" & $s)',
        "filedelete": 'Local $f = @TempDir & "\\au3_aud_fd.txt"\nFileWrite($f, "x")\nLocal $r = FileDelete($f)\n_P("FileDelete", $r & "|" & FileExists($f))',
        "iniwrite": 'Local $f = @TempDir & "\\au3_aud_ini1.ini"\nFileDelete($f)\nLocal $r = IniWrite($f, "s", "k", "v")\nLocal $v = IniRead($f, "s", "k", "DEF")\nFileDelete($f)\n_P("IniWrite", $r & "|" & $v)',
        "iniwritesection": 'Local $f = @TempDir & "\\au3_aud_ini2.ini"\nFileDelete($f)\nLocal $r = IniWriteSection($f, "s", "a=1" & @LF & "b=2")\nLocal $v = IniRead($f, "s", "b", "DEF")\nFileDelete($f)\n_P("IniWriteSection", $r & "|" & $v)',
        "inirenamesection": 'Local $f = @TempDir & "\\au3_aud_ini3.ini"\nFileDelete($f)\nIniWrite($f, "old", "k", "v")\nLocal $r = IniRenameSection($f, "old", "new")\nLocal $v = IniRead($f, "new", "k", "DEF")\nFileDelete($f)\n_P("IniRenameSection", $r & "|" & $v)',
        "inidelete": 'Local $f = @TempDir & "\\au3_aud_ini4.ini"\nFileDelete($f)\nIniWrite($f, "s", "k", "v")\nLocal $r = IniDelete($f, "s", "k")\nLocal $v = IniRead($f, "s", "k", "DEF")\nFileDelete($f)\n_P("IniDelete", $r & "|" & $v)',
        "envset": 'Local $k = "__AU3_AUD_ENV__"\nLocal $r = EnvSet($k, "hello")\nLocal $v = EnvGet($k)\nEnvSet($k, "")\n_P("EnvSet", $r & "|" & $v)',
        # Additional safe hidden GUI fixtures (never shown on screen).
        "guictrlcreatedate": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateDate("", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateDate", $ok)',
        "guictrlcreategraphic": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateGraphic(5, 5, 20, 20)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateGraphic", $ok)',
        "guictrlcreateicon": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateIcon("", 0, 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateIcon", $ok)',
        "guictrlcreatepic": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreatePic("", 5, 5, 20, 20)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreatePic", $ok)',
        "guictrlcreatemonthcal": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateMonthCal("", 5, 5)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateMonthCal", $ok)',
        "guictrlcreateupdown": 'Local $g = GUICreate("t", 100, 80)\nLocal $in = GUICtrlCreateInput("1", 5, 5)\nLocal $c = GUICtrlCreateUpdown($in)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateUpdown", $ok)',
        "guictrlcreatelistviewitem": 'Local $g = GUICreate("t", 100, 80)\nLocal $lv = GUICtrlCreateListView("C1|C2", 5, 5)\nLocal $c = GUICtrlCreateListViewItem("a|b", $lv)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateListViewItem", $ok)',
        "guictrlcreatetreeviewitem": 'Local $g = GUICreate("t", 100, 80)\nLocal $tv = GUICtrlCreateTreeView(5, 5)\nLocal $c = GUICtrlCreateTreeViewItem("node", $tv)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateTreeViewItem", $ok)',
        "guictrlcreatecontextmenu": 'Local $g = GUICreate("t", 100, 80)\nLocal $lbl = GUICtrlCreateLabel("x", 5, 5)\nLocal $c = GUICtrlCreateContextMenu($lbl)\nLocal $ok = ($c > 0)\nGUIDelete($g)\n_P("GUICtrlCreateContextMenu", $ok)',
        "guictrlsetcolor": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetColor($c, 0xFF0000)\nGUIDelete($g)\n_P("GUICtrlSetColor", $r)',
        "guictrlsetbkcolor": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetBkColor($c, 0x00FF00)\nGUIDelete($g)\n_P("GUICtrlSetBkColor", $r)',
        "guictrlsetfont": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetFont($c, 10, 400)\nGUIDelete($g)\n_P("GUICtrlSetFont", $r)',
        "guictrlsetpos": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetPos($c, 10, 10, 40, 20)\nGUIDelete($g)\n_P("GUICtrlSetPos", $r)',
        "guictrlsetstate": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetState($c, 128)\nGUIDelete($g)\n_P("GUICtrlSetState", $r)',
        "guictrlsetstyle": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetStyle($c, 0)\nGUIDelete($g)\n_P("GUICtrlSetStyle", $r)',
        "guictrlsetresizing": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetResizing($c, 1)\nGUIDelete($g)\n_P("GUICtrlSetResizing", $r)',
        "guictrlsetlimit": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateInput("x", 5, 5)\nLocal $r = GUICtrlSetLimit($c, 10)\nGUIDelete($g)\n_P("GUICtrlSetLimit", $r)',
        "guictrlsettip": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetTip($c, "tip")\nGUIDelete($g)\n_P("GUICtrlSetTip", $r)',
        "guictrlsetcursor": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateLabel("x", 5, 5)\nLocal $r = GUICtrlSetCursor($c, 0)\nGUIDelete($g)\n_P("GUICtrlSetCursor", $r)',
        "guictrlsetonevent": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateButton("x", 5, 5)\nLocal $r = GUICtrlSetOnEvent($c, "_au3_nop")\nGUIDelete($g)\n_P("GUICtrlSetOnEvent", $r)',
        "guictrlsetdefcolor": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUICtrlSetDefColor(0x112233, $g)\nGUIDelete($g)\n_P("GUICtrlSetDefColor", $r)',
        "guictrlsetdefbkcolor": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUICtrlSetDefBkColor(0xDDEEFF, $g)\nGUIDelete($g)\n_P("GUICtrlSetDefBkColor", $r)',
        "guictrlsendtodummy": 'Local $g = GUICreate("t", 100, 80)\nLocal $c = GUICtrlCreateDummy()\nLocal $r = GUICtrlSendToDummy($c, 7)\nGUIDelete($g)\n_P("GUICtrlSendToDummy", $r)',
        "guisetbkcolor": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetBkColor(0xFFFFFF, $g)\nGUIDelete($g)\n_P("GUISetBkColor", $r)',
        "guisetfont": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetFont(10, 400, 0, "Arial", $g)\nGUIDelete($g)\n_P("GUISetFont", $r)',
        "guisetcursor": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetCursor(0, 1, $g)\nGUIDelete($g)\n_P("GUISetCursor", $r)',
        "guisetonevent": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetOnEvent(-3, "_au3_nop", $g)\nGUIDelete($g)\n_P("GUISetOnEvent", $r)',
        "guisetcoord": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetCoord(10, 20, 50, 30, $g)\nGUIDelete($g)\n_P("GUISetCoord", $r)',
        "guisethelp": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetHelp("cmd", $g)\nGUIDelete($g)\n_P("GUISetHelp", $r)',
        "guiseticon": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUISetIcon("", 0, $g)\nGUIDelete($g)\n_P("GUISetIcon", $r)',
        "guiswitch": 'Local $g1 = GUICreate("t1", 50, 50)\nLocal $g2 = GUICreate("t2", 50, 50)\nLocal $prev = GUISwitch($g1)\nGUIDelete($g1)\nGUIDelete($g2)\n_P("GUISwitch", $prev = $g2)',
        "guistartgroup": 'Local $g = GUICreate("t", 100, 80)\nLocal $r = GUIStartGroup($g)\nGUIDelete($g)\n_P("GUIStartGroup", $r)',
        "guigetstyle": 'Local $g = GUICreate("t", 100, 80)\nLocal $s = GUIGetStyle($g)\nGUIDelete($g)\n_P("GUIGetStyle", IsArray($s))',
        "guiregistermsg": 'Local $r = GUIRegisterMsg(0x0401, "_au3_nop")\nGUIRegisterMsg(0x0401, "")\n_P("GUIRegisterMsg", $r)',
    }
    for k, v in stmts.items():
        p[k] = ("stmt", v)
    return p


def compute_handler_sha(symbol: str, src_texts: dict[str, str]) -> str:
    key = symbol.lstrip("@#$").lower()
    h = hashlib.sha256()
    found = False
    for name in sorted(src_texts):
        text = src_texts[name]
        # Collect lines mentioning the symbol (case-insensitive) for an honest content hash.
        hits = [line.strip() for line in text.splitlines() if key in line.lower()]
        if hits:
            found = True
            h.update(name.encode())
            h.update(b"\n")
            for line in hits[:40]:
                h.update(line.encode())
                h.update(b"\n")
    if not found:
        h.update(f"missing:{symbol}".encode())
    return h.hexdigest()[:12]


def build_batch_script(rows: list[dict[str, str]], func_probes: dict[str, tuple[str, str]]) -> tuple[str, list[dict[str, str]]]:
    lines = [
        "Func _au3_nop()",
        "    Return 0",
        "EndFunc",
        "Func _P($sym, $val)",
        '    ConsoleWrite("ROW|" & $sym & "|" & VarGetType($val) & "|" & String($val) & @LF)',
        "EndFunc",
    ]
    included: list[dict[str, str]] = []
    for row in rows:
        sym = row["symbol"]
        kind = row["kind"]
        low = sym.lower()
        if kind == "macro":
            bare = sym.lstrip("@").lower()
            if bare in DYNAMIC_MACROS:
                lines.append(f'_P("{sym}", VarGetType({sym}) & ":" & (String({sym}) <> ""))')
            else:
                lines.append(f'_P("{sym}", {sym})')
            included.append(row)
        elif kind == "option":
            lines.append(
                f'Local $_o = Opt("{sym}")\n'
                f'If @error Then\n'
                f'    _P("{sym}", "ERR:" & @error)\n'
                f'Else\n'
                f'    _P("{sym}", VarGetType($_o) & ":" & String($_o))\n'
                f'EndIf'
            )
            included.append(row)
        elif kind == "variable":
            if low == "$cmdline":
                lines.append('_P("$CmdLine", IsArray($CmdLine) & "|" & $CmdLine[0])')
            else:
                lines.append('_P("$CmdLineRaw", IsString($CmdLineRaw))')
            included.append(row)
        elif kind == "directive":
            if low in ("#cs", "#ce", "#comments-start", "#comments-end"):
                lines.append(f'_P("{sym}", "OK")')
            elif low in ("#region", "#endregion"):
                lines.append(f'#Region test\n_P("{sym}", "OK")\n#EndRegion')
            elif low == "#notrayicon":
                lines.append(f'#NoTrayIcon\n_P("{sym}", "OK")')
            elif low == "#forceref":
                lines.append('Func _fr_t($a)\n#forceref $a\nEndFunc\n_P("#forceref", "OK")')
            elif low == "#forcedef":
                lines.append('Local $_fd = 1\n#forcedef $_fd\n_P("#forcedef", "OK")')
            elif low == "#ignorefunc":
                lines.append('#ignorefunc _no_such_fn_\n_P("#ignorefunc", "OK")')
            elif low == "#pragma":
                lines.append('#pragma compile(Console, true)\n_P("#pragma", "OK")')
            else:
                continue
            included.append(row)
        elif kind == "function":
            probe = func_probes.get(low)
            if not probe:
                continue
            mode, snippet = probe
            if mode == "expr":
                lines.append(f'_P("{sym}", {snippet})')
            else:
                lines.append(snippet)
            included.append(row)
    return "\n".join(lines) + "\n", included


def parse_rows(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in text.replace("\r\n", "\n").splitlines():
        if line.startswith("ROW|"):
            parts = line.split("|", 3)
            if len(parts) == 4:
                out[parts[1]] = f"{parts[2]}|{parts[3]}"
    return out


def read_tsv(path: Path) -> tuple[list[str], list[dict[str, str]]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    hdr = lines[0].split("\t")
    rows = []
    for line in lines[1:]:
        if not line.strip():
            continue
        cols = line.split("\t")
        while len(cols) < len(hdr):
            cols.append("")
        rows.append(dict(zip(hdr, cols)))
    return hdr, rows


def write_tsv(path: Path, hdr: list[str], rows: list[dict[str, str]]) -> None:
    lines = ["\t".join(hdr)]
    for r in rows:
        lines.append("\t".join(r.get(h, "").replace("\t", " ").replace("\n", " ") for h in hdr))
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="AutoIt 3.3.18.0 audit sweep for au3.tsv")
    parser.add_argument("--rust", default=None, help="Path to compiled ahk binary")
    parser.add_argument("--autoit-dir", default=None, help="Path to AutoIt3 directory")
    parser.add_argument("--update", action="store_true", help="Write results back to au3.tsv")
    parser.add_argument("--batch-size", type=int, default=20, help="Symbols per batch script")
    args = parser.parse_args()

    rust_bin = gate.detect_rust_binary(args.rust)
    autoit_dir = gate.detect_autoit_dir(args.autoit_dir)
    if autoit_dir is None:
        print("SKIP: AutoIt3_x64.exe not found locally.", file=sys.stderr)
        return 0

    src_texts = {p.name: p.read_text(encoding="utf-8", errors="ignore") for p in AU3_SRC_DIR.glob("*.rs")}
    hdr, rows = read_tsv(AU3_TSV)
    func_probes = build_func_probes()

    # Handle single-symbol edge cases like `#cs`/`#ce` separately via tiny script if needed;
    # run all probes in batches, falling back to per-symbol runs when a batch fails!
    # Also note `exit` must run alone.
    probeable: list[dict[str, str]] = []
    skipped: list[dict[str, str]] = []
    for r in rows:
        low = r["symbol"].lower()
        if r["kind"] == "directive":
            if low in ("#requireadmin", "#include", "#include-once", "#onautoitstartregister"):
                r["status"] = "host-only"
                r["notes"] = "requires elevated/file/startup host context"
                r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
                skipped.append(r)
            else:
                probeable.append(r)
        elif low in func_probes and low != "exit":
            probeable.append(r)
        elif low == "exit":
            probeable.append(r)
        elif low in HOST_ONLY_SYMBOLS:
            r["status"] = "host-only"
            r["notes"] = "context-only or host/destructive/interactive AutoIt API"
            r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
            skipped.append(r)
        elif r["kind"] in ("macro", "option", "variable"):
            probeable.append(r)
        else:
            # Check if implemented in src/au3
            has_impl = any(re.search(rf'"{re.escape(low)}"', t, re.IGNORECASE) for t in src_texts.values())
            r["status"] = "host-only" if has_impl else "unreviewed"
            r["notes"] = "needs targeted stateful/GUI/file fixture" if has_impl else "no automatic probe yet"
            r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
            skipped.append(r)

    verified = 0
    bugs: list[tuple[str, str, str]] = []
    unmeasured: list[str] = []

    def eval_group(group: list[dict[str, str]]) -> None:
        nonlocal verified
        # `exit` runs alone
        if any(r["symbol"].lower() == "exit" for r in group) and len(group) > 1:
            for r in group:
                eval_group([r])
            return
        script, inc = build_batch_script(group, func_probes)
        if not inc:
            return
        try:
            off_ok, off_out, _ = gate.run_official(autoit_dir, script)
        except subprocess.TimeoutExpired:
            if len(inc) > 1:
                mid = len(inc) // 2
                eval_group(inc[:mid])
                eval_group(inc[mid:])
                return
            r = inc[0]
            r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
            r["status"] = "host-only"
            r["notes"] = "official AutoIt3_x64.exe timed out (interactive/blocking)"
            print(f"  TIMEOUT {r['symbol']}", flush=True)
            return
        try:
            use_file = any(r["symbol"].lower() in ("@scriptdir", "@scriptfullpath", "@scriptname") for r in inc)
            rst_ok, rst_out, _ = gate.run_rust(rust_bin, script, autoit_dir, use_file)
        except subprocess.TimeoutExpired:
            if len(inc) > 1:
                mid = len(inc) // 2
                eval_group(inc[:mid])
                eval_group(inc[mid:])
                return
            r = inc[0]
            r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
            r["status"] = "bug"
            r["notes"] = "rust ahk --dialect=au3 timed out"
            bugs.append((r["symbol"], "ok", "TIMEOUT"))
            return
        if len(inc) == 1 and inc[0]["symbol"].lower() == "exit":
            r = inc[0]
            r["handler_sha"] = compute_handler_sha(r["symbol"], src_texts)
            if off_ok == rst_ok:
                r["status"] = "verified"
                r["test_ref"] = "scripts/bug-hunt/au3_audit_sweep.py"
                r["notes"] = ""
                verified += 1
            else:
                r["status"] = "bug"
                r["notes"] = f"exit ok mismatch: official={off_ok} rust={rst_ok}"
                bugs.append((r["symbol"], str(off_ok), str(rst_ok)))
            return
        off_map = parse_rows(off_out)
        rst_map = parse_rows(rst_out)
        missing = [r for r in inc if r["symbol"] not in off_map or r["symbol"] not in rst_map]
        if missing and len(inc) > 1:
            # Split to isolate whichever symbol errored out in batch.
            mid = len(inc) // 2
            eval_group(inc[:mid])
            eval_group(inc[mid:])
            return
        for r in inc:
            sym = r["symbol"]
            r["handler_sha"] = compute_handler_sha(sym, src_texts)
            ov = off_map.get(sym)
            rv = rst_map.get(sym)
            if ov is None or rv is None:
                # Special handling for #cs/#ce/#comments-* comments or failed parse
                r["status"] = "bug" if (ov is not None) != (rv is not None) else "unreviewed"
                r["notes"] = f"unmeasured: off_ok={off_ok} off={ov!r} rst_ok={rst_ok} rst={rv!r}"
                if r["status"] == "bug":
                    bugs.append((sym, repr(ov), repr(rv)))
                else:
                    unmeasured.append(sym)
            elif ov == rv:
                r["status"] = "verified"
                r["test_ref"] = "scripts/bug-hunt/au3_audit_sweep.py"
                r["notes"] = ""
                verified += 1
            else:
                r["status"] = "bug"
                r["notes"] = f"oracle={ov!r} rust={rv!r}"
                bugs.append((sym, ov, rv))

    for i in range(0, len(probeable), max(1, args.batch_size)):
        eval_group(probeable[i : i + max(1, args.batch_size)])

    if args.update:
        write_tsv(AU3_TSV, hdr, rows)

    host_only = sum(1 for r in rows if r["status"] == "host-only")
    unrev = sum(1 for r in rows if r["status"] == "unreviewed")
    print(f"au3_audit_sweep: verified={verified} bug={len(bugs)} host-only={host_only} unreviewed={unrev} total={len(rows)}")
    for sym, ov, rv in bugs:
        print(f"  BUG {sym:28s} official={ov!r} rust={rv!r}")
    if unmeasured:
        print(f"  UNMEASURED ({len(unmeasured)}): {', '.join(unmeasured[:30])}")
    return 1 if bugs else 0


if __name__ == "__main__":
    raise SystemExit(main())
