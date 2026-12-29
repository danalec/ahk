; The file commands of the v1: FileAppend, FileRead, FileReadLine,
; FileGetSize/Attrib/Time, FileSetTime, FileDelete, FileCopy, FileMove,
; FileCreateDir, FileExist and Loop Read.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, Line::FileReadLine):
; - FileReadLine reads the line number as the number of an expression of
;   the v1: a text that is not a pure number is the name of a variable,
;   and the variable that is not there is the zero; the hex is a number;
; - the ErrorLevel of FileReadLine is zero when the line is read, and one
;   when the number is less than one, the file is not there, or the line
;   is not there.
;
; The answer of this probe is `probe-files.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-files.txt
dir := A_Temp . "\ahk-v1-probe-files\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""

FileAppend, line1`nline2`n, %dir%a.txt
FileAppend, line3, %dir%a.txt
FileGetSize, s1, %dir%a.txt
out .= "size=" s1 "|"
FileRead, r1, %dir%a.txt
StringReplace, r1s, r1, `r, <CR>, All
StringReplace, r1s, r1s, `n, |, All
out .= "read=[" r1s "]|"

FileReadLine, l1, %dir%a.txt, 1
FileReadLine, l2, %dir%a.txt, 2
FileReadLine, l3, %dir%a.txt, 3
FileReadLine, l0, %dir%a.txt, 99
out .= "lines=[" l1 "][" l2 "][" l3 "][" l0 "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, la, %dir%a.txt, % 1 + 1
out .= "lineexpr=[" la "]|"
ErrorLevel = 55
FileReadLine, lb, %dir%a.txt, 2abc
out .= "lineabc=[" lb "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, lc, %dir%a.txt, 0x2
out .= "linehex=[" lc "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, ld, %dir%a.txt, 0
out .= "line0=[" ld "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, le, %dir%a.txt, -1
out .= "lineneg=[" le "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, lf, %dir%a.txt, abc
out .= "linetext=[" lf "]el=" ErrorLevel "|"
FileAppend, a`n`nb`n, %dir%blank.txt
FileReadLine, b1, %dir%blank.txt, 1
ErrorLevel = 55
FileReadLine, b1x, %dir%blank.txt, 1
out .= "blank1=[" b1x "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, b2, %dir%blank.txt, 2
out .= "blank2=[" b2 "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, b3, %dir%blank.txt, 3
out .= "blank3=[" b3 "]el=" ErrorLevel "|"
ErrorLevel = 55
FileReadLine, b4, %dir%blank.txt, 4
out .= "blank4=[" b4 "]el=" ErrorLevel "|"

ErrorLevel = 55
FileReadLine, lx, %dir%missing.txt, 1
out .= "missing=" lx ";el=" ErrorLevel "|"
ErrorLevel = 55
FileRead, rx, %dir%missing.txt
out .= "readmissing=" rx ";el=" ErrorLevel "|"

ErrorLevel = 55
FileDelete, %dir%missing.txt
out .= "delmiss=" ErrorLevel "|"

out .= "exist=" FileExist(dir . "a.txt") "|" FileExist(dir . "nope") "|" FileExist(dir) "|"

ErrorLevel = 55
FileCreateDir, %dir%
out .= "mkdir=" ErrorLevel "|"

FileGetAttrib, attr, %dir%a.txt
out .= "attrib=" attr "|"
ErrorLevel = 55
FileGetSize, sm, %dir%missing.txt
out .= "sizemiss=" sm ";el=" ErrorLevel "|"

FileSetTime, 20200102030405, %dir%a.txt, M
FileGetTime, mt, %dir%a.txt, M
out .= "time=" mt "|"

c := 0
cnt := ""
Loop, Read, %dir%a.txt
{
    c += 1
    cnt := cnt . c . ":" . A_LoopReadLine . ","
}
out .= "loopread=" cnt "|"

FileCopy, %dir%a.txt, %dir%b.txt, 1
out .= "copied=" FileExist(dir . "b.txt") "|"
FileMove, %dir%b.txt, %dir%c.txt, 1
out .= "moved=" FileExist(dir . "c.txt") "|"

FileAppend, %out%, %A_ScriptDir%\probe-files.txt
FileRemoveDir, %dir%, 1
ExitApp
