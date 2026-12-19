#!/usr/bin/env python3
"""Read what the refusal dialog of a script of the v1 says.

WHY the launcher alone is not enough: `h5-threads-probes/launcher.py` records
the children of a window once, the moment the window is first seen -- and the
dialog of an error is made before its text is put in it. A probe whose failure
comes late (an `#Include` of a file that is not there) then answers with a
dialog that holds no text. This script makes a desktop of its own the same way
the launcher does, starts the binary on it, polls the child controls of the
dialog while the box is up, and then answers that box with `WM_COMMAND` so the
process ends by itself. Nothing of the probe touches the interactive desktop.

    python scripts/v1-refusal-order-probes/read-the-dialog.py \
        --exe <exe> --script <ahk> --report <json>

The report is JSON: the process id, the class and title of the box, the text of
its child controls, and the time from the start to the box and to the text.
"""

import argparse
import ctypes
import json
import sys
import time
from ctypes import wintypes

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

user32.CreateDesktopW.restype = wintypes.HANDLE
user32.CreateDesktopW.argtypes = [
    wintypes.LPCWSTR,
    wintypes.LPCWSTR,
    ctypes.c_void_p,
    wintypes.DWORD,
    wintypes.DWORD,
    ctypes.c_void_p,
]
user32.CloseDesktop.argtypes = [wintypes.HANDLE]
user32.EnumDesktopWindows.argtypes = [wintypes.HANDLE, WNDENUMPROC, wintypes.LPARAM]
user32.EnumChildWindows.argtypes = [wintypes.HWND, WNDENUMPROC, wintypes.LPARAM]
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowTextLengthW.argtypes = [wintypes.HWND]
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetDlgItem.restype = wintypes.HWND
user32.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.WaitForInputIdle.argtypes = [wintypes.HANDLE, wintypes.DWORD]

kernel32.OpenProcess.restype = wintypes.HANDLE
kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
kernel32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
kernel32.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]

WM_COMMAND = 0x0111
WM_CLOSE = 0x0010
BUTTON_IDS = (1, 2, 6, 7)  # IDOK, IDCANCEL, IDYES, IDNO
POLL_MS = 5
DEADLINE_MS = 15000


class STARTUPINFOW(ctypes.Structure):
    _fields_ = [
        ("cb", wintypes.DWORD),
        ("lpReserved", wintypes.LPWSTR),
        ("lpDesktop", wintypes.LPWSTR),
        ("lpTitle", wintypes.LPWSTR),
        ("dwX", wintypes.DWORD),
        ("dwY", wintypes.DWORD),
        ("dwXSize", wintypes.DWORD),
        ("dwYSize", wintypes.DWORD),
        ("dwXCountChars", wintypes.DWORD),
        ("dwYCountChars", wintypes.DWORD),
        ("dwFillAttribute", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("wShowWindow", wintypes.WORD),
        ("cbReserved2", wintypes.WORD),
        ("lpReserved2", ctypes.c_void_p),
        ("hStdInput", wintypes.HANDLE),
        ("hStdOutput", wintypes.HANDLE),
        ("hStdError", wintypes.HANDLE),
    ]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [
        ("hProcess", wintypes.HANDLE),
        ("hThread", wintypes.HANDLE),
        ("dwProcessId", wintypes.DWORD),
        ("dwThreadId", wintypes.DWORD),
    ]


def the_text_of(hwnd):
    length = user32.GetWindowTextLengthW(hwnd)
    if length <= 0:
        return ""
    buffer = ctypes.create_unicode_buffer(length + 1)
    user32.GetWindowTextW(hwnd, buffer, length + 1)
    return buffer.value


def the_class_of(hwnd):
    buffer = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buffer, 256)
    return buffer.value


def the_windows_of(desktop):
    found = []

    def visit(hwnd, _):
        found.append(hwnd)
        return True

    user32.EnumDesktopWindows(desktop, WNDENUMPROC(visit), 0)
    return found


def the_children_of(hwnd):
    texts = []

    def visit(child, _):
        text = the_text_of(child)
        if text:
            texts.append(text)
        return True

    user32.EnumChildWindows(hwnd, WNDENUMPROC(visit), 0)
    return texts


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    parser.add_argument("--script", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--timeout-ms", type=int, default=DEADLINE_MS)
    args = parser.parse_args()

    name = f"ahk-v1-refusal-{ctypes.windll.kernel32.GetCurrentProcessId()}-{int(time.time()*1000)%100000}"
    desktop = user32.CreateDesktopW(name, None, None, 0, 0x01FF, None)
    if not desktop:
        print(json.dumps({"error": f"CreateDesktopW failed: {ctypes.get_last_error()}"}))
        return 3

    startup = STARTUPINFOW()
    startup.cb = ctypes.sizeof(STARTUPINFOW)
    startup.lpDesktop = name
    information = PROCESS_INFORMATION()
    command = f'"{args.exe}" "{args.script}"'
    if not kernel32.CreateProcessW(
        None,
        ctypes.create_unicode_buffer(command),
        None,
        None,
        False,
        0x08000000,  # CREATE_NO_WINDOW
        None,
        None,
        ctypes.byref(startup),
        ctypes.byref(information),
    ):
        user32.CloseDesktop(desktop)
        print(json.dumps({"error": f"CreateProcessW failed: {ctypes.get_last_error()}"}))
        return 4

    pid = int(information.dwProcessId)
    started = time.perf_counter()
    report = {"pid": pid, "desktop": name, "box": None, "exited": False}
    box = None
    try:
        while (time.perf_counter() - started) * 1000.0 < args.timeout_ms:
            if box is None:
                for hwnd in the_windows_of(desktop):
                    if the_class_of(hwnd) == "#32770":
                        box = hwnd
                        report["box"] = {
                            "title": the_text_of(hwnd),
                            "at_ms": round((time.perf_counter() - started) * 1000.0, 1),
                        }
                        break
            if box is not None:
                # The controls of the dialog are made one at a time, the
                # buttons before the message of it, so a window whose children
                # hold the "OK" alone has no message yet: the box is up when a
                # child names the error or the line of it.
                children = the_children_of(box)
                if any(
                    "Error" in text or "Line Text" in text or "cannot" in text
                    for text in children
                ):
                    report["children"] = children
                    report["text_at_ms"] = round((time.perf_counter() - started) * 1000.0, 1)
                    break
            time.sleep(POLL_MS / 1000.0)

        # The box is answered, so the process ends by itself; the process is
        # killed only when no box came.
        if box is not None:
            for identifier in BUTTON_IDS:
                if user32.GetDlgItem(box, identifier):
                    user32.PostMessageW(box, WM_COMMAND, identifier, 0)
                    break
            else:
                user32.PostMessageW(box, WM_CLOSE, 0, 0)
        handle = kernel32.OpenProcess(0x00100000 | 0x00001000, False, pid)  # SYNCHRONIZE | QUERY
        if handle:
            code = kernel32.WaitForSingleObject(handle, 5000)
            exit_code = wintypes.DWORD(0)
            kernel32.GetExitCodeProcess(handle, ctypes.byref(exit_code))
            report["exited"] = code == 0
            report["exit_code"] = int(exit_code.value) if code == 0 else None
            kernel32.CloseHandle(handle)
        if not report["exited"]:
            killer = kernel32.OpenProcess(0x0001, False, pid)
            if killer:
                kernel32.TerminateProcess(killer, 1)
                kernel32.CloseHandle(killer)
            report["killed"] = True
    finally:
        kernel32.CloseHandle(information.hThread)
        kernel32.CloseHandle(information.hProcess)
        user32.CloseDesktop(desktop)

    with open(args.report, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, ensure_ascii=False)
    print(json.dumps(report, ensure_ascii=False))
    return 0 if report.get("children") else 1


if __name__ == "__main__":
    sys.exit(main())
