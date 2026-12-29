; The which-time letter of FileGetTime and FileSetTime of the v1, and the
; blank name and the LastError.
;
; Read in the source of v1.1.37.02 (`script.cpp`, `Line::FileGetTime` and
; `Line::FileSetTime`): the letter is the first character of the parameter
; alone -- C creation, A access, anything else modification -- and the
; blank name sets ErrorLevel one and LastError 87.
;
; The answer of this probe is `probe-fileattrs4.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileattrs4\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
p := dir . "a.txt"
FileAppend, abc, %p%
out := ""

FileSetTime, 20200102030405, %p%, M
FileSetTime, 20191231235958, %p%, A
FileSetTime, 20180102030405, %p%, C

; The first character of the parameter alone is the letter
which := "modified"
FileGetTime, t1, %p%, %which%
e1 := ErrorLevel
which := "creation"
FileGetTime, t2, %p%, %which%
which := "access"
FileGetTime, t3, %p%, %which%
which := "X"
FileGetTime, t4, %p%, %which%
which := " C"
FileGetTime, t5, %p%, %which%
out .= "get=" e1 ":" t1 "," t2 "," t3 "," t4 "," t5 "`n"

which := "modified"
FileSetTime, 20010101000000, %p%, %which%
e2 := ErrorLevel
FileGetTime, t6, %p%, M
which := "X"
FileSetTime, 20020202000000, %p%, %which%
e3 := ErrorLevel
FileGetTime, t7, %p%, M
which := "created"
FileSetTime, 20030303000000, %p%, %which%
FileGetTime, t8, %p%, C
out .= "set=" e2 "," e3 ":" t6 "," t7 "," t8 "`n"

; The blank name and the LastError
ErrorLevel = 0
FileGetTime, empty, , M
e4 := ErrorLevel
le4 := A_LastError
ErrorLevel = 0
FileGetAttrib, ea, 
e5 := ErrorLevel
le5 := A_LastError
ErrorLevel = 0
FileGetSize, es, 
e6 := ErrorLevel
le6 := A_LastError
out .= "blank=" e4 "," e5 "," e6 ":" le4 "," le5 "," le6 ":[" empty "][" ea "][" es "]`n"

; The file that is not there and the LastError
mfile := dir . "nothere.txt"
ErrorLevel = 0
FileGetTime, mt, %mfile%, M
e7 := ErrorLevel
le7 := A_LastError
ErrorLevel = 0
FileGetAttrib, ma, %mfile%
e8 := ErrorLevel
le8 := A_LastError
ErrorLevel = 0
FileGetSize, ms, %mfile%
e9 := ErrorLevel
le9 := A_LastError
out .= "missing=" e7 "," e8 "," e9 ":" le7 "," le8 "," le9 "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileattrs4.txt
FileRemoveDir, %dir%, 1
ExitApp
