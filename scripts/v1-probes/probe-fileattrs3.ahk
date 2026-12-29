; The FileSetAttrib and FileSetTime of the v1: the folders of the walk and
; the recursion.
;
; Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILESETATTRIB and
; ACT_FILESETTIME): the third parameter of FileSetAttrib is the mode of the
; loop -- 0 files, 1 files and folders, 2 folders -- and the fourth is the
; recursion (1 walks into the subfolders). The fourth parameter of
; FileSetTime is the mode of the loop and the fifth is the recursion.
;
; The answer of this probe is `probe-fileattrs3.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileattrs3\"
sub := dir . "sub"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
FileCreateDir, %sub%
a := dir . "a.txt"
b := dir . "sub\b.txt"
FileAppend, aaa, %a%
FileAppend, bbb, %b%
pat := dir . "*"
out := ""

; 0: files only, no recursion
FileSetAttrib, +H, %pat%, 0, 0
e1 := ErrorLevel
FileGetAttrib, aa, %a%
FileGetAttrib, ab, %b%
FileGetAttrib, ad, %sub%
out .= "f0=" e1 ":" aa "," ab "," ad "`n"

; 1: files and folders, recursive
FileSetAttrib, -H, %pat%, 1, 1
FileSetAttrib, +H, %pat%, 1, 1
e2 := ErrorLevel
FileGetAttrib, aa, %a%
FileGetAttrib, ab, %b%
FileGetAttrib, ad, %sub%
out .= "f1r=" e2 ":" aa "," ab "," ad "`n"

; 2: folders only
FileSetAttrib, -H, %pat%, 1, 1
FileSetAttrib, +H, %pat%, 2, 0
e3 := ErrorLevel
FileGetAttrib, aa, %a%
FileGetAttrib, ab, %b%
FileGetAttrib, ad, %sub%
out .= "f2=" e3 ":" aa "," ab "," ad "`n"

; 1 without recursion: the folder of the top only
FileSetAttrib, -H, %pat%, 1, 1
FileSetAttrib, +H, %pat%, 1, 0
e4 := ErrorLevel
FileGetAttrib, aa, %a%
FileGetAttrib, ab, %b%
FileGetAttrib, ad, %sub%
out .= "f1=" e4 ":" aa "," ab "," ad "`n"

; 0 with recursion: the files below too, the folder not
FileSetAttrib, -H, %pat%, 1, 1
FileSetAttrib, +H, %pat%, 0, 1
e5 := ErrorLevel
FileGetAttrib, aa, %a%
FileGetAttrib, ab, %b%
FileGetAttrib, ad, %sub%
out .= "f0r=" e5 ":" aa "," ab "," ad "`n"

; the mode that is not one and the recursion that is not one
FileSetAttrib, -H, %pat%, 1, 1
FileGetAttrib, before, %a%
badmode := "3"
FileSetAttrib, +H, %pat%, %badmode%, 0
e6 := ErrorLevel
FileGetAttrib, after, %a%
FileSetAttrib, -H, %pat%, 1, 1
out .= "fbad=" e6 ":" before "," after "`n"

; FileSetTime with the recursion of the fifth parameter
FileSetTime, 20000101000000, %pat%, M, 1, 1
FileSetTime, 20200102030405, %pat%, M, 0, 1
e7 := ErrorLevel
FileGetTime, ta, %a%, M
FileGetTime, tb, %b%, M
out .= "t=" e7 ":" ta "," tb "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileattrs3.txt
FileSetAttrib, -H, %pat%, 1, 1
FileRemoveDir, %dir%, 1
ExitApp
