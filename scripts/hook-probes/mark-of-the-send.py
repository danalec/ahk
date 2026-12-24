# SPDX-License-Identifier: AGPL-3.0-only
"""Read the events a script injects when it answers a key: the mark of them,
and the time between them.

    python scripts/hook-probes/mark-of-the-send.py <official|tree> [word ...]

The runner is the one of `hook-probe.py` (`--own-window` is always on: the
keys go only to the window of the probe `hs-send.ahk`). A hook of the
keyboard of this Python -- `WH_KEYBOARD_LL`, the way the official and the
tree watch the keys -- writes one line per event of the run:

    the time since the first key, in milliseconds
    what the event is: a key going down or up, the key, and whether it is
    artificial (`injected`)
    the mark of it (`dwExtraInfo`): the keys that the runner pushes carry
    none, and the ones that the official and the tree send carry the level
    of the send

A script does not see the events that carry the mark of its own level: the
mark is what keeps a hotstring from firing on the keys of its own
replacement. The mark of the level zero of the v2.0.33 is `0xffc3d44d`
(`keyboard_mouse.h` of the reference: `KEY_IGNORE_ALL_EXCEPT_MODIFIER`).

The last block says, in milliseconds, the time from the key that fired the
hotstring to the first key the script sent, and the time from that one to
the last.
"""

import ctypes
import importlib.util
import pathlib
import sys
import threading
import time

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("hook_probe", HERE / "hook-probe.py")
hook_probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hook_probe)

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32
user32.SetWindowsHookExW.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]
user32.SetWindowsHookExW.restype = ctypes.c_void_p
user32.UnhookWindowsHookEx.argtypes = [ctypes.c_void_p]
user32.CallNextHookEx.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_size_t, ctypes.c_ssize_t]
user32.CallNextHookEx.restype = ctypes.c_ssize_t
user32.GetMessageW.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint, ctypes.c_uint]
user32.PostThreadMessageW.argtypes = [ctypes.c_ulong, ctypes.c_uint, ctypes.c_size_t, ctypes.c_ssize_t]
kernel32.GetModuleHandleW.argtypes = [ctypes.c_wchar_p]
kernel32.GetModuleHandleW.restype = ctypes.c_void_p
kernel32.GetCurrentThreadId.restype = ctypes.c_ulong

WH_KEYBOARD_LL = 13
WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP = 0x100, 0x101, 0x104, 0x105
LLKHF_INJECTED = 0x10
THE_PROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, ctypes.c_int, ctypes.c_size_t, ctypes.c_ssize_t)


class KBDLLHOOKSTRUCT(ctypes.Structure):
    _fields_ = [
        ("vkCode", ctypes.c_ulong),
        ("scanCode", ctypes.c_ulong),
        ("flags", ctypes.c_ulong),
        ("time", ctypes.c_ulong),
        ("dwExtraInfo", ctypes.c_size_t),
    ]


class MSG(ctypes.Structure):
    _fields_ = [
        ("hwnd", ctypes.c_void_p),
        ("message", ctypes.c_uint),
        ("wParam", ctypes.c_size_t),
        ("lParam", ctypes.c_ssize_t),
        ("time", ctypes.c_ulong),
        ("pt_x", ctypes.c_long),
        ("pt_y", ctypes.c_long),
    ]


class TheReader:
    """The hook and the lines it writes."""

    def __init__(self):
        self.events = []
        self.started = None
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.ready = threading.Event()

    def run(self):
        thread_id = kernel32.GetCurrentThreadId()
        # The procedure is kept in a field: the hook calls it, and it must
        # not be collected while the hook is there.
        def procedure(code, wparam, lparam):
            if code == 0:
                structure = ctypes.cast(lparam, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
                if wparam in (WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP):
                    now = time.perf_counter()
                    if self.started is None:
                        self.started = now
                    self.events.append(
                        (
                            int((now - self.started) * 1000),
                            "down" if wparam in (WM_KEYDOWN, WM_SYSKEYDOWN) else "up",
                            structure.vkCode,
                            bool(structure.flags & LLKHF_INJECTED),
                            structure.dwExtraInfo,
                        )
                    )
            return user32.CallNextHookEx(None, code, wparam, lparam)

        self.procedure = THE_PROC(procedure)
        self.hook = user32.SetWindowsHookExW(WH_KEYBOARD_LL, self.procedure, kernel32.GetModuleHandleW(None), 0)
        self.thread_id = thread_id
        self.ready.set()
        message = MSG()
        while user32.GetMessageW(ctypes.byref(message), None, 0, 0) > 0:
            pass
        if self.hook:
            user32.UnhookWindowsHookEx(self.hook)

    def stop(self):
        user32.PostThreadMessageW(self.thread_id, 0x12, 0, 0)
        self.thread.join(timeout=3)


def main():
    engine = sys.argv[1]
    words = sys.argv[2:] or [" btw "]
    reader = TheReader()
    reader.thread.start()
    reader.ready.wait(3)
    time.sleep(0.2)
    try:
        hook_probe.main_with([str(HERE / "hs-send.ahk"), engine, "--own-window", "--after", "1.5", *words])
    finally:
        reader.stop()
    events = reader.events
    print("--- the events:")
    for number, (at, way, vk, injected, mark) in enumerate(events):
        print(f"    {at:6d} ms  {way:<4} vk {vk:#06x}  {'injected' if injected else 'physical'}  mark {mark:#x}")
    # The key that fired the hotstring is the last one the runner pushed
    # before the first key that came with a mark.
    first_answer = next((i for i, event in enumerate(events) if event[4] != 0), None)
    if first_answer is None or first_answer == 0:
        print("    the script sent no key with a mark")
        return
    pushed = [i for i in range(first_answer) if events[i][1] == "down" and events[i][4] == 0]
    sent = events[first_answer:]
    downs = [event for event in sent if event[1] == "down"]
    print("--- the answer:")
    if pushed:
        print(f"    from the last key pushed to the first key the script sent: {sent[0][0] - events[pushed[-1]][0]} ms")
    print(f"    keys the script sent: {len(downs)} down; from the first to the last event: {sent[-1][0] - sent[0][0]} ms")
    gaps = [b[0] - a[0] for a, b in zip(downs, downs[1:])]
    if gaps:
        print(f"    between two keys the script sent: the least {min(gaps)} ms, the most {max(gaps)} ms")


if __name__ == "__main__":
    main()
