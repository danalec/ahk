; The FileAppend of the v1 writes the text of its parameter as it is, with
; the quotes that it has, and the lines of the file end with a carriage
; return and a linefeed.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the `FileAppend, "quoted"`
; writes the file `"quoted"`, and the linefeed of the text of the script is
; written as a carriage return and a linefeed. The text that carries CR+LF
; is written as it is: the v1 does not add a carriage return to a linefeed
; that has one, and it adds one to the linefeeds that have none.
;
; The answer of the probe is the text of the file and the answer of the
; reading of it: they are the same in the v1 and in the tree.

f := A_ScriptDir "\probe-ini-append-quoted.txt"
If FileExist(f)
   FileDelete, %f%
FileAppend, "quoted", %f%

FileRead, read, %f%
out := "(a) the text of the file: [" read "]`n"
out := out "(b) the text with a linefeed of its own: [" "one`ntwo" "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-ini-append.txt
ExitApp
