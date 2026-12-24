; The pseudo-variables of the Loop (Files) of the v1.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, `BIV_LoopFile*`): the
; name, the extension, the folder, the paths, the short name and path, the
; size and its KB and MB, the attributes (FileAttribToStr), and the three
; times in the text YYYYMMDDHH24MISS.
;
; The answer of this probe is `probe-loop-files.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-loopfiles\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
f := dir . "a.txt"
body := ""
Loop, 150
    body .= "0123456789"
FileAppend, %body%, %f%
FileSetTime, 20200102030405, %f%, M
FileSetTime, 20180102030405, %f%, C
FileSetTime, 20190102030405, %f%, A
FileSetAttrib, +R, %f%
out := ""
Loop, %f%
{
    out .= "n=" A_LoopFileName "|e=" A_LoopFileExt "|d=" A_LoopFileDir "`n"
    out .= "fn=" A_LoopFileFullPath "`n"
    out .= "p=" A_LoopFilePath "`n"
    out .= "lp=" A_LoopFileLongPath "`n"
    out .= "sp=" A_LoopFileShortPath "`n"
    out .= "sn=" A_LoopFileShortName "`n"
    out .= "s=" A_LoopFileSize "|k=" A_LoopFileSizeKB "|m=" A_LoopFileSizeMB "`n"
    out .= "a=" A_LoopFileAttrib "`n"
    out .= "tm=" A_LoopFileTimeModified "|tc=" A_LoopFileTimeCreated "|ta=" A_LoopFileTimeAccessed "`n"
}
FileGetAttrib, ga, %f%
out .= "get=" ga "`n"
FileAppend, %out%, %A_ScriptDir%\probe-loop-files.txt
FileSetAttrib, -R, %f%
FileRemoveDir, %dir%, 1
ExitApp
