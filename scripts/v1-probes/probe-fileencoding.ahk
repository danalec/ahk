; The FileEncoding command and the A_FileEncoding of the v1.
;
; Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILEENCODING, and
; `script.h`, ConvertFileEncoding; `script2.cpp`, BIV_FileEncoding): the
; blank parameter is the code page of the machine, the code page of UTF-8
; is the UTF-8, the code page of UTF-16 is the UTF-16, and every other code
; page is the text "CP" and the number of the page.
;
; The answer of this probe is `probe-fileencoding.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
FileEncoding, UTF-8
out .= "a=" A_FileEncoding "|"
FileEncoding,
out .= "b=" A_FileEncoding "|"
FileEncoding, CP65001
out .= "c=" A_FileEncoding "|"
FileEncoding, CP1200
out .= "d=" A_FileEncoding "|"
FileEncoding, CP437
out .= "e=" A_FileEncoding "|"
FileEncoding, CP1252
out .= "f=" A_FileEncoding "|"
FileEncoding, CP1250
out .= "g=" A_FileEncoding "|"
FileEncoding, CP0
out .= "h=" A_FileEncoding "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileencoding.txt
ExitApp
