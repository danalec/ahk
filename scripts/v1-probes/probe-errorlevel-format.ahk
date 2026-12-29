; ErrorLevel of the v1 and SetFormat: the command that writes a number
; into the ErrorLevel freezes its text with the format of the moment of
; the write, while the flag of a command is the literal text "0"/"1"/"2"
; and does not follow the format.
;
; Measured on the binary of v1.1.37.02, every command under `SetFormat,
; Integer, H`, the ErrorLevel captured after the format goes back to "D":
; - Numbers: `RunWait, ... exit 3` -> 0x3; `Process, Exist, 99999999` ->
;   0x0; `StringReplace, ..., All UseErrorLevel` -> 0x3; `FileCopy`,
;   `FileMove`, `FileSetAttrib`, `FileSetTime` -> 0x0; the script write
;   `ErrorLevel := 7` -> 0x7.
; - Literal flags: `FileRead` failure -> 1; `FileRead` success -> 0;
;   `FileDelete` failure -> 1; `RegRead` failure -> 1; `EnvSet` failure
;   -> 1; `DllCall` success -> 0;
;   `WinWait` timeout -> 1; `ImageSearch` failure -> 2; `PixelSearch`
;   failure -> 1.
; - Not touched: `WinSet, AlwaysOnTop` of a missing window and
;   `StringLen` leave the ErrorLevel at the value it had ("M").
;
; The answer of this probe is `probe-errorlevel-format.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_ScriptDir
s := "banana"
out := ""

ErrorLevel := "M"
SetFormat, Integer, H
RunWait, %ComSpec% /c exit 3,, Hide
SetFormat, Integer, D
x := ErrorLevel
out .= "runwait=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
Process, Exist, 99999999
SetFormat, Integer, D
x := ErrorLevel
out .= "process_absent=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
StringReplace, sr, s, a, X, All UseErrorLevel
SetFormat, Integer, D
x := ErrorLevel
out .= "stringreplace=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileCopy, %dir%\nosuch-el-probe.txt, %dir%\nocopy-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filecopy_missing=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileMove, %dir%\nosuch-el-probe.txt, %dir%\nomove-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filemove_missing=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileSetAttrib, +R, %dir%\nosuch-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filesetattrib_missing=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileSetTime, 20200101000000, %dir%\nosuch-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filesettime_missing=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileCopy, %dir%\nosuch-folder\a.txt, %dir%\out.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filecopy_unreadable=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileMove, %dir%\nosuch-folder\a.txt, %dir%\out.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filemove_unreadable=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileDelete, %dir%\nosuch-folder\*.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filedelete_unreadable_pattern=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileDelete, %dir%\nosuch-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "filedelete_missing=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileRead, q, %dir%\nosuch-el-probe.txt
SetFormat, Integer, D
x := ErrorLevel
out .= "fileread_fail=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
FileRead, q, %A_ScriptFullPath%
SetFormat, Integer, D
x := ErrorLevel
out .= "fileread_ok=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
RegRead, rv, HKCU\Software\ahk-rs-probe-no-such-key, missing
SetFormat, Integer, D
x := ErrorLevel
out .= "regread_fail=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
EnvSet, % "bad=name", x
SetFormat, Integer, D
x := ErrorLevel
out .= "envset_fail=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
DllCall("GetTickCount")
SetFormat, Integer, D
x := ErrorLevel
out .= "dllcall_ok=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
WinWait, NoSuchWinTitleXYZ, , 0
SetFormat, Integer, D
x := ErrorLevel
out .= "winwait_timeout=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
ImageSearch, ix, iy, 0, 0, 2, 2, %dir%\nosuch-el-probe.bmp
SetFormat, Integer, D
x := ErrorLevel
out .= "imagesearch_fail=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
PixelSearch, px, py, 0, 0, 2, 2, 0x123456, 0
SetFormat, Integer, D
x := ErrorLevel
out .= "pixelsearch_fail=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
WinSet, AlwaysOnTop, On, NoSuchWinTitleXYZ
SetFormat, Integer, D
x := ErrorLevel
out .= "winset_untouched=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
StringLen, n, hi
SetFormat, Integer, D
x := ErrorLevel
out .= "stringlen_untouched=" x "`n"

ErrorLevel := "M"
SetFormat, Integer, H
ErrorLevel := 7
SetFormat, Integer, D
x := ErrorLevel
out .= "script_set=" x "`n"

FileAppend, %out%, %A_ScriptDir%/probe-errorlevel-format.txt
ExitApp
