#Requires AutoHotkey v1.1
; A_ScriptHwnd of the v1 is a pure number in hexadecimal: it is hex by default
; and stays hex even under SetFormat, Integer, D, yet it is still a number.
; The checks are deterministic (the handle value itself changes per run).
h := A_ScriptHwnd
if (SubStr(h, 1, 2) = "0x")
  FileAppend, default_hex=yes, *
else
  FileAppend, default_hex=no, *
SetFormat, Integer, D
if (SubStr(h, 1, 2) = "0x")
  FileAppend, hex_under_D=yes, *
else
  FileAppend, hex_under_D=no, *
if h is number
  FileAppend, isnum=yes, *
else
  FileAppend, isnum=no, *
ExitApp
