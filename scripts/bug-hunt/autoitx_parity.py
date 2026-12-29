#!/usr/bin/env python3
"""Differential parity harness comparing Rust `autoitx_dll.dll` against official `AutoItX3_x64.dll`.

Runs purely on Windows Python (`python.exe`). When launched from WSL, it
re-executes itself via `python.exe` automatically.
"""

from __future__ import annotations

import ctypes
import json
import os
import subprocess
import sys
from pathlib import Path


class POINT(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int32), ("y", ctypes.c_int32)]


class RECT(ctypes.Structure):
    _fields_ = [
        ("left", ctypes.c_int32),
        ("top", ctypes.c_int32),
        ("right", ctypes.c_int32),
        ("bottom", ctypes.c_int32),
    ]


def to_win_path(p: str) -> str:
    if os.name == "nt":
        return p
    proc = subprocess.run(["wslpath", "-w", p], capture_output=True, text=True, check=True)
    return proc.stdout.strip()


def bind(dll: ctypes.WinDLL) -> None:
    wstr = ctypes.c_wchar_p
    i32 = ctypes.c_int32
    u32 = ctypes.c_uint32
    ptr = ctypes.c_void_p

    sigs = {
        "AU3_Init": ([], None),
        "AU3_error": ([], i32),
        "AU3_AutoItSetOption": ([wstr, i32], i32),
        "AU3_Opt": ([wstr, i32], i32),
        "AU3_IsAdmin": ([], i32),
        "AU3_Sleep": ([i32], None),
        "AU3_WinExists": ([wstr, wstr], i32),
        "AU3_WinActive": ([wstr, wstr], i32),
        "AU3_WinGetState": ([wstr, wstr], i32),
        "AU3_WinGetProcess": ([wstr, wstr], u32),
        "AU3_WinGetTitle": ([wstr, wstr, wstr, i32], None),
        "AU3_WinGetText": ([wstr, wstr, wstr, i32], None),
        "AU3_WinGetClassList": ([wstr, wstr, wstr, i32], None),
        "AU3_WinGetHandle": ([wstr, wstr], ptr),
        "AU3_WinGetHandleAsText": ([wstr, wstr, wstr, i32], None),
        "AU3_WinGetPos": ([wstr, wstr, ctypes.POINTER(RECT)], i32),
        "AU3_WinGetClientSize": ([wstr, wstr, ctypes.POINTER(RECT)], i32),
        "AU3_WinGetCaretPos": ([ctypes.POINTER(POINT)], i32),
        "AU3_WinClose": ([wstr, wstr], i32),
        "AU3_WinKill": ([wstr, wstr], i32),
        "AU3_WinActivate": ([wstr, wstr], i32),
        "AU3_WinWait": ([wstr, wstr, i32], i32),
        "AU3_WinWaitActive": ([wstr, wstr, i32], i32),
        "AU3_WinWaitClose": ([wstr, wstr, i32], i32),
        "AU3_WinWaitNotActive": ([wstr, wstr, i32], i32),
        "AU3_ProcessExists": ([wstr], u32),
        "AU3_ProcessClose": ([wstr], i32),
        "AU3_ProcessWait": ([wstr, i32], i32),
        "AU3_ProcessWaitClose": ([wstr, i32], i32),
        "AU3_MouseGetPos": ([ctypes.POINTER(POINT)], None),
        "AU3_MouseGetCursor": ([], i32),
        "AU3_PixelGetColor": ([i32, i32], u32),
        "AU3_PixelChecksum": ([ctypes.POINTER(RECT), i32], u32),
        "AU3_PixelSearch": ([ctypes.POINTER(RECT), i32, i32, i32, ctypes.POINTER(POINT)], None),
        "AU3_ClipGet": ([wstr, i32], None),
        "AU3_DriveMapGet": ([wstr, wstr, i32], None),
        "AU3_StatusbarGetText": ([wstr, wstr, i32, wstr, i32], i32),
        "AU3_ControlGetText": ([wstr, wstr, wstr, wstr, i32], None),
        "AU3_ControlGetFocus": ([wstr, wstr, wstr, i32], None),
        "AU3_ControlGetHandle": ([ptr, wstr], ptr),
        "AU3_ControlGetPos": ([wstr, wstr, wstr, ctypes.POINTER(RECT)], i32),
    }
    for name, (argtypes, restype) in sigs.items():
        if hasattr(dll, name):
            fn = getattr(dll, name)
            fn.argtypes = argtypes
            fn.restype = restype


def probe_dll(dll_path: str) -> dict[str, object]:
    dll = ctypes.WinDLL(dll_path)
    bind(dll)
    out: dict[str, object] = {}

    dll.AU3_Init()
    out["error_after_init"] = dll.AU3_error()
    out["is_admin"] = dll.AU3_IsAdmin()

    # Opt roundtrip across integer options
    opt_defaults = {}
    for opt in [
        "CaretCoordMode",
        "MouseClickDelay",
        "MouseClickDownDelay",
        "MouseClickDragDelay",
        "MouseCoordMode",
        "PixelCoordMode",
        "SendAttachMode",
        "SendCapslockMode",
        "SendKeyDelay",
        "SendKeyDownDelay",
        "WinDetectHiddenText",
        "WinSearchChildren",
        "WinTextMatchMode",
        "WinTitleMatchMode",
        "WinWaitDelay",
    ]:
        prev = dll.AU3_Opt(opt, 2)
        got2 = dll.AU3_Opt(opt, -1)
        got_neg = dll.AU3_Opt(opt, prev)
        opt_defaults[opt] = {"default": prev, "after_2": got2, "after_neg1": got_neg}
    out["opts"] = opt_defaults

    # Non-existent window queries
    missing = "__AHK_AUTOITX_DEFINITELY_MISSING_WINDOW_98765__"
    out["win_exists_missing"] = dll.AU3_WinExists(missing, "")
    out["win_active_missing"] = dll.AU3_WinActive(missing, "")
    out["win_state_missing"] = dll.AU3_WinGetState(missing, "")
    out["win_proc_missing"] = dll.AU3_WinGetProcess(missing, "")
    out["win_handle_missing"] = int(dll.AU3_WinGetHandle(missing, "") or 0)
    out["win_close_missing"] = dll.AU3_WinClose(missing, "")
    out["win_kill_missing"] = dll.AU3_WinKill(missing, "")
    out["win_activate_missing"] = dll.AU3_WinActivate(missing, "")
    out["win_exists_null"] = dll.AU3_WinExists(None, None)

    buf = ctypes.create_unicode_buffer(256)
    dll.AU3_WinGetTitle(missing, "", buf, 256)
    out["win_title_missing"] = buf.value
    dll.AU3_WinGetText(missing, "", buf, 256)
    out["win_text_missing"] = buf.value
    dll.AU3_WinGetClassList(missing, "", buf, 256)
    out["win_classlist_missing"] = buf.value
    dll.AU3_WinGetHandleAsText(missing, "", buf, 256)
    out["win_handle_text_missing"] = buf.value
    out["win_handle_text_err"] = dll.AU3_error()

    rc = RECT(-1, -1, -1, -1)
    r_pos = dll.AU3_WinGetPos(missing, "", ctypes.byref(rc))
    out["win_pos_missing"] = {"ret": r_pos, "err": dll.AU3_error(), "rect": [rc.left, rc.top, rc.right, rc.bottom]}

    rc2 = RECT(-1, -1, -1, -1)
    r_cs = dll.AU3_WinGetClientSize(missing, "", ctypes.byref(rc2))
    out["win_client_missing"] = {"ret": r_cs, "err": dll.AU3_error(), "rect": [rc2.left, rc2.top, rc2.right, rc2.bottom]}

    # Caret position
    pt = POINT(-99, -99)
    r_caret = dll.AU3_WinGetCaretPos(ctypes.byref(pt))
    out["win_caret"] = {"ret": r_caret, "err": dll.AU3_error(), "pt": [pt.x, pt.y]}

    # Process queries
    out["proc_exists_missing"] = dll.AU3_ProcessExists("__no_such_proc_xyz__.exe")
    out["proc_exists_self"] = 1 if dll.AU3_ProcessExists("python.exe") > 0 else 0
    out["proc_close_missing"] = dll.AU3_ProcessClose("__no_such_proc_xyz__.exe")

    # Control / Statusbar / DriveMap on missing target
    out["sb_missing"] = {"ret": dll.AU3_StatusbarGetText(missing, "", 1, buf, 256), "text": buf.value, "err": dll.AU3_error()}
    dll.AU3_ControlGetText(missing, "", "Edit1", buf, 256)
    out["ctrl_text_missing"] = {"text": buf.value, "err": dll.AU3_error()}
    dll.AU3_ControlGetFocus(missing, "", buf, 256)
    out["ctrl_focus_missing"] = {"text": buf.value, "err": dll.AU3_error()}
    out["ctrl_handle_null"] = int(dll.AU3_ControlGetHandle(None, "Button1") or 0)
    rc3 = RECT(-1, -1, -1, -1)
    out["ctrl_pos_missing"] = {"ret": dll.AU3_ControlGetPos(missing, "", "Edit1", ctypes.byref(rc3)), "err": dll.AU3_error()}
    dll.AU3_DriveMapGet("Z:", buf, 256)
    out["drivemap_missing"] = {"text": buf.value, "err": dll.AU3_error()}

    # Buffer truncation check on missing / empty and small buffer
    tiny = ctypes.create_unicode_buffer("XXXX")
    dll.AU3_WinGetTitle(missing, "", tiny, 1)
    out["trunc_buf1"] = tiny.value
    small = ctypes.create_unicode_buffer("XXXXXXXX")
    dll.AU3_WinGetHandleAsText(missing, "", small, 6)
    out["trunc_handle6"] = small.value

    # Mouse / Pixel read-only probes
    mp = POINT(-1, -1)
    dll.AU3_MouseGetPos(ctypes.byref(mp))
    out["mouse_pos_valid"] = 1 if (mp.x >= -10000 and mp.y >= -10000) else 0
    out["mouse_cursor_valid"] = 1 if isinstance(dll.AU3_MouseGetCursor(), int) else 0
    px = dll.AU3_PixelGetColor(0, 0)
    out["pixel_ok"] = 1 if px <= 0xFFFFFF else 0
    out["pixel_err"] = dll.AU3_error()
    out["pixel_oob"] = {"val": int(dll.AU3_PixelGetColor(-99999, -99999)), "err": dll.AU3_error()}

    # Sleep smoke
    dll.AU3_Sleep(10)
    out["sleep_ok"] = 1
    return out


def compare(official: dict[str, object], rust: dict[str, object]) -> list[str]:
    diffs: list[str] = []
    keys = sorted(set(official) | set(rust))
    for k in keys:
        ov = official.get(k)
        rv = rust.get(k)
        if k == "win_caret":
            # Compare return code & error; coordinates depend on active desktop focus.
            if (ov or {}).get("ret") != (rv or {}).get("ret") or (ov or {}).get("err") != (rv or {}).get("err"):
                diffs.append(f"{k}: official={ov} rust={rv}")
        elif k == "win_exists_null":
            if ov != rv:
                diffs.append(f"{k}: official={ov} rust={rv}")
        elif k == "opts":
            for ok in sorted(set(ov or {}) | set(rv or {})):
                if (ov or {}).get(ok) != (rv or {}).get(ok):
                    diffs.append(f"opts.{ok}: official={(ov or {}).get(ok)} rust={(rv or {}).get(ok)}")
        elif ov != rv:
            diffs.append(f"{k}: official={ov!r} rust={rv!r}")
    return diffs


def main() -> int:
    if os.name != "nt":
        script = to_win_path(str(Path(__file__).resolve()))
        proc = subprocess.run(["python.exe", script, *sys.argv[1:]], stdin=subprocess.DEVNULL, check=False)
        return proc.returncode

    if len(sys.argv) >= 2 and sys.argv[1] == "--probe":
        print(json.dumps(probe_dll(sys.argv[2])))
        return 0

    repo = Path(__file__).resolve().parents[2]
    rust_dll = str(repo / "target" / "release" / "autoitx_dll.dll")
    official_dll = r"C:\Program Files (x86)\AutoIt3\AutoItX\AutoItX3_x64.dll"
    if len(sys.argv) >= 3:
        rust_dll = sys.argv[1]
        official_dll = sys.argv[2]

    if not Path(official_dll).is_file():
        print(f"SKIP: official AutoItX DLL not found at {official_dll}", file=sys.stderr)
        return 0
    if not Path(rust_dll).is_file():
        print(f"ERROR: rust autoitx_dll not found at {rust_dll}", file=sys.stderr)
        return 1

    # Probe each DLL in its own process to avoid symbol/state interference.
    p_off = subprocess.run([sys.executable, __file__, "--probe", official_dll], capture_output=True, text=True, check=True)
    p_rst = subprocess.run([sys.executable, __file__, "--probe", rust_dll], capture_output=True, text=True, check=True)
    off = json.loads(p_off.stdout)
    rst = json.loads(p_rst.stdout)
    diffs = compare(off, rst)
    print(f"Checked {len(off)} probe groups ({len(off.get('opts', {}))} options) against AutoItX3_x64.dll")
    for d in diffs:
        print(f"  DIFF: {d}")
    print(f"autoitx_parity: {len(diffs)} divergence(s)")
    return 1 if diffs else 0


if __name__ == "__main__":
    raise SystemExit(main())
