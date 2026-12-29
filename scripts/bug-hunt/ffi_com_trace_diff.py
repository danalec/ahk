#!/usr/bin/env python3
"""Front 4: Win32 / COM / DllCall / Callback / v2.1 Struct FFI Differential Harness."""

import os
import pathlib
import subprocess
import sys
import tempfile

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]


def _pick_exe(*candidates: pathlib.Path) -> str:
    for path in candidates:
        if path.exists():
            return str(path)
    return str(candidates[0])


VANILLA_V20 = _pick_exe(
    REPO_ROOT.parent / "ahk-mcp/oracles/v2/AutoHotkey64.exe",
    REPO_ROOT.parent / "refs/AutoHotkey-2.0.33/AutoHotkey64.exe",
)
VANILLA_V21 = _pick_exe(
    REPO_ROOT.parent / "ahk-mcp/oracles/v2.1/AutoHotkey64.exe",
    REPO_ROOT.parent / "refs/ahk-v2.1-alpha.40/AutoHotkey64.exe",
)
RUST_AHK = _pick_exe(
    REPO_ROOT / "target/debug/ahk.exe",
    REPO_ROOT / "target/release/ahk.exe",
)

V20_PROBES = [
    ("dll_lstrlenW", r'''
return DllCall("kernel32\lstrlenW", "WStr", "HelloAHK", "Int")
'''),
    ("dll_MulDiv", r'''
return DllCall("kernel32\MulDiv", "Int", 6, "Int", 7, "Int", 2, "Int")
'''),
    ("dll_SetLastError_A_LastError", r'''
DllCall("kernel32\SetLastError", "UInt", 12345)
e1 := A_LastError
DllCall("kernel32\SetLastError", "UInt", 0)
e2 := A_LastError
return e1 . "|" . e2
'''),
    ("dll_GetTickCount64_sanity", r'''
t := DllCall("kernel32\GetTickCount64", "Int64")
return (t > 0)
'''),
    ("dll_output_ptr_param", r'''
out := 0
DllCall("kernel32\QueryPerformanceFrequency", "Int64*", &out)
return (out > 0)
'''),
    ("dll_str_astr_roundtrip", r'''
buf := Buffer(32, 0)
DllCall("kernel32\lstrcpyA", "Ptr", buf.Ptr, "AStr", "abc123", "Ptr")
return StrGet(buf, "CP0") . "|" . DllCall("kernel32\lstrlenA", "Ptr", buf.Ptr, "Int")
'''),
    ("dll_cdecl_sprintf", r'''
buf := Buffer(64, 0)
DllCall("msvcrt\sprintf", "Ptr", buf.Ptr, "AStr", "%s:%d", "AStr", "hi", "Int", 42, "CDecl Int")
return StrGet(buf, "CP0")
'''),
    ("callback_qsort_integers", r'''
cmp(a, b) {
    va := NumGet(a, 0, "Int")
    vb := NumGet(b, 0, "Int")
    return (va > vb) - (va < vb)
}
arr := Buffer(16, 0)
NumPut("Int", 40, "Int", 10, "Int", 30, "Int", 20, arr)
cb := CallbackCreate(cmp, "CDecl F", 2)
DllCall("msvcrt\qsort", "Ptr", arr.Ptr, "UPtr", 4, "UPtr", 4, "Ptr", cb, "CDecl")
CallbackFree(cb)
return NumGet(arr, 0, "Int") . "," . NumGet(arr, 4, "Int") . "," . NumGet(arr, 8, "Int") . "," . NumGet(arr, 12, "Int")
'''),
    ("callback_EnumWindows_count", r'''
enum_fn(hwnd, lp) {
    global cnt
    cnt += 1
    return cnt < 5
}
''', r'''
global cnt := 0
cb := CallbackCreate(enum_fn, "Fast", 2)
DllCall("user32\EnumWindows", "Ptr", cb, "Ptr", 0)
CallbackFree(cb)
return cnt
'''),
    ("com_Scripting_Dictionary", r'''
d := ComObject("Scripting.Dictionary")
d.Add("k1", "v1")
d.Add("k2", 42)
ex1 := d.Exists("k1")
ex0 := d.Exists("missing")
v1 := d.Item["k1"]
v2 := d.Item["k2"]
c1 := d.Count
d.Remove("k1")
c2 := d.Count
return ex1 . "|" . ex0 . "|" . v1 . "|" . v2 . "|" . c1 . "|" . c2 . "|" . ComObjType(d)
'''),
    ("com_WScript_Shell_env", r'''
sh := ComObject("WScript.Shell")
exp := sh.ExpandEnvironmentStrings("%SystemRoot%")
return (InStr(exp, ":") > 0) . "|" . (ComObjType(sh, "Name") != "")
'''),
    ("com_ComValue_roundtrip", r'''
cv := ComValue(3, 12345) ; VT_I4 = 3
return ComObjType(cv) . "|" . ComObjValue(cv)
'''),
]

V21_PROBES = [
    ("struct_v21_size_numget", r'''
class Point {
    x : Int32
    y : Int32
}
''', r'''
pt := Point()
pt.x := 111
pt.y := -222
sz := ObjGetDataSize(pt)
ptr := ObjGetDataPtr(pt)
rx := NumGet(ptr, 0, "Int")
ry := NumGet(ptr, 4, "Int")
NumPut("Int", 333, ptr, 0)
return sz . "|" . rx . "|" . ry . "|" . pt.x . "|" . pt.y
'''),
    ("struct_v21_nested_alignment", r'''
class Inner {
    a : UInt8
    b : Int64
}
''', r'''
s := Inner()
s.a := 7
s.b := 9876543210
sz := ObjGetDataSize(s)
return sz . "|" . s.a . "|" . s.b
'''),
]


def wrap_probe(req_ver, top_defs, body, out_path):
    indented = "\n".join("    " + ln for ln in body.strip().splitlines())
    out_esc = out_path.replace('"', '`"')
    return f"""#Requires AutoHotkey {req_ver}
_Out := "{out_esc}"
_Write(s) {{
    try FileDelete(_Out)
    FileAppend(s, _Out, "UTF-8")
}}
{top_defs.strip()}
_Probe() {{
{indented}
}}
try {{
    r := _Probe()
    _Write("OK|" . Type(r) . "|" . String(r))
}} catch as e {{
    _Write("ERR|" . Type(e) . "|" . e.What . "|" . e.Message)
}}
ExitApp(0)
"""


def _to_win_path(path: str) -> str:
    if sys.platform != "win32" and os.name == "posix":
        return subprocess.check_output(["wslpath", "-w", path], text=True).strip()
    return path


def run_probe(exe, flags, req_ver, top_defs, body):
    with tempfile.TemporaryDirectory(prefix="ahk_ffi_", ignore_cleanup_errors=True) as d:
        sp = os.path.join(d, "p.ahk")
        op = os.path.join(d, "o.txt")
        win_sp = _to_win_path(sp)
        win_op = _to_win_path(op)
        with open(sp, "w", encoding="utf-8") as f:
            f.write(wrap_probe(req_ver, top_defs, body, win_op))
        try:
            proc = subprocess.run([exe, *flags, win_sp], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=8)
        except subprocess.TimeoutExpired:
            return ("TIMEOUT", "")
        if os.path.exists(op):
            with open(op, "r", encoding="utf-8-sig", errors="replace") as f:
                return ("RUN", f.read().strip())
        err = (proc.stderr or proc.stdout).decode("utf-8", errors="replace").strip()
        return (f"FAIL({proc.returncode})", err.splitlines()[0] if err else "")


def main():
    mismatches = 0
    total = 0

    for label, req, vanilla_exe, dialect_flag, probes in [
        ("v2.0", "v2.0", VANILLA_V20, [], V20_PROBES),
        ("v2.1", ">=2.1-alpha.40", VANILLA_V21, ["--dialect=v2.1"], V21_PROBES),
    ]:
        print(f"=== FFI/COM/Struct probes ({label}) ===")
        for entry in probes:
            if len(entry) == 2:
                pid, body = entry
                top_defs = ""
            else:
                pid, top_defs, body = entry
            total += 1
            v = run_probe(vanilla_exe, ["/ErrorStdOut=UTF-8"], req, top_defs, body)
            r = run_probe(RUST_AHK, ["--auto-ok", *dialect_flag], req, top_defs, body)
            if v == r:
                print(f"  PASS  {pid}: {r[1]}")
            else:
                mismatches += 1
                print(f"  MISMATCH {pid}:")
                print(f"    vanilla: {v}")
                print(f"    rust   : {r}")
    print(f"\nFFI/COM summary: {total - mismatches}/{total} passed, {mismatches} mismatch(es)")
    return 1 if mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
