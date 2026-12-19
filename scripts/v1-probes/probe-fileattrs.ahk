; The commands of the files of the v1 that get and set a thing: the times,
; the attributes and the size.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, `Line::FileGetTime`,
; `Line::FileSetTime`, `Line::FileGetAttrib`, `Line::FileSetAttrib`,
; `Line::FileGetSize`): the times are the text YYYYMMDDHH24MISS in the local
; time, the units of the size are K, M and G rounded up, and the attributes
; are the letters of the file.
;
; The answer of this probe is `probe-fileattrs.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileattrs\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""

p := dir . "a.txt"
mfile := dir . "nothere.txt"
FileAppend, abcdefghij, %p%

; The times of a file
ErrorLevel = 0
FileSetTime, 20200102030405, %p%, M
e1 := ErrorLevel
FileGetTime, t1, %p%, M
FileGetTime, t2, %p%
FileSetTime, 20191231235958, %p%, A
e2 := ErrorLevel
FileGetTime, t3, %p%, A
FileSetTime, 20180102030405, %p%, C
e3 := ErrorLevel
FileGetTime, t4, %p%, C
out .= "time=" e1 "," e2 "," e3 ":" t1 "," t2 "," t3 "," t4 "`n"

; The time that is not one
FileGetTime, before, %p%, M
bad1 := "notadate"
FileSetTime, %bad1%, %p%, M
e4 := ErrorLevel
FileGetTime, after, %p%, M
ErrorLevel = 0
bad2 := "20201301"
FileSetTime, %bad2%, %p%, M
e5 := ErrorLevel
FileGetTime, after2, %p%, M
out .= "timebad=" e4 "," e5 ":" before "," after "," after2 "`n"

; The time of a file that is not there
FileGetTime, missing, %mfile%, M
e6 := ErrorLevel
FileSetTime, 20200102030405, %mfile%, M
e7 := ErrorLevel
out .= "timemissing=" e6 "," e7 ":[" missing "]`n"

; The blank time is the current time
FileSetTime, , %p%, M
e8 := ErrorLevel
FileGetTime, now, %p%, M
out .= "timenow=" e8 ":" StrLen(now) "`n"

; The attributes
FileGetAttrib, a1, %p%
e9 := ErrorLevel
FileSetAttrib, +R, %p%
e10 := ErrorLevel
FileGetAttrib, a2, %p%
FileSetAttrib, -R, %p%
FileGetAttrib, a3, %p%
FileSetAttrib, +RH, %p%
e11 := ErrorLevel
FileGetAttrib, a4, %p%
FileSetAttrib, -R-H, %p%
FileGetAttrib, a5, %p%
badattr := "+Z"
FileSetAttrib, %badattr%, %p%
e12 := ErrorLevel
FileGetAttrib, a6, %p%
out .= "attrib=" a1 "," a2 "," a3 "," a4 "," a5 "," a6 ":" e9 "," e10 "," e11 "," e12 "`n"
FileGetAttrib, amissing, %mfile%
e13 := ErrorLevel
FileSetAttrib, +R, %mfile%
e14 := ErrorLevel
out .= "attribmissing=" e13 "," e14 ":[" amissing "]`n"

; The size and its units
FileGetSize, s1, %p%
FileGetSize, s2, %p%, K
big := dir . "big.txt"
FileDelete, %big%
; 1500 bytes
s1500 := ""
Loop, 150
    s1500 .= "0123456789"
FileAppend, %s1500%, %big%
FileGetSize, s3, %big%
FileGetSize, s4, %big%, K
FileGetSize, s5, %big%, M
badunit := "G"
FileGetSize, s6, %big%, %badunit%
e16 := ErrorLevel
out .= "size=" s1 "," s3 "," s4 "," s5 "," s6 ":" e16 "`n"
FileGetSize, smissing, %mfile%
e15 := ErrorLevel
out .= "sizemissing=" e15 ":[" smissing "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileattrs.txt
FileRemoveDir, %dir%, 1
ExitApp
