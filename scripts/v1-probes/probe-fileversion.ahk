; The FileGetVersion of the v1: the file with a version, the file without
; one and the file that is not there.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, `Line::FileGetVersion`):
; the answer is the text of the file version, or the empty text with
; ErrorLevel one when the file has no version or is not there.
;
; The answer of this probe is `probe-fileversion.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileversion\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
txt := dir . "a.txt"
FileAppend, hello, %txt%
sys := A_WinDir . "\System32\notepad.exe"
miss := dir . "nothere.txt"
out := ""

ErrorLevel = 0
FileGetVersion, v1, %sys%
e1 := ErrorLevel
ErrorLevel = 0
FileGetVersion, v2, %txt%
e2 := ErrorLevel
ErrorLevel = 0
FileGetVersion, v3, %miss%
e3 := ErrorLevel
out .= "v=" e1 "," e2 "," e3 ":" v1 ",[" v2 "],[" v3 "]`n"

ErrorLevel = 0
FileGetVersion, v4, %txt%
e4 := ErrorLevel
le4 := A_LastError
ErrorLevel = 0
FileGetVersion, v5, %miss%
e5 := ErrorLevel
le5 := A_LastError
ErrorLevel = 0
FileGetVersion, v6
e6 := ErrorLevel
le6 := A_LastError
out .= "le=" e4 "," e5 "," e6 ":" le4 "," le5 "," le6 "`n"
try {
    FileGetVersion, v7, %miss%
    out .= "try=no[" v7 "]`n"
} catch e {
    out .= "catch=" e.What ":" e.Message ":" e.Extra "`n"
}
try {
    FileGetVersion, v8
    out .= "tryblank=no[" v8 "]`n"
} catch e {
    out .= "catchblank=" e.What ":" e.Message ":" e.Extra "`n"
}
FileAppend, %out%, %A_ScriptDir%\probe-fileversion.txt
FileRemoveDir, %dir%, 1
ExitApp
