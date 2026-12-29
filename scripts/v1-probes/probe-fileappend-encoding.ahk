; The encoding parameter of FileAppend of the v1.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, Line::FileAppend and
; `script.h`, ConvertFileEncoding): the third parameter is an encoding name
; of the v1 -- UTF-8, UTF-8-RAW, UTF-16, UTF-16-RAW or CPnnn -- and a name
; that is not one of them fails the command with the last error 87 and the
; ErrorLevel 1. CP65001 is the code page 65001, which is UTF-8, and its file
; begins with the mark of UTF-8.
;
; The answer of this probe is `probe-fileappend-encoding.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileappend\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""
eacute := Chr(0xE9)

f := dir . "raw.txt"
enc := "RAW"
ErrorLevel = 0
FileAppend, hello, %f%, %enc%
out .= "raw_el=" ErrorLevel ":le=" A_LastError ":exist=" (FileExist(f) != "") "`n"

f := dir . "m5.txt"
enc := "m5"
ErrorLevel = 0
FileAppend, hello, %f%, %enc%
out .= "m5_el=" ErrorLevel ":le=" A_LastError ":exist=" (FileExist(f) != "") "`n"

f := dir . "cp65001.txt"
enc := "CP65001"
FileAppend, %eacute%, %f%, %enc%
FileGetSize, s, %f%
out .= "cp65001_size=" s ":el=" ErrorLevel "`n"

f := dir . "utf8raw.txt"
enc := "UTF-8-RAW"
FileAppend, %eacute%, %f%, %enc%
FileGetSize, s, %f%
out .= "utf8raw_size=" s ":el=" ErrorLevel "`n"

f := dir . "utf16.txt"
enc := "UTF-16"
FileAppend, %eacute%, %f%, %enc%
FileGetSize, s, %f%
out .= "utf16_size=" s ":el=" ErrorLevel "`n"

f := dir . "utf16raw.txt"
enc := "UTF-16-RAW"
FileAppend, %eacute%, %f%, %enc%
FileGetSize, s, %f%
out .= "utf16raw_size=" s ":el=" ErrorLevel "`n"

f := dir . "cp1252.txt"
enc := "CP1252"
FileAppend, %eacute%, %f%, %enc%
FileGetSize, s, %f%
out .= "cp1252_size=" s ":el=" ErrorLevel "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileappend-encoding.txt
FileRemoveDir, %dir%, 1
ExitApp
