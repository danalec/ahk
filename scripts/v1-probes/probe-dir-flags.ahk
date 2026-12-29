; The flag parameter of FileRemoveDir, FileCopyDir and FileMoveDir of the
; v1 is read with ArgToInt: the digits at the start of the text are the
; number, and the rest of the text is left out.
;
; Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILECOPYDIR,
; ACT_FILEMOVEDIR and ACT_FILEREMOVEDIR, and `script.h`, ArgToInt).
;
; The answer of this probe is `probe-dir-flags.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-dirflags\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""

sub := dir . "sub"
FileCreateDir, %sub%
FileAppend, x, %sub%\f.txt
flag := "1abc"
ErrorLevel = 0
FileRemoveDir, %sub%, %flag%
out .= "rm_1abc_el=" ErrorLevel ":exist=" (FileExist(sub) != "") "`n"

src := dir . "src"
dst := dir . "dst"
FileCreateDir, %src%
FileAppend, s, %src%\s.txt
FileCreateDir, %dst%
FileAppend, d, %dst%\d.txt
flag := "1abc"
ErrorLevel = 0
FileCopyDir, %src%, %dst%, %flag%
out .= "cp_1abc_el=" ErrorLevel ":d=" (FileExist(dst . "\d.txt") != "") ":" "s=" (FileExist(dst . "\s.txt") != "") "`n"

src2 := dir . "src2"
dst2 := dir . "dst2"
FileCreateDir, %src2%
FileAppend, m, %src2%\m.txt
FileCreateDir, %dst2%
FileAppend, d, %dst2%\d2.txt
flag := "1abc"
ErrorLevel = 0
FileMoveDir, %src2%, %dst2%, %flag%
out .= "mv_1abc_el=" ErrorLevel ":src=" (FileExist(src2) != "") ":" "d2=" (FileExist(dst2 . "\d2.txt") != "") ":" "m=" (FileExist(dst2 . "\m.txt") != "") "`n"

src3 := dir . "src3"
dst3 := dir . "dst3"
FileCreateDir, %src3%
FileAppend, m3, %src3%\m3.txt
FileCreateDir, %dst3%
FileAppend, d3, %dst3%\d3.txt
ErrorLevel = 0
FileMoveDir, %src3%, %dst3%, 2
out .= "mv2_el=" ErrorLevel ":src=" (FileExist(src3) != "") ":" "m3=" (FileExist(dst3 . "\m3.txt") != "") ":" "d3=" (FileExist(dst3 . "\d3.txt") != "") "`n"

src4 := dir . "src4"
dst4 := dir . "dst4"
FileCreateDir, %src4%
FileAppend, m4, %src4%\m4.txt
FileCreateDir, %dst4%
FileAppend, d4, %dst4%\d4.txt
ErrorLevel = 0
FileMoveDir, %src4%, %dst4%, R
out .= "mvR_el=" ErrorLevel ":src=" (FileExist(src4) != "") ":" "d4=" (FileExist(dst4 . "\d4.txt") != "") "`n"

src5 := dir . "src5"
dst5 := dir . "dst5"
FileCreateDir, %src5%
FileAppend, m5, %src5%\m5.txt
FileCreateDir, %dst5%
FileAppend, d5, %dst5%\d5.txt
ErrorLevel = 0
FileMoveDir, %src5%, %dst5%, 0
out .= "mv0_el=" ErrorLevel ":src=" (FileExist(src5) != "") ":" "d5=" (FileExist(dst5 . "\d5.txt") != "") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-dir-flags.txt
FileRemoveDir, %dir%, 1
ExitApp
