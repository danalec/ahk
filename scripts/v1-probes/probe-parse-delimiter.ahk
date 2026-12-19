; The delimiter of the parse loop of the v1 may carry an escape.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the text of a parameter
; of a command of the v1 is the text of the script, and the escape that it
; carries is a part of it: the `Loop, Parse, x, `n` separates the text at
; the linefeed, and not at every character of it.
;
; The answer of the probe is the two fields: they are the same in the v1 and
; in the tree.

x := "a`nb"
Loop, Parse, x, `n
{
   FileAppend, [%A_LoopField%], %A_ScriptDir%\probe-parse-delimiter.txt
}
ExitApp
