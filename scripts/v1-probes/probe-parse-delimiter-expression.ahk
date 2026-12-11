; The delimiters of the parse loop of the v1 may be an expression.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the parameters of a
; command of the v1 are texts, and the percent sign and a space in front of
; one of them force it to be an expression: the `Loop, Parse, x, % d`
; separates the text at the value of the variable `d`.
;
; The answer of the probe is the two fields: they are the same in the v1 and
; in the tree.

d := "|"
x := "a|b"
Loop, Parse, x, % d
{
   FileAppend, [%A_LoopField%], %A_ScriptDir%\probe-parse-delimiter-expression.txt
}
ExitApp
