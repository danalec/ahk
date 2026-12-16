#!/usr/bin/env python3
"""The keyboard state of the X server, read without the tree in the way.

The keymap is the bitmap of the keycodes that the server says are down:
the bit of the keycode is in the byte of it (the keycode 8 is the bit 0 of
the byte 1). This prints the raw bitmap and the keycodes of a few keys, so
the answer of the tree can be checked against the server itself.

    python scripts/probe-x-keymap.py :0
"""

import ctypes
import sys

lib = ctypes.CDLL("libX11.so.6")
lib.XOpenDisplay.restype = ctypes.c_void_p
lib.XOpenDisplay.argtypes = [ctypes.c_char_p]
lib.XStringToKeysym.restype = ctypes.c_ulong
lib.XStringToKeysym.argtypes = [ctypes.c_char_p]
lib.XKeysymToKeycode.restype = ctypes.c_ubyte
lib.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
lib.XQueryKeymap.restype = ctypes.c_int
lib.XQueryKeymap.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ubyte)]

display = sys.argv[1] if len(sys.argv) > 1 else ":0"
handle = lib.XOpenDisplay(display.encode())
if not handle:
    print("no X server at", display)
    sys.exit(1)

bitmap = (ctypes.c_ubyte * 32)()
lib.XQueryKeymap(handle, bitmap)
raw = bytes(bitmap)
print("keymap:", raw.hex())

for name in [b"a", b"z", b"space", b"F1", b"F13", b"Control_L", b"Shift_L"]:
    sym = lib.XStringToKeysym(name)
    code = lib.XKeysymToKeycode(handle, sym) if sym else 0
    down = bool(code and raw[code // 8] & (1 << (code % 8)))
    print("%-10s keysym=%-6d keycode=%-4d down=%s" % (name.decode(), sym, code, down))
