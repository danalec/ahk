#!/usr/bin/env python3
"""Zero-Popup Win32 & Runtime Differential Parity Suite via ahk-mcp.

Bridges the blind spot between unit-test mocks and pure-expression probes by
driving real Win32/COM/DllCall/GUI/Menu/OnMessage/Timer/Hook/QPV/tapkey
workloads across unmodified official AutoHotkey (v1, v2, v2.1) and Rust `ahk`
through `ahk-mcp.exe` (`probe_matrix`, `diff_trace`, `run` + `win32_categories` +
`key_history`, and `debug_launch` + `gui_render` + `runtime_inspect`).
"""

from __future__ import annotations

import argparse
import collections
import functools
import http.server
import json
import os
import queue
import re
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
AHK_MCP_ROOT = REPO_ROOT.parent / "ahk-mcp"
AHK_MCP_EXE = AHK_MCP_ROOT / "bin" / "ahk-mcp.exe"
AHK_MCP_PROFILES = AHK_MCP_ROOT / "profiles"
AHK_MCP_ORACLES = AHK_MCP_ROOT / "oracles.json"
DEFAULT_RUST_AHK = REPO_ROOT / "target" / "parity-release" / "release" / "ahk.exe"


def to_win_path(path: Path | str) -> str:
    """Convert a WSL `/mnt/<drive>/...` path to a Windows path when needed."""
    raw = str(path)
    m = re.match(r"^/mnt/([a-zA-Z])/(.*)$", raw)
    if m:
        drive = m.group(1).upper()
        rest = m.group(2).replace("/", "\\")
        return f"{drive}:\\{rest}"
    if raw.startswith("/"):
        try:
            out = subprocess.check_output(["wslpath", "-w", raw], text=True).strip()
            if out:
                return out
        except OSError:
            pass
    return raw


class AhkMcpClient:
    """Minimal newline-delimited JSON-RPC 2.0 stdio client for `ahk-mcp.exe`."""

    def __init__(self, rust_ahk: Path, profiles_dir: Path = AHK_MCP_PROFILES) -> None:
        cmd = [
            str(AHK_MCP_EXE),
            "--profiles-dir",
            to_win_path(profiles_dir),
            "--rust-ahk",
            to_win_path(rust_ahk),
            "--tool-profile",
            "full",
            "--max-inline-bytes",
            "0",
        ]
        if AHK_MCP_ORACLES.is_file():
            cmd.extend(["--config", to_win_path(AHK_MCP_ORACLES)])

        self.proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self._lines: queue.Queue[str | None] = queue.Queue()
        self._stderr_lines: list[str] = []
        self._seq = 0
        self._reader = threading.Thread(target=self._read_stdout, daemon=True)
        self._err_reader = threading.Thread(target=self._read_stderr, daemon=True)
        self._reader.start()
        self._err_reader.start()
        init = self.rpc("initialize", {"protocolVersion": "2025-03-26"})
        if "error" in init:
            raise RuntimeError(f"ahk-mcp initialize failed: {init['error']}")

    def _read_stdout(self) -> None:
        assert self.proc.stdout is not None
        try:
            for raw in self.proc.stdout:
                self._lines.put(raw.decode("utf-8", "replace").rstrip("\r\n"))
        finally:
            self._lines.put(None)

    def _read_stderr(self) -> None:
        assert self.proc.stderr is not None
        for raw in self.proc.stderr:
            self._stderr_lines.append(raw.decode("utf-8", "replace").rstrip("\r\n"))

    def rpc(self, method: str, params: dict[str, Any] | None = None, timeout: float = 90.0) -> dict[str, Any]:
        assert self.proc.stdin is not None
        self._seq += 1
        req: dict[str, Any] = {"jsonrpc": "2.0", "id": self._seq, "method": method}
        if params is not None:
            req["params"] = params
        payload = (json.dumps(req) + "\n").encode("utf-8")
        self.proc.stdin.write(payload)
        self.proc.stdin.flush()
        deadline = time.monotonic() + timeout
        while True:
            remaining = max(0.1, deadline - time.monotonic())
            try:
                line = self._lines.get(timeout=remaining)
            except queue.Empty as exc:
                tail = "\n".join(self._stderr_lines[-10:])
                raise TimeoutError(f"ahk-mcp timeout waiting for {method}: {tail}") from exc
            if line is None:
                tail = "\n".join(self._stderr_lines[-10:])
                raise RuntimeError(f"ahk-mcp exited unexpectedly (rc={self.proc.poll()}): {tail}")
            if not line.strip():
                continue
            msg = json.loads(line)
            if msg.get("id") == self._seq:
                return msg

    def tool(self, name: str, arguments: dict[str, Any] | None = None, timeout: float = 90.0) -> dict[str, Any]:
        resp = self.rpc(
            "tools/call",
            {"name": name, "arguments": arguments or {}, "inline": True},
            timeout=timeout,
        )
        if "error" in resp:
            return {"ok": False, "rpc_error": resp["error"]}
        content = resp.get("result", {}).get("content", [])
        if not content:
            return {"ok": False, "rpc_error": "empty result content", "raw": resp}
        text = content[0].get("text", "")
        try:
            return json.loads(text)
        except json.JSONDecodeError:
            return {"ok": False, "raw_text": text, "isError": resp.get("result", {}).get("isError", False)}

    def close(self) -> None:
        try:
            if self.proc.stdin:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            self.proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(timeout=4)


@dataclass
class ParityCase:
    suite: str
    case_id: str
    dialect: str  # "v1", "v2", "v2.1", "h-v1", "h-v2"
    source: str
    description: str = ""
    win32_categories: list[str] = field(default_factory=lambda: ["file", "window", "registry", "dll", "process", "com"])
    normalize_ws: bool = False
    block_hooks: bool = False
    key_history: bool = False


class _ParityHttpHandler(http.server.BaseHTTPRequestHandler):
    def do_GET(self) -> None:  # noqa: N802
        if self.path == "/ok.txt":
            body = b"parity-http-body-123"
            self.send_response(200)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            body = b"missing"
            self.send_response(404)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
        return


class _ThreadingHttpServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True


def start_local_http_server() -> tuple[_ThreadingHttpServer, str]:
    srv = _ThreadingHttpServer(("127.0.0.1", 0), _ParityHttpHandler)
    port = srv.server_address[1]
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    return srv, f"http://127.0.0.1:{port}"


def dialect_to_interpreters(dialect: str) -> tuple[str, str]:
    if dialect == "h-v1":
        return ("h-v1", "rust-h1")
    if dialect == "h-v2":
        return ("h-v2", "rust-h2")
    return (dialect, f"rust-{dialect}")


def normalize_outcome(interp: str, outcome: dict[str, Any], normalize_ws: bool = False) -> dict[str, Any]:
    """Normalize vanilla vs Rust `probe_matrix` outcome shapes for comparison."""
    is_rust = interp.startswith("rust-")
    ok = bool(outcome.get("ok", False))
    hung = bool(outcome.get("hung", False))
    died = bool(outcome.get("died", False))
    dialogs = [d.get("raw", d) if isinstance(d, dict) else str(d) for d in (outcome.get("dialogs") or [])]

    if is_rust:
        text = outcome.get("console")
        if text is None:
            out_list = outcome.get("output") or []
            text = "\n".join(str(x) for x in out_list)
        err = outcome.get("error")
        err_line = outcome.get("error_line")
        notes = outcome.get("notes") or []
        warnings = outcome.get("warnings") or []
    else:
        text = outcome.get("output") or ""
        err = outcome.get("error")
        err_line = None
        notes = []
        warnings = []

    text = str(text).replace("\r\n", "\n")
    if normalize_ws:
        text = text.strip()

    win32_calls = outcome.get("win32Calls") or []
    trace_events = (outcome.get("trace") or {}).get("events") or []
    if not win32_calls and trace_events:
        win32_calls = [e for e in trace_events if e.get("kind") == "win32"]

    return {
        "ok": ok and not hung and not died,
        "raw_ok": ok,
        "hung": hung,
        "died": died,
        "output": text,
        "error": err,
        "error_line": err_line,
        "dialogs": dialogs,
        "notes": notes,
        "warnings": warnings,
        "win32_apis": summarize_win32_calls(win32_calls),
        "win32_count": len(win32_calls),
    }


def summarize_win32_calls(calls: list[dict[str, Any]], limit: int = 20) -> list[str]:
    counts: collections.Counter[str] = collections.Counter()
    samples: dict[str, str] = {}
    for c in calls:
        api = c.get("api") or c.get("message", "").split("(")[0] or "unknown"
        counts[api] += 1
        if api not in samples:
            ret = c.get("ret", "")
            le = c.get("lastError", "")
            samples[api] = f"{api}->{ret}(le={le})"
    return [f"{samples[api]}x{n}" for api, n in counts.most_common(limit)]


def wrap_v2_body(body: str, req: str | None = "v2.0") -> str:
    indented = "\n".join("    " + ln for ln in body.strip().splitlines())
    req_line = f"#Requires AutoHotkey {req}\n" if req else ""
    return f"""{req_line}#NoTrayIcon
_Out := ""
_Emit(s) {{
    global _Out
    _Out .= s
}}
_Run() {{
{indented}
}}
try {{
    r := _Run()
    _Emit("OK|" . Type(r) . "|" . String(r))
}} catch as e {{
    _Emit("ERR|" . Type(e) . "|" . e.What . "|" . e.Message)
}}
FileAppend(_Out, "*", "UTF-8")
ExitApp(0)
"""


def wrap_v1_body(body: str) -> str:
    return f"""#NoEnv
#NoTrayIcon
SetBatchLines, -1
_Out := ""
try {{
{body.rstrip()}
}} catch _e {{
    _Out := "ERR|" . _e.What . "|" . _e.Message
}}
FileAppend, %_Out%, *, UTF-8
ExitApp
"""


def build_cases(work_dir_win: str, reg_root: str, http_url: str) -> list[ParityCase]:
    cases: list[ParityCase] = []
    w = work_dir_win

    # ------------------------------------------------------------------
    # Suite 1: Real Win32 APIs (Files, Registry, Env, Process, DllCall, COM, Struct)
    # ------------------------------------------------------------------
    cases.append(ParityCase(
        suite="win32",
        case_id="v2_file_crud_encodings",
        dialect="v2",
        win32_categories=["file"],
        source=wrap_v2_body(rf'''
dir := "{w}\files_v2"
DirCreate(dir)
f1 := dir "\utf8.txt"
f2 := dir "\utf8_copy.txt"
f3 := dir "\utf8_moved.txt"
FileAppend("hello-çãõ", f1, "UTF-8-RAW")
ex1 := (FileExist(f1) != "")
txt := FileRead(f1, "UTF-8")
sz := FileGetSize(f1)
FileCopy(f1, f2, true)
FileMove(f2, f3, true)
ex2 := FileExist(f2)
ex3 := (FileExist(f3) != "")
FileSetAttrib("+R", f3)
atR := InStr(FileGetAttrib(f3), "R") > 0
FileSetAttrib("-R", f3)
atNR := InStr(FileGetAttrib(f3), "R") > 0
FileDelete(f1)
FileDelete(f3)
DirDelete(dir, true)
exAfter := FileExist(dir)
return ex1 "|" txt "|" sz "|" ex2 "|" ex3 "|" atR "|" atNR "|" exAfter
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_loop_files_prefix_and_modes",
        dialect="v2",
        win32_categories=["file"],
        source=wrap_v2_body(rf'''
base := "{w}\loop_v2"
d1 := base "\ahk"
d2 := base "\ahk-scripts"
sub := d1 "\sub"
DirCreate(sub)
DirCreate(d2)
FileAppend("1", d1 "\same.txt", "UTF-8-RAW")
FileAppend("2", sub "\nested.txt", "UTF-8-RAW")
FileAppend("3", d2 "\sib.txt", "UTF-8-RAW")
SetWorkingDir(d1)
rel := []
Loop Files, "*.txt"
    rel.Push(A_LoopFileName ":" A_LoopFileExt ":" A_LoopFileSize)
rec := []
Loop Files, base "\*.txt", "FR"
    rec.Push(A_LoopFileName)
dirs := []
Loop Files, base "\*", "D"
    dirs.Push(A_LoopFileName)
SetWorkingDir(base)
SetWorkingDir("{w}")
DirDelete(base, true)
return rel.Length "|" rec.Length "|" dirs.Length
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_loop_files_and_ini_ops",
        dialect="v1",
        win32_categories=["file"],
        source=wrap_v1_body(rf'''
    base = {w}\loop_v1
    FileCreateDir, %base%\sub
    FileAppend, alpha, %base%\a.txt, UTF-8-RAW
    FileAppend, beta, %base%\sub\b.txt, UTF-8-RAW
    ini := base "\test.ini"
    IniWrite, val1, %ini%, sec1, k1
    IniWrite, val2, %ini%, sec1, k2
    IniRead, r1, %ini%, sec1, k1, DEF
    IniDelete, %ini%, sec1, k1
    IniRead, r2, %ini%, sec1, k1, DEF
    found := 0
    Loop, Files, %base%\*.txt, FR
        found += 1
    FileRemoveDir, %base%, 1
    _Out := "OK|" . r1 . "|" . r2 . "|" . found
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_registry_crud_and_loop",
        dialect="v2",
        win32_categories=["registry"],
        source=wrap_v2_body(rf'''
k := "{reg_root}\v2_reg"
RegWrite("hello-reg", "REG_SZ", k, "StrVal")
RegWrite(4242, "REG_DWORD", k, "DwordVal")
RegWrite("DEADBEEF", "REG_BINARY", k, "BinVal")
s := RegRead(k, "StrVal")
d := RegRead(k, "DwordVal")
b := RegRead(k, "BinVal")
names := []
Loop Reg, k
    names.Push(A_LoopRegName ":" A_LoopRegType)
RegDelete(k, "StrVal")
missing := "no"
try
    RegRead(k, "StrVal")
catch
    missing := "err"
RegDeleteKey(k)
return s "|" d "|" b "|" names.Length "|" missing
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_registry_crud_and_loop",
        dialect="v1",
        win32_categories=["registry"],
        source=wrap_v1_body(rf'''
    k := "{reg_root}\v1_reg"
    RegWrite, REG_SZ, %k%, S, abc
    RegWrite, REG_DWORD, %k%, D, 99
    RegRead, rs, %k%, S
    RegRead, rd, %k%, D
    cnt := 0
    Loop, Reg, %k%
        cnt += 1
    RegDelete, %k%
    RegRead, after, %k%, S
    _Out := "OK|" . rs . "|" . rd . "|" . cnt . "|" . ErrorLevel . "|" . after
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_regread_outside_vs_inside_try",
        dialect="v1",
        win32_categories=["registry"],
        source=rf'''#NoEnv
#NoTrayIcon
SetBatchLines, -1
k := "{reg_root}\v1_missing_try"
RegRead, out1, %k%, MissingVal
elOut := ErrorLevel
caught := ""
try {{
    RegRead, out2, %k%, MissingVal
    caught := "no"
}} catch e {{
    caught := e.What . ":" . e.Message
}}
FileAppend, % "OK|" . (out1 = "") . "|" . elOut . "|" . caught, *, UTF-8
ExitApp
''',
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_dllcall_win32_callbacks_buffer",
        dialect="v2",
        win32_categories=["dll"],
        source=wrap_v2_body('''
mul := DllCall("kernel32\\MulDiv", "Int", 6, "Int", 7, "Int", 2, "Int")
DllCall("kernel32\\SetLastError", "UInt", 12345)
e1 := A_LastError
DllCall("kernel32\\SetLastError", "UInt", 0)
e2 := A_LastError
qpf := 0
DllCall("kernel32\\QueryPerformanceFrequency", "Int64*", &qpf)
sm := DllCall("user32\\GetSystemMetrics", "Int", 0, "Int")
buf := Buffer(32, 0)
DllCall("kernel32\\lstrcpyA", "Ptr", buf.Ptr, "AStr", "abc123", "Ptr")
sget := StrGet(buf, "CP0")
lenA := DllCall("kernel32\\lstrlenA", "Ptr", buf.Ptr, "Int")
arr := Buffer(16, 0)
NumPut("Int", 40, "Int", 10, "Int", 30, "Int", 20, arr)
CmpFn(a, b) {
    va := NumGet(a, 0, "Int")
    vb := NumGet(b, 0, "Int")
    return (va > vb) - (va < vb)
}
cbq := CallbackCreate(CmpFn, "CDecl F", 2)
DllCall("msvcrt\\qsort", "Ptr", arr.Ptr, "UPtr", 4, "UPtr", 4, "Ptr", cbq, "CDecl")
CallbackFree(cbq)
sorted := NumGet(arr, 0, "Int") "," NumGet(arr, 4, "Int") "," NumGet(arr, 8, "Int") "," NumGet(arr, 12, "Int")
g := Gui()
g.Show("Hide")
global seen := 0
EnumFn(hwnd, lp) {
    global seen
    seen += 1
    return seen < 2
}
cb := CallbackCreate(EnumFn, "Fast", 2)
DllCall("user32\\EnumWindows", "Ptr", cb, "Ptr", 0)
CallbackFree(cb)
g.Destroy()
return mul "|" e1 "|" e2 "|" (qpf > 0) "|" (sm > 0) "|" sget "|" lenA "|" sorted "|" (seen >= 1)
'''),
    ))

    # Official AutoHotkey v2 ComEnum::Next (AutoHotkey/source/script_com.cpp:1518-1524)
    # calls AssignVariant(*aVar0, var[0], false), which clears VT_BSTR keys to VT_EMPTY (0)
    # before writing var[0].vt into the second loop variable, whereas VT_I4 (3) stays intact.
    cases.append(ParityCase(
        suite="win32",
        case_id="v2_com_enum_two_vars",
        dialect="v2",
        win32_categories=["com"],
        source=wrap_v2_body('''
d := ComObject("Scripting.Dictionary")
d.Add(10, "x")
d.Add(20, "y")
out := ""
for k, vt in d
    out .= k "=" vt ","
return out
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_com_dictionary_and_shell",
        dialect="v2",
        win32_categories=["com"],
        source=wrap_v2_body('''
d := ComObject("Scripting.Dictionary")
d.Add("k1", "v1")
d.Add("k2", 42)
ex1 := d.Exists("k1")
ex0 := d.Exists("missing")
c1 := d.Count
v1 := d.Item["k1"]
d.Item["k1"] := "v1_updated"
v1b := d.Item["k1"]
keys := ""
for k in d
    keys .= k ","
d.Remove("k1")
c2 := d.Count
sh := ComObject("WScript.Shell")
exp := sh.ExpandEnvironmentStrings("%SystemRoot%")
return ex1 "|" ex0 "|" c1 "|" v1 "|" v1b "|" keys "|" c2 "|" (InStr(exp, ":") > 0) "|" ComObjType(d)
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_env_process_sysinfo",
        dialect="v2",
        win32_categories=["process"],
        source=wrap_v2_body('''
EnvSet("AHK_PARITY_VAR", "hello_env")
ev := EnvGet("AHK_PARITY_VAR")
rc := RunWait(A_ComSpec " /c exit 7", , "Hide")
pid := DllCall("kernel32\\GetCurrentProcessId", "UInt")
pe := ProcessExist(pid)
return ev "|" rc "|" (pe = pid) "|" A_PtrSize "|" A_Is64bitOS "|" (SysGet(0) > 0)
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v21_struct_alignment_and_dataptr",
        dialect="v2.1",
        win32_categories=["dll"],
        source=wrap_v2_body('''
class Pair {
    a : UInt8
    b : Int64
    c : Int32
}
p := Pair()
p.a := 9
p.b := 9876543210
p.c := -77
sz := ObjGetDataSize(p)
ptr := ObjGetDataPtr(p)
ra := NumGet(ptr, 0, "UChar")
rb := NumGet(ptr, 8, "Int64")
rc := NumGet(ptr, 16, "Int")
NumPut("Int", 555, ptr, 16)
return sz "|" ra "|" rb "|" rc "|" p.c
''', req=">=2.1-alpha.40"),
    ))

    # ------------------------------------------------------------------
    # Suite 2: Real Win32 Windows, GUIs, Controls, Menus & Gui Submit
    # ------------------------------------------------------------------
    cases.append(ParityCase(
        suite="gui",
        case_id="v2_gui_controls_submit_win_queries",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
g := Gui("+ToolWindow", "ParityGuiV2")
t := g.AddText("vLbl", "StaticLabel")
e := g.AddEdit("vUserInput w160", "initial")
c := g.AddCheckBox("vFlag Checked", "EnableOption")
d := g.AddDropDownList("vChoice Choose2", ["One", "Two", "Three"])
lv := g.AddListView("w200 r3", ["ColA", "ColB"])
lv.Add(, "r1a", "r1b")
lv.Add(, "r2a", "r2b")
g.Show("Hide w260 h180")
dhw := DetectHiddenWindows(true)
hwnd := g.Hwnd
ex := WinExist("ahk_id " hwnd)
wt := WinGetTitle("ahk_id " hwnd)
wc := WinGetClass("ahk_id " hwnd)
wpid := WinGetPID("ahk_id " hwnd) = DllCall("kernel32\\GetCurrentProcessId", "UInt")
ct := ControlGetText(e)
ControlSetText("updated", e)
ct2 := ControlGetText(e)
saved := g.Submit(false)
vis1 := ControlGetVisible(e)
e.Visible := false
vis0 := ControlGetVisible(e)
lvCnt := lv.GetCount()
lvTxt := lv.GetText(2, 2)
g.Destroy()
exAfter := WinExist("ahk_id " hwnd)
hwAfter := "noerr"
try
    _tmp := g.Hwnd
catch as _he
    hwAfter := Type(_he) ":" _he.What
DetectHiddenWindows(dhw)
return (ex > 0) "|" wt "|" (wc = "AutoHotkeyGUI") "|" wpid "|" ct "|" ct2 "|" saved.UserInput "|" saved.Flag "|" saved.Choice "|" saved.HasOwnProp("Lbl") "|" vis1 "|" vis0 "|" lvCnt "|" lvTxt "|" exAfter "|" hwAfter
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v1_gui_submit_controls_listview",
        dialect="v1",
        win32_categories=["window"],
        source=wrap_v1_body('''
    Gui, ParityV1:New, +HwndhGui, V1ParityTitle
    Gui, ParityV1:Add, Text, vLblText, LabelIgnored
    Gui, ParityV1:Add, Edit, vEditBox, init-v1
    Gui, ParityV1:Add, CheckBox, vChkOpt Checked, CheckMe
    Gui, ParityV1:Add, ListView, vMyLV, K|V
    LV_Add("", "alpha", "10")
    LV_Add("", "beta", "20")
    lvCnt := LV_GetCount()
    LV_GetText(lvCell, 2, 2)
    Gui, ParityV1:Show, Hide w240 h140
    DetectHiddenWindows, On
    ex := WinExist("ahk_id " . hGui) > 0
    WinGetTitle, wt, ahk_id %hGui%
    GuiControl, ParityV1:, EditBox, changed-v1
    GuiControlGet, gotEdit, ParityV1:, EditBox
    GuiControlGet, gotChk, ParityV1:, ChkOpt
    Gui, ParityV1:Submit, NoHide
    Gui, ParityV1:Destroy
    _Out := "OK|" . ex . "|" . wt . "|" . gotEdit . "|" . EditBox . "|" . gotChk . "|" . ChkOpt . "|" . LblText . "|" . lvCnt . "|" . lvCell
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v2_gui_move_pos_clientpos_and_styles",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
g := Gui("+ToolWindow", "MovePosV2")
e := g.AddEdit("w120", "txt")
g.Show("Hide x20 y30 w260 h160")
dhw := DetectHiddenWindows(true)
WinMove(40, 50, 320, 210, "ahk_id " g.Hwnd)
WinGetPos(&wx, &wy, &ww, &wh, "ahk_id " g.Hwnd)
WinGetClientPos(&cx, &cy, &cw, &ch, "ahk_id " g.Hwnd)
en1 := ControlGetEnabled(e)
ControlSetEnabled(false, e)
en0 := ControlGetEnabled(e)
g.Destroy()
DetectHiddenWindows(dhw)
return wx "|" wy "|" ww "|" wh "|" (cw > 0 && cw <= ww) "|" (ch > 0 && ch <= wh) "|" en1 "|" en0
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v1_gui_new_options_title_and_lv_ops",
        dialect="v1",
        win32_categories=["window"],
        source=wrap_v1_body('''
    Gui, LVTest:New, +HwndhLV +Resize, LVTitle
    Gui, LVTest:Add, ListView, w220 r4, C1|C2|C3
    LV_Add("", "a", "b", "c")
    LV_Add("", "d", "e", "f")
    LV_Modify(2, "", "d2", "e2", "f2")
    cols := LV_GetCount("Col")
    colsC := LV_GetCount("C")
    LV_GetText(cell, 2, 3)
    LV_Delete(1)
    rowsAfter := LV_GetCount()
    Gui, LVTest:Show, Hide w240 h140
    DetectHiddenWindows, On
    WinGetTitle, titleOut, ahk_id %hLV%
    Gui, LVTest:Destroy
    _Out := "OK|" . (hLV > 0) . "|" . titleOut . "|" . cols . "|" . colsC . "|" . cell . "|" . rowsAfter
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v1_v2_menu_state_and_separators",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
m := Menu()
cb(*) => 0
m.Add("First", cb)
m.Add()
m.Add("Second", cb)
m.Add()
m.Add("Third", cb)
m.Check("First")
m.Disable("Second")
m.Rename("Third", "ThirdRenamed")
c1 := DllCall("user32\\GetMenuItemCount", "Ptr", m.Handle, "Int")
m.Delete("Second")
c2 := DllCall("user32\\GetMenuItemCount", "Ptr", m.Handle, "Int")
return (m.Handle != 0) "|" c1 "|" c2
'''),
    ))

    # ------------------------------------------------------------------
    # Suite 3: Events, OnMessage, Timers, Critical, Hooks & Hotkeys
    # ------------------------------------------------------------------
    cases.append(ParityCase(
        suite="hooks",
        case_id="v2_onmessage_sendmessage_dispatch",
        dialect="v2",
        win32_categories=["window", "dll"],
        source=wrap_v2_body('''
global gotW := 0, gotL := 0, gotH := 0, hits := 0
Handler(wParam, lParam, msg, hwnd) {
    global gotW, gotL, gotH, hits
    hits += 1
    gotW := wParam
    gotL := lParam
    gotH := (hwnd = A_ScriptHwnd)
    return wParam + lParam + 100
}
OnMessage(0x042A, Handler)
res1 := SendMessage(0x042A, 11, 22, , A_ScriptHwnd)
OnMessage(0x042A, Handler, 0)
res2 := SendMessage(0x042A, 33, 44, , A_ScriptHwnd)
return hits "|" gotW "|" gotL "|" gotH "|" res1 "|" res2
'''),
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v1_onmessage_sendmessage_dispatch",
        dialect="v1",
        win32_categories=["window", "dll"],
        source='''#NoEnv
#NoTrayIcon
SetBatchLines, -1
global gW := 0, gL := 0, gHits := 0
_MsgFn(wParam, lParam, msg, hwnd) {
    global gW, gL, gHits
    gHits += 1
    gW := wParam
    gL := lParam
    return wParam * 10 + lParam
}
OnMessage(0x042B, "_MsgFn")
DetectHiddenWindows, On
SendMessage, 0x042B, 5, 7, , ahk_id %A_ScriptHwnd%
r1 := ErrorLevel
OnMessage(0x042B, "_MsgFn", 0)
SendMessage, 0x042B, 8, 9, , ahk_id %A_ScriptHwnd%
r2 := ErrorLevel
FileAppend, % "OK|" . gHits . "|" . gW . "|" . gL . "|" . r1 . "|" . r2, *, UTF-8
ExitApp
''',
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v2_timers_critical_and_hotkey_api",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
c0 := A_IsCritical
Critical("On")
c1 := A_IsCritical
Critical("Off")
c2 := A_IsCritical
global ticks := 0
Tick() {
    global ticks
    ticks += 1
    if (ticks >= 3)
        SetTimer(Tick, 0)
}
SetTimer(Tick, 15)
start := A_TickCount
while (ticks < 3 && (A_TickCount - start) < 2000)
    Sleep(10)
cb := (*) => 0
Hotkey("^!+F11", cb)
Hotkey("^!+F11", "Off")
Hotkey("^!+F11", "On")
HotIf((*) => false)
Hotkey("^!+F11", cb)
HotIf()
return c0 "|" c1 "|" c2 "|" ticks "|" A_MenuMaskKey "|" GetKeyName("vkE8") "|" GetKeyVK("Enter")
'''),
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v1_critical_timer_hotkey_state",
        dialect="v1",
        win32_categories=["window"],
        source='''#NoEnv
#NoTrayIcon
SetBatchLines, -1
c0 := A_IsCritical
Critical, On
c1 := A_IsCritical
Critical, Off
c2 := A_IsCritical
ticks := 0
SetTimer, _DoTick, 15
start := A_TickCount
while (ticks < 2 && (A_TickCount - start) < 2000)
    Sleep, 10
Hotkey, ^!+F12, _DummyHK, On
Hotkey, ^!+F12, Off
FileAppend, % "OK|" . c0 . "|" . c1 . "|" . c2 . "|" . ticks . "|" . A_MenuMaskKey, *, UTF-8
ExitApp
_DoTick:
    ticks += 1
    if (ticks >= 2)
        SetTimer, _DoTick, Off
return
_DummyHK:
return
''',
    ))

    # ------------------------------------------------------------------
    # Suite 4: Concentrated QPV (v1) & tapkey (v2.1) Real-World Patterns
    # ------------------------------------------------------------------
    cases.append(ParityCase(
        suite="corpus",
        case_id="qpv_v1_objects_legacy_if_numget_regex",
        dialect="v1",
        win32_categories=["file"],
        source='''#NoEnv
#NoTrayIcon
SetBatchLines, -1
obj := Object()
obj[1] := "int1"
obj["1"] := "str1"
k := 1
s := "1"
rInt := obj[k]
rStr := obj[s]
rEmpty := obj[99]
fnObj := {fn: Func("_QpvTarget")}
bound := ObjBindMethod(fnObj, "fn", 7)
bRes := bound.Call(3)

_QpvTarget(this, a, b) {
    return a * 10 + b
}

cnt := 0
Loop, 5 {
    If (A_Index = 2)
        CONTINUE
    If (A_Index = 4)
        BREAK
    cnt += A_Index
}

VarSetCapacity(buf, 32, 0)
NumPut(0x11223344, buf, 4, "UInt")
StrPut("QPV", &buf + 12, "UTF-16")
ng := NumGet(&buf + 4, 0, "UInt")
sg := StrGet(&buf + 12, 3, "UTF-16")

pos := RegExMatch("img_123.png", "O)^(?<kind>img)_(?<num>\\d+)(*MARK:hit)\\.png$", m)
FileAppend, % "OK|" . rInt . "|" . rStr . "|" . (rEmpty = "") . "|" . bRes . "|" . cnt . "|" . ng . "|" . sg . "|" . pos . "|" . m["kind"] . "|" . m["num"] . "|" . m.Mark, *, UTF-8
ExitApp
''',
    ))

    cases.append(ParityCase(
        suite="corpus",
        case_id="tapkey_v21_layers_inputhook_timers",
        dialect="v2.1",
        win32_categories=["window"],
        source=wrap_v2_body('''
class LayerMgr {
    static active := "nav"
    layers := Map("nav", Map("a", "left"), "edit", Map("a", "all"))
    Resolve(key) {
        layer := this.layers[LayerMgr.active]
        return layer.Has(key) ? layer[key] : ""
    }
}
mgr := LayerMgr()
r1 := mgr.Resolve("a")
LayerMgr.active := "edit"
r2 := mgr.Resolve("a")
ih := InputHook("V L1 T0.05")
ih.KeyOpt("{All}", "+N")
ih.Start()
reason := ih.Wait(0.1)
ih.Stop()
return r1 "|" r2 "|" (reason != "") "|" ih.InProgress
''', req=">=2.1-alpha.40"),
    ))

    # ------------------------------------------------------------------
    # Suite 5: Extended Processes, Files/Shortcuts/BinaryIO, Download, Groups,
    # Rich Controls, Virtual Input/Sound, v2.1 Structs, and AHK_H (h-v1/h-v2)
    # ------------------------------------------------------------------
    cases.append(ParityCase(
        suite="win32",
        case_id="v2_run_runwait_process_ops",
        dialect="v2",
        win32_categories=["process"],
        source=wrap_v2_body('''
rc := RunWait(A_ComSpec " /c exit 7", , "Hide")
pid := 0
Run(A_ComSpec " /c ping -n 2 127.0.0.1 >nul", , "Hide", &pid)
selfPid := ProcessExist()
selfName := ProcessGetName(selfPid)
selfPath := ProcessGetPath(selfPid)
closedPid := ProcessWaitClose(pid, 4)
exAfter := ProcessExist(pid)
return rc "|" (pid > 0) "|" (selfPid > 0) "|" (InStr(selfName, ".exe") > 0) "|" (FileExist(selfPath) != "") "|" ((closedPid = 0 || closedPid = pid) ? 1 : 0) "|" exAfter
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_run_runwait_process_ops",
        dialect="v1",
        win32_categories=["process"],
        source=wrap_v1_body('''
    RunWait, %ComSpec% /c exit 7, , Hide UseErrorLevel
    rc := ErrorLevel
    Run, %ComSpec% /c ping -n 2 127.0.0.1 >nul, , Hide, childPid
    Process, Exist
    selfPid := ErrorLevel
    Process, WaitClose, %childPid%, 4
    wc := ErrorLevel
    Process, Exist, %childPid%
    exAfter := ErrorLevel
    _Out := "OK|" . rc . "|" . (childPid > 0) . "|" . (selfPid > 0) . "|" . ((wc = 0 || wc = childPid) ? 1 : 0) . "|" . exAfter
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_shortcuts_file_meta_and_binary_io",
        dialect="v2",
        win32_categories=["file"],
        source=wrap_v2_body(f'''
dirA := "{w}\\ext_a"
dirB := "{w}\\ext_b"
DirCreate(dirA)
src := dirA "\\bin.dat"
f := FileOpen(src, "w")
bufW := Buffer(8, 0)
NumPut("UInt", 0xCAFEBABE, "UInt", 0x12345678, bufW, 0)
wrote := f.RawWrite(bufW, 8)
len1 := f.Length
pos1 := f.Pos
f.Seek(0, 0)
pos0 := f.Pos
f.Close()

f2 := FileOpen(src, "r")
bufR := Buffer(8, 0)
got := f2.RawRead(bufR, 8)
eof1 := f2.AtEOF
f2.Close()
v1 := NumGet(bufR, 0, "UInt")
v2 := NumGet(bufR, 4, "UInt")

FileSetAttrib("+R", src)
attrR := InStr(FileGetAttrib(src), "R") > 0
FileSetAttrib("-R", src)
sz := FileGetSize(src)
FileSetTime("20250102030405", src, "M")
tm := SubStr(FileGetTime(src, "M"), 1, 8)

cp := dirA "\\copy.dat"
mv := dirA "\\moved.dat"
FileCopy(src, cp, 1)
FileMove(cp, mv, 1)
mvEx := FileExist(mv) != "" && FileExist(cp) = ""

DirCopy(dirA, dirB, 1)
bEx := FileExist(dirB "\\moved.dat") != ""
DirDelete(dirB, true)
bGone := DirExist(dirB) = ""

lnk := dirA "\\test.lnk"
FileCreateShortcut(A_ComSpec, lnk, dirA, "/c echo hi", "ShortcutDesc")
FileGetShortcut(lnk, &outTgt, &outDir, &outArgs, &outDesc)
DirDelete(dirA, true)
return wrote "|" len1 "|" pos1 "|" pos0 "|" got "|" eof1 "|" Format("{{:08X}}_{{:08X}}", v1, v2) "|" attrR "|" sz "|" tm "|" mvEx "|" bEx "|" bGone "|" outArgs "|" outDesc
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_shortcut_file_meta_and_dir_ops",
        dialect="v1",
        win32_categories=["file"],
        source=wrap_v1_body(f'''
    dirA := "{w}\\ext1_a"
    dirB := "{w}\\ext1_b"
    FileCreateDir, %dirA%
    src := dirA . "\\sample.txt"
    FileDelete, %src%
    FileAppend, HelloMeta, %src%
    FileSetAttrib, +R, %src%
    FileGetAttrib, attr, %src%
    FileSetAttrib, -R, %src%
    FileGetSize, sz, %src%
    cp := dirA . "\\cp.txt"
    mv := dirA . "\\mv.txt"
    FileCopy, %src%, %cp%, 1
    FileMove, %cp%, %mv%, 1
    FileCopyDir, %dirA%, %dirB%, 1
    exCopy := FileExist(dirB . "\\mv.txt") != ""
    FileRemoveDir, %dirB%, 1
    goneDir := FileExist(dirB) = ""
    lnk := dirA . "\\sc1.lnk"
    FileCreateShortcut, %ComSpec%, %lnk%, %dirA%, /c echo v1, DescV1
    FileGetShortcut, %lnk%, outTgt, outDir, outArgs, outDesc
    FileRemoveDir, %dirA%, 1
    _Out := "OK|" . (InStr(attr, "R") > 0) . "|" . sz . "|" . (FileExist(mv) = "" && !exCopy ? 0 : 1) . "|" . goneDir . "|" . outArgs . "|" . outDesc
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v2_download_local_http",
        dialect="v2",
        win32_categories=["file", "process"],
        source=wrap_v2_body(f'''
dst := "{w}\\dl_v2.txt"
Download("{http_url}/ok.txt", dst)
txt := FileRead(dst, "UTF-8")
FileDelete(dst)
err404 := "none"
try Download("http://127.0.0.1:9/unreachable", dst)
catch as e
    err404 := Type(e)
return txt "|" (err404 != "none")
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v21_download_local_http",
        dialect="v2.1",
        win32_categories=["file", "process"],
        source=wrap_v2_body(f'''
dst := "{w}\\dl_v21.txt"
Download("{http_url}/ok.txt", dst)
txt := FileRead(dst, "UTF-8")
FileDelete(dst)
return txt
''', req=">=2.1-alpha.40"),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v1_urldownloadtofile_local_http",
        dialect="v1",
        win32_categories=["file", "process"],
        source=wrap_v1_body(f'''
    dst := "{w}\\dl_v1.txt"
    FileDelete, %dst%
    URLDownloadToFile, {http_url}/ok.txt, %dst%
    el := ErrorLevel
    FileRead, txt, %dst%
    FileDelete, %dst%
    _Out := "OK|" . el . "|" . txt
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v2_window_groups_and_states",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
dhw := DetectHiddenWindows(true)
g1 := Gui("+ToolWindow", "GrpW1")
g1.AddEdit("w120", "e1")
g1.AddButton("w80", "b1")
g2 := Gui("+ToolWindow", "GrpW2")
g1.Show("Hide w180 h100")
g2.Show("Hide w180 h100")
h1 := g1.Hwnd
h2 := g2.Hwnd
GroupAdd("ParityGrp2", "ahk_id " h1)
GroupAdd("ParityGrp2", "ahk_id " h2)
GroupDeactivate("ParityGrp2")
mm0 := WinGetMinMax("ahk_id " h1)
ctrls := WinGetControls("ahk_id " h1)
chwnds := WinGetControlsHwnd("ahk_id " h1)
WinSetAlwaysOnTop(1, "ahk_id " h1)
exAot := (WinGetExStyle("ahk_id " h1) & 0x8) != 0
WinSetAlwaysOnTop(0, "ahk_id " h1)
WinSetTransparent(200, "ahk_id " h1)
WinSetEnabled(0, "ahk_id " h1)
stDis := (WinGetStyle("ahk_id " h1) & 0x08000000) != 0
WinSetEnabled(1, "ahk_id " h1)
WinShow("ahk_id " h1)
WinHide("ahk_id " h1)
DetectHiddenWindows(false)
hidOk := !WinExist("ahk_id " h1)
DetectHiddenWindows(true)
GroupClose("ParityGrp2", "A")
g1.Destroy()
g2.Destroy()
DetectHiddenWindows(dhw)
return mm0 "|" ctrls.Length "|" chwnds.Length "|" exAot "|" stDis "|" hidOk
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v1_window_groups_and_states",
        dialect="v1",
        win32_categories=["window"],
        source=wrap_v1_body('''
    DetectHiddenWindows, On
    Gui, WG1:New, +Hwndh1, V1GrpWin1
    Gui, WG1:Add, Edit, w100, a
    Gui, WG2:New, +Hwndh2, V1GrpWin2
    Gui, WG1:Show, Hide w160 h90
    Gui, WG2:Show, Hide w160 h90
    GroupAdd, V1PGrp, ahk_id %h1%
    GroupAdd, V1PGrp, ahk_id %h2%
    GroupDeactivate, V1PGrp
    WinGet, wlist, List, ahk_group V1PGrp
    WinSet, Disable, , ahk_id %h1%
    WinGet, st1, Style, ahk_id %h1%
    WinSet, Enable, , ahk_id %h1%
    WinShow, ahk_id %h1%
    WinHide, ahk_id %h1%
    GroupClose, V1PGrp, A
    ex1 := WinExist("ahk_id " h1) ? 1 : 0
    ex2 := WinExist("ahk_id " h2) ? 1 : 0
    Gui, WG1:Destroy
    Gui, WG2:Destroy
    _Out := "OK|" . wlist . "|" . ((st1 & 0x08000000) != 0) . "|" . (ex1 + ex2 <= 2)
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v2_gui_treeview_tab_slider_updown_altsubmit",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
g := Gui("+ToolWindow", "RichCtrlsV2")
tv := g.AddTreeView("w180 r5")
p1 := tv.Add("Root1")
c1 := tv.Add("Child1", p1)
tv.Modify(c1, , "Child1Mod")
tvCnt := tv.GetCount()
tvTxt := tv.GetText(c1)
tvPar := tv.GetParent(c1) = p1
tvCh := tv.GetChild(p1) = c1
tv.Delete(c1)
tvCntAfter := tv.GetCount()

tab := g.AddTab3("vMyTab w180 h60", ["T1", "T2"])
tab.Choose(2)
sld := g.AddSlider("vMySld Range0-50", 25)
ud := g.AddUpDown("vMyUd Range1-20", 12)
prg := g.AddProgress("vMyPrg Range0-100", 60)
ddlAlt := g.AddDropDownList("vDdlAlt AltSubmit Choose2", ["A", "B", "C"])
lbAlt := g.AddListBox("vLbAlt AltSubmit Choose2 r3", ["L1", "L2", "L3"])
cbAlt := g.AddComboBox("vCbAlt AltSubmit Choose2", ["C1", "C2", "C3"])
g.Show("Hide w260 h320")
saved := g.Submit(false)
g.Destroy()
return tvCnt "|" tvTxt "|" tvPar "|" tvCh "|" tvCntAfter "|" Type(saved.MyTab) ":" saved.MyTab "|" Type(saved.MySld) ":" saved.MySld "|" Type(saved.MyUd) ":" saved.MyUd "|" Type(saved.DdlAlt) ":" saved.DdlAlt "|" Type(saved.LbAlt) ":" saved.LbAlt "|" Type(saved.CbAlt) ":" saved.CbAlt "|" saved.HasOwnProp("MyPrg")
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v2_control_items_edit_and_check_apis",
        dialect="v2",
        win32_categories=["window"],
        source=wrap_v2_body('''
g := Gui("+ToolWindow", "CtrlApisV2")
e := g.AddEdit("x10 y10 w160 r3", "line1`r`nline2")
chk := g.AddCheckBox("x10 y70 w120", "Flag")
ddl := g.AddDropDownList("x10 y100 w140", ["Alpha", "Beta", "Gamma"])
g.Show("Hide w220 h160")
dhw := DetectHiddenWindows(true)
hwnd := g.Hwnd
ControlSetChecked(1, chk, "ahk_id " hwnd)
c1 := ControlGetChecked(chk, "ahk_id " hwnd)
ControlSetChecked(0, chk, "ahk_id " hwnd)
c0 := ControlGetChecked(chk, "ahk_id " hwnd)
ControlChooseIndex(2, ddl, "ahk_id " hwnd)
ch1 := ControlGetChoice(ddl, "ahk_id " hwnd)
ControlChooseString("Gam", ddl, "ahk_id " hwnd)
ch2 := ControlGetChoice(ddl, "ahk_id " hwnd)
ControlAddItem("Delta", ddl, "ahk_id " hwnd)
fi := ControlFindItem("Delta", ddl, "ahk_id " hwnd)
items := ControlGetItems(ddl, "ahk_id " hwnd)
ControlDeleteItem(fi, ddl, "ahk_id " hwnd)
lc1 := EditGetLineCount(e, "ahk_id " hwnd)
l2 := EditGetLine(2, e, "ahk_id " hwnd)
EditPaste("INS", e, "ahk_id " hwnd)
hasIns := InStr(e.Text, "INS") > 0
ControlMove(22, 24, 150, 48, e, "ahk_id " hwnd)
ControlGetPos(&cx, &cy, &cw, &ch, e, "ahk_id " hwnd)
g.Destroy()
DetectHiddenWindows(dhw)
return c1 "|" c0 "|" ch1 "|" ch2 "|" fi "|" items.Length "|" items[4] "|" lc1 "|" l2 "|" hasIns "|" cx "|" cy "|" cw "|" ch
'''),
    ))

    cases.append(ParityCase(
        suite="gui",
        case_id="v1_gui_treeview_guicontrol_and_get",
        dialect="v1",
        win32_categories=["window"],
        source=wrap_v1_body('''
    Gui, V1Rich:New, +HwndhW, RichV1
    Gui, V1Rich:Add, TreeView, w180 r4
    r1 := TV_Add("Top")
    r2 := TV_Add("Sub", r1)
    TV_Modify(r2, , "SubMod")
    cnt1 := TV_GetCount()
    TV_GetText(t2, r2)
    parOk := (TV_GetParent(r2) = r1)
    chOk := (TV_GetChild(r1) = r2)
    TV_Delete(r2)
    cnt2 := TV_GetCount()
    Gui, V1Rich:Add, Edit, vMyE w120, init
    Gui, V1Rich:Add, CheckBox, vMyC, Chk
    Gui, V1Rich:Add, DropDownList, vMyD Choose1, A|B|C
    Gui, V1Rich:Add, Slider, vMyS Range0-50, 15
    Gui, V1Rich:Show, Hide w240 h240
    GuiControl, V1Rich:, MyE, nextText
    GuiControl, V1Rich:, MyC, 1
    GuiControl, V1Rich:Choose, MyD, 3
    GuiControl, V1Rich:, MyS, 33
    GuiControlGet, ge, V1Rich:, MyE
    GuiControlGet, gc, V1Rich:, MyC
    GuiControlGet, gd, V1Rich:, MyD
    GuiControlGet, gs, V1Rich:, MyS
    Gui, V1Rich:Destroy
    _Out := "OK|" . cnt1 . "|" . t2 . "|" . parOk . "|" . chOk . "|" . cnt2 . "|" . ge . "|" . gc . "|" . gd . "|" . gs
'''),
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v2_virtual_send_mouse_blockinput_sound",
        dialect="v2",
        block_hooks=True,
        win32_categories=["window"],
        source=wrap_v2_body('''
RunAs()
BlockInput("Send")
BlockInput("Default")
SendInput("ab")
SendEvent("c")
SendPlay("d")
Send("e")
SendText("fg")
MouseMove(110, 120, 0)
MouseGetPos(&mx, &my)
Click(110, 120, 0)
MouseClick("Left", 110, 120, 0, 0)
MouseClickDrag("Left", 110, 120, 115, 125, 0)
SoundBeep(37, 1)
spErr := "ok"
try SoundPlay("C:\\nonexistent_ahk_parity_sound.wav")
catch as err
    spErr := Type(err)
smErr := "ok"
try SoundSetMute(1, , "NonExistentAudioDeviceXYZ")
catch as err
    smErr := Type(err)
svErr := "ok"
try SoundSetVolume(50, , "NonExistentAudioDeviceXYZ")
catch as err
    svErr := Type(err)
kn := GetKeyName("Enter")
vk := GetKeyVK("Enter")
sc := GetKeySC("Enter")
return (mx >= 0 && my >= 0) "|" spErr "|" smErr "|" svErr "|" kn "|" vk "|" (sc > 0)
'''),
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v21_virtual_send_mouse_blockinput_sound",
        dialect="v2.1",
        block_hooks=True,
        win32_categories=["window"],
        source=wrap_v2_body('''
RunAs()
BlockInput("Send")
BlockInput("Default")
SendInput("ab")
SendEvent("c")
SendPlay("d")
Send("e")
SendText("fg")
MouseMove(90, 95, 0)
mgRes := "ok"
try {
    MouseGetPos(&mx, &my)
    mgRes := String(mx >= 0 && my >= 0)
} catch as err {
    mgRes := Type(err)
}
Click(90, 95, 0)
MouseClick("Left", 90, 95, 0, 0)
MouseClickDrag("Left", 90, 95, 95, 100, 0)
SoundBeep(37, 1)
spErr := "ok"
try SoundPlay("C:\\nonexistent_ahk_parity_sound.wav")
catch as err
    spErr := Type(err)
smErr := "ok"
try SoundSetMute(1, , "NonExistentAudioDeviceXYZ")
catch as err
    smErr := Type(err)
svErr := "ok"
try SoundSetVolume(50, , "NonExistentAudioDeviceXYZ")
catch as err
    svErr := Type(err)
return mgRes "|" spErr "|" smErr "|" svErr
''', req=">=2.1-alpha.40"),
    ))

    cases.append(ParityCase(
        suite="hooks",
        case_id="v1_virtual_mouse_sound_and_key_apis",
        dialect="v1",
        block_hooks=True,
        win32_categories=["window"],
        source=wrap_v1_body('''
    MouseMove, 80, 90, 0
    MouseGetPos, mx, my
    SoundBeep, 37, 1
    SoundPlay, C:\\nonexistent_ahk_parity_sound.wav
    sp := ErrorLevel
    kn := GetKeyName("Enter")
    vk := GetKeyVK("Enter")
    sc := GetKeySC("Enter")
    _Out := "OK|" . (mx >= 0 && my >= 0) . "|" . sp . "|" . kn . "|" . vk . "|" . (sc > 0)
'''),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="v21_nested_structs_and_typed_props",
        dialect="v2.1",
        win32_categories=["dll"],
        source=wrap_v2_body('''
class Inner {
    a : i32
    b : u16
}
class Outer {
    pt : Inner
    tag : u32
}
o := Outer()
o.pt.a := -42
o.pt.b := 900
o.tag := 0x12345678
sz := ObjGetDataSize(o)
ptr := ObjGetDataPtr(o)
return sz "|" (ptr != 0) "|" o.pt.a "|" o.pt.b "|" Format("{:X}", o.tag) "|" NumGet(ptr, 0, "Int")
''', req=">=2.1-alpha.40"),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="hv2_critical_section_and_dynacall",
        dialect="h-v2",
        win32_categories=["dll"],
        source=wrap_v2_body('''
cs := CriticalSection()
EnterCriticalSection(cs)
LeaveCriticalSection(cs)
DeleteCriticalSection(cs)
s := Struct("Int x; Int y")
s.x := 11
s.y := 22
md := DynaCall("kernel32\\MulDiv", "i=iii", 6, 7, 2)
return s.x "|" s.y "|" md()
''', req=None),
    ))

    cases.append(ParityCase(
        suite="win32",
        case_id="hv1_critical_section_and_dynacall",
        dialect="h-v1",
        win32_categories=["dll"],
        source=wrap_v1_body('''
    cs := CriticalSection()
    EnterCriticalSection(cs)
    LeaveCriticalSection(cs)
    DeleteCriticalSection(cs)
    s := Struct("Int x; Int y")
    s.x := 11
    s.y := 22
    md := DynaCall("kernel32\\MulDiv", "i=iii", 6, 7, 2)
    _Out := "OK|" . s.x . "|" . s.y . "|" . md.()
'''),
    ))

    return cases


def probe_memory_gui_and_hooks(client: AhkMcpClient) -> list[dict[str, Any]]:
    """Run live interactive probes via `debug_launch`, `gui_render`, and `key_history`."""
    checks: list[dict[str, Any]] = []

    # 1. Live `gui_render` comparison: vanilla v2.1 vs rust-v2 on the same Gui script
    gui_src = (
        'g := Gui(, "ParityLiveMem")\n'
        'g.Add("Edit", "w180", "probe-edit")\n'
        'g.Add("Button", "w80", "ProbeBtn")\n'
        'g.Show("w260 h140")\n'
        'x := 1\n'
    )
    gui_snap: dict[str, Any] = {}
    for label, interp, headless in [("vanilla", "v2.1", False), ("rust", "rust-v2", True)]:
        sid = ""
        try:
            dl = client.tool("debug_launch", {
                "source": gui_src,
                "interpreter": interp,
                "stop_on_entry": True,
                "headless": headless,
                "suppress_dialogs": True,
                "render_gui": False,
            })
            sid = dl.get("sessionId", "")
            if not sid:
                gui_snap[label] = {"ok": False, "error": dl}
                continue
            client.tool("breakpoint_set", {"session_id": sid, "line": 5})
            cont = client.tool("debug_continue", {"session_id": sid, "wait_ms": 5000})
            gl = client.tool("gui_render", {"session_id": sid, "action": "list"})
            wins = [w for w in gl.get("windows", []) if w.get("title") == "ParityLiveMem"]
            hwnd = wins[0].get("hwnd", "") if wins else ""
            gi = client.tool("gui_render", {"session_id": sid, "action": "inspect", "hwnd": hwnd}) if hwnd else {}
            iwins = gi.get("windows", [])
            ctrls = iwins[0].get("controls", []) if iwins else []
            ri = client.tool("runtime_inspect", {"session_id": sid, "aspect": "all"})
            gui_snap[label] = {
                "ok": bool(cont.get("ok")) and len(wins) == 1,
                "state": cont.get("state"),
                "visible": wins[0].get("visible") if wins else None,
                "controls": [
                    {"class": str(c.get("class", "")).lower(), "text": c.get("text", "")}
                    for c in ctrls
                ],
                "runtime_ok": bool(ri.get("ok")),
            }
        finally:
            if sid:
                client.tool("debug_terminate", {"session_id": sid})

    van_ctrls = {(c["class"].split("1")[0].rstrip("0123456789"), c["text"]) for c in gui_snap.get("vanilla", {}).get("controls", [])}
    rust_ctrls = {(c["class"].split("1")[0].rstrip("0123456789"), c["text"]) for c in gui_snap.get("rust", {}).get("controls", [])}
    checks.append({
        "probe": "live_gui_render_memory_parity",
        "diverged": not (
            gui_snap.get("vanilla", {}).get("ok")
            and gui_snap.get("rust", {}).get("ok")
            and {"probe-edit", "ProbeBtn"}.issubset({t for _, t in van_ctrls})
            and {"probe-edit", "ProbeBtn"}.issubset({t for _, t in rust_ctrls})
        ),
        "vanilla": gui_snap.get("vanilla"),
        "rust": gui_snap.get("rust"),
    })

    # 2. Live `key_history` + `block_hooks=True` + deterministic hotkey injection on v2.1
    hk_sid = ""
    try:
        hk_src = (
            "Persistent()\n"
            "InstallKeybdHook()\n"
            "hit_count := 0\n"
            "Hotkey('^+k', OnCombo)\n"
            "OnCombo(hk) {\n"
            "    global hit_count\n"
            "    hit_count += 1\n"
            "}\n"
            "Sleep(150)\n"
            "loop {\n"
            "    Sleep(40)\n"
            "}\n"
        )
        dl = client.tool("debug_launch", {
            "source": hk_src,
            "interpreter": "v2.1",
            "stop_on_entry": False,
            "headless": False,
            "suppress_dialogs": True,
            "render_gui": False,
            "block_hooks": True,
        })
        hk_sid = dl.get("sessionId", "")
        hk_list: dict[str, Any] = {}
        hooks_list: dict[str, Any] = {}
        for _ in range(20):
            hk_list = client.tool("key_history", {"session_id": hk_sid, "action": "hotkeys"})
            hooks_list = client.tool("key_history", {"session_id": hk_sid, "action": "hooks"})
            if hk_list.get("hotkeys") and hooks_list.get("hooks"):
                break
            time.sleep(0.1)
        inj = client.tool("key_history", {
            "session_id": hk_sid,
            "action": "inject",
            "key": "^+k",
            "source": "hotkey",
            "event": "press",
        })
        time.sleep(0.15)
        client.tool("debug_pause", {"session_id": hk_sid})
        ev = client.tool("eval", {"session_id": hk_sid, "expr": "hit_count"})
        checks.append({
            "probe": "live_key_history_virtual_hook_inject_v21",
            "diverged": not (
                dl.get("ok") is True
                and any(h.get("combo") == "^+K" for h in hk_list.get("hotkeys", []))
                and any(h.get("hookType") == "WH_KEYBOARD_LL" and h.get("blocked") for h in hooks_list.get("hooks", []))
                and inj.get("ok") is True
                and str(ev.get("value", "")) == "1"
            ),
            "hotkeys": hk_list.get("hotkeys"),
            "hooks": hooks_list.get("hooks"),
            "inject": inj,
            "hit_count_eval": ev,
        })
    finally:
        if hk_sid:
            client.tool("debug_terminate", {"session_id": hk_sid})

    # 3. Live virtualized `key_history` + `block_hooks=True` Send/MouseMove parity
    kh_src = (
        'SendText("hi")\n'
        'MouseMove(42, 64, 0)\n'
        'MouseGetPos(&mx, &my)\n'
        'FileAppend((mx >= 0 && my >= 0 ? 1 : 0), "*")\n'
        'ExitApp(0)\n'
    )
    kh_van = client.tool("run", {
        "source": kh_src,
        "interpreter": "v2",
        "block_hooks": True,
        "key_history": True,
        "timeout_ms": 8000,
    })
    kh_rust = client.tool("run", {
        "source": kh_src,
        "interpreter": "rust-v2",
        "block_hooks": True,
        "key_history": True,
        "timeout_ms": 8000,
    })
    kh_van_ev = (kh_van.get("keyHistory") or {}).get("totalEvents", 0)
    kh_rust_out = str(kh_rust.get("console") or "")
    checks.append({
        "probe": "live_key_history_send_parity",
        "diverged": not (
            kh_van.get("ok") is True
            and str(kh_van.get("output", "")) == "1"
            and kh_van_ev >= 1
            and kh_rust.get("ok") is True
            and kh_rust_out == "1"
        ),
        "vanilla": {"ok": kh_van.get("ok"), "out": kh_van.get("output"), "events": kh_van_ev},
        "rust": {"ok": kh_rust.get("ok"), "out": kh_rust_out, "error": kh_rust.get("error")},
    })

    return checks


def run_suite(args: argparse.Namespace) -> int:
    if not AHK_MCP_EXE.is_file():
        print(f"ERROR: ahk-mcp binary not found at {AHK_MCP_EXE}", file=sys.stderr)
        return 2
    rust_path = Path(args.rust_ahk).resolve()
    if not rust_path.is_file():
        print(f"ERROR: Rust ahk binary not found at {rust_path}", file=sys.stderr)
        return 2

    http_srv, http_url = start_local_http_server()
    reg_root = f"HKCU\\Software\\AHK_Parity_Test_{uuid.uuid4().hex[:8]}"
    win_tmp = Path("/mnt/c/Users/danalec/AppData/Local/Temp")
    tmp_parent = str(win_tmp) if win_tmp.is_dir() else None
    temp_dir = tempfile.TemporaryDirectory(dir=tmp_parent, prefix="ahk-win32-parity-")
    work_win = to_win_path(temp_dir.name)
    client = AhkMcpClient(rust_path)

    report: dict[str, Any] = {
        "rust_ahk": str(rust_path),
        "cases": [],
        "live_probes": [],
        "summary": {},
    }

    try:
        cases = build_cases(work_win, reg_root, http_url)
        if args.suite != "all":
            cases = [c for c in cases if c.suite == args.suite]

        batch_groups: dict[str, list[ParityCase]] = collections.defaultdict(list)
        hooked_cases: list[ParityCase] = []
        for c in cases:
            if c.block_hooks:
                hooked_cases.append(c)
            else:
                batch_groups[c.dialect].append(c)

        diff_traces_used = 0
        for dialect, group in batch_groups.items():
            van_interp, rust_interp = dialect_to_interpreters(dialect)
            pm_cases = [{"id": c.case_id, "source": c.source} for c in group]
            pm = client.tool(
                "probe_matrix",
                {
                    "cases": pm_cases,
                    "interpreters": [van_interp, rust_interp],
                    "mode": "run",
                    "trace": True,
                    "win32_categories": ["file", "window", "registry", "dll", "process", "com"],
                    "timeout_ms": args.timeout_ms,
                },
                timeout=max(120.0, len(group) * 15.0),
            )
            results = pm.get("results") or []
            if len(results) != len(group):
                raise RuntimeError(f"probe_matrix returned {len(results)} results for {len(group)} cases: {pm}")

            for c, row in zip(group, results):
                outcomes = row.get("outcomes") or {}
                van_norm = normalize_outcome(van_interp, outcomes.get(van_interp, {}), c.normalize_ws)
                rust_norm = normalize_outcome(rust_interp, outcomes.get(rust_interp, {}), c.normalize_ws)
                diverged = (
                    van_norm["ok"] != rust_norm["ok"]
                    or van_norm["output"] != rust_norm["output"]
                    or bool(van_norm["dialogs"]) != bool(rust_norm["dialogs"])
                )
                entry: dict[str, Any] = {
                    "suite": c.suite,
                    "case_id": c.case_id,
                    "dialect": c.dialect,
                    "diverged": diverged,
                    "vanilla": van_norm,
                    "rust": rust_norm,
                }
                if diverged and diff_traces_used < args.max_diff_traces and not van_norm["hung"] and not rust_norm["hung"]:
                    diff_traces_used += 1
                    dt = client.tool(
                        "diff_trace",
                        {
                            "interp_a": van_interp,
                            "interp_b": rust_interp,
                            "source": c.source,
                            "timeout_ms": args.timeout_ms,
                        },
                        timeout=max(45.0, args.timeout_ms / 1000.0 + 15.0),
                    )
                    entry["diff_trace"] = {
                        "equivalentOutput": dt.get("equivalentOutput"),
                        "equivalentOutcome": dt.get("equivalentOutcome"),
                        "divergence": dt.get("divergence"),
                    }
                report["cases"].append(entry)

        for c in hooked_cases:
            van_interp, rust_interp = dialect_to_interpreters(c.dialect)
            van_raw = client.tool(
                "run",
                {
                    "source": c.source,
                    "interpreter": van_interp,
                    "block_hooks": True,
                    "key_history": c.key_history,
                    "trace": True,
                    "win32_categories": c.win32_categories,
                    "timeout_ms": args.timeout_ms,
                },
                timeout=max(45.0, args.timeout_ms / 1000.0 + 15.0),
            )
            rust_raw = client.tool(
                "run",
                {
                    "source": c.source,
                    "interpreter": rust_interp,
                    "block_hooks": True,
                    "key_history": c.key_history,
                    "trace": True,
                    "win32_categories": c.win32_categories,
                    "timeout_ms": args.timeout_ms,
                },
                timeout=max(45.0, args.timeout_ms / 1000.0 + 15.0),
            )
            van_norm = normalize_outcome(van_interp, van_raw, c.normalize_ws)
            rust_norm = normalize_outcome(rust_interp, rust_raw, c.normalize_ws)
            diverged = (
                van_norm["ok"] != rust_norm["ok"]
                or van_norm["output"] != rust_norm["output"]
                or bool(van_norm["dialogs"]) != bool(rust_norm["dialogs"])
            )
            report["cases"].append({
                "suite": c.suite,
                "case_id": c.case_id,
                "dialect": c.dialect,
                "diverged": diverged,
                "vanilla": van_norm,
                "rust": rust_norm,
            })

        if args.suite in ("all", "gui", "hooks"):
            report["live_probes"] = probe_memory_gui_and_hooks(client)

        suite_counts: dict[str, dict[str, int]] = collections.defaultdict(lambda: {"total": 0, "passed": 0, "diverged": 0})
        for item in report["cases"]:
            st = suite_counts[item["suite"]]
            st["total"] += 1
            if item["diverged"]:
                st["diverged"] += 1
            else:
                st["passed"] += 1
        for lp in report["live_probes"]:
            st = suite_counts["live_probes"]
            st["total"] += 1
            if lp["diverged"]:
                st["diverged"] += 1
            else:
                st["passed"] += 1

        total = sum(s["total"] for s in suite_counts.values())
        diverged_total = sum(s["diverged"] for s in suite_counts.values())
        report["summary"] = {
            "total": total,
            "passed": total - diverged_total,
            "diverged": diverged_total,
            "by_suite": dict(suite_counts),
        }

        print("=== Win32 & Runtime Parity Summary ===")
        for sname, counts in suite_counts.items():
            print(f"  {sname:12s}  {counts['passed']}/{counts['total']} passed  ({counts['diverged']} diverged)")
        print(f"Total: {total - diverged_total}/{total} passed, {diverged_total} diverged\n")

        for item in report["cases"]:
            status = "DIVERGED" if item["diverged"] else "PASS"
            print(f"[{status:8s}] {item['suite']}/{item['case_id']} ({item['dialect']})")
            if item["diverged"]:
                print(f"  vanilla: ok={item['vanilla']['ok']} out={item['vanilla']['output']!r} apis={item['vanilla']['win32_apis'][:6]}")
                print(f"  rust   : ok={item['rust']['ok']} out={item['rust']['output']!r} err={item['rust']['error']!r} line={item['rust']['error_line']}")
                if "diff_trace" in item:
                    print(f"  diff_trace: {item['diff_trace'].get('divergence')}")

        for lp in report["live_probes"]:
            status = "DIVERGED" if lp["diverged"] else "PASS"
            print(f"[{status:8s}] live_probes/{lp['probe']}")
            if lp["diverged"]:
                print(f"  detail: {json.dumps(lp, ensure_ascii=False)[:400]}")

        if args.json:
            Path(args.json).write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")
            print(f"\nWrote JSON report to {args.json}")

        return 1 if diverged_total else 0
    finally:
        client.close()
        http_srv.shutdown()
        http_srv.server_close()
        # Best-effort cleanup of temp registry key in case a test crashed mid-way.
        subprocess.run(["reg.exe", "delete", reg_root, "/f"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        temp_dir.cleanup()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=["all", "win32", "gui", "hooks", "corpus"], default="all")
    parser.add_argument("--rust-ahk", default=str(DEFAULT_RUST_AHK))
    parser.add_argument("--json", help="Optional path to write full JSON parity report")
    parser.add_argument("--timeout-ms", type=int, default=12000)
    parser.add_argument("--max-diff-traces", type=int, default=20)
    args = parser.parse_args()
    return run_suite(args)


if __name__ == "__main__":
    sys.exit(main())
