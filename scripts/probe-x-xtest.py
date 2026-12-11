#!/usr/bin/env python3
"""Does an XTEST key press change the keymap of the X server?

The keymap is the bitmap of the keycodes that the server says are down.
This presses F1 with XTEST and reads the bitmap before and after, so the
answer comes from the server and not from the tree.

    python scripts/probe-x-xtest.py :0

Measured on the box (pod158c, the Xwayland of the session): the keymap does
not move. The keys that XTEST presses are the ones of the client that has
the focus, and the state of the server does not carry them.
"""

import ctypes
import sys

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")

x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XStringToKeysym.restype = ctypes.c_ulong
x11.XStringToKeysym.argtypes = [ctypes.c_char_p]
x11.XKeysymToKeycode.restype = ctypes.c_ubyte
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XQueryKeymap.restype = ctypes.c_int
x11.XQueryKeymap.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ubyte)]
x11.XFlush.argtypes = [ctypes.c_void_p]
xtst.XTestFakeKeyEvent.restype = ctypes.c_int
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]

display = sys.argv[1] if len(sys.argv) > 1 else ":0"
handle = x11.XOpenDisplay(display.encode())
if not handle:
    print("no X server at", display)
    sys.exit(1)


def keymap():
    bitmap = (ctypes.c_ubyte * 32)()
    x11.XQueryKeymap(handle, bitmap)
    return bytes(bitmap)


def is_down(raw, code):
    return bool(raw[code // 8] & (1 << (code % 8)))


for name in (b"F1", b"a"):
    code = x11.XKeysymToKeycode(handle, x11.XStringToKeysym(name))
    before = keymap()
    sent = xtst.XTestFakeKeyEvent(handle, code, 1, 0)
    x11.XFlush(handle)
    during = keymap()
    xtst.XTestFakeKeyEvent(handle, code, 0, 0)
    x11.XFlush(handle)
    after = keymap()
    print(
        "%-4s keycode=%-4d sent=%s before=%s during=%s after=%s"
        % (
            name.decode(),
            code,
            sent,
            is_down(before, code),
            is_down(during, code),
            is_down(after, code),
        )
    )
