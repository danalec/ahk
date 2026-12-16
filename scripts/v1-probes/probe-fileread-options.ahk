; The options of FileRead of the v1: *t, *m and the space after them.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, Line::FileRead): the
; options are part of the filename parameter, the asterisk and the letter
; come before the name of the file, and one space or tab follows the
; letter. A second space is the first character of the name of the file.
; The *m option reads that many bytes.
;
; The answer of this probe is `probe-fileread-options.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileread\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""

f := dir . "a.txt"
FileAppend, a`nb`n, %f%
FileRead, r0, %f%
FileRead, rt, *t %f%
out .= "crlf=" StrLen(r0) ":" Asc(SubStr(r0, 2, 1)) ":" StrLen(rt) ":" Asc(SubStr(rt, 2, 1)) "`n"

f2 := dir . "abcdef.txt"
FileAppend, abcdef, %f2%
FileRead, m3, *m3 %f2%
out .= "m3=[" m3 "]`n"
FileRead, m0, *m0 %f2%
out .= "m0=[" m0 "]el=" ErrorLevel "`n"
FileRead, m10, *m10 %f2%
out .= "m10=[" m10 "]`n"
ErrorLevel = 0
FileRead, sp1, *t %f2%
out .= "sp1=[" sp1 "]el=" ErrorLevel "`n"
ErrorLevel = 0
FileRead, sp2, *t  %f2%
out .= "sp2=[" sp2 "]el=" ErrorLevel "`n"
ErrorLevel = 0
FileRead, badopt, *m3%f2%
out .= "badopt=[" badopt "]el=" ErrorLevel ":le=" A_LastError "`n"

u := dir . "utf8.txt"
FileAppend, % "a" . Chr(0x4E2D) . "b", %u%, UTF-8-RAW
FileRead, pu, *p65001 %u%
out .= "p65001=" StrLen(pu) ":" Asc(SubStr(pu, 2, 1)) ":" Asc(SubStr(pu, 3, 1)) ":el=" ErrorLevel "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileread-options.txt
FileRemoveDir, %dir%, 1
ExitApp
