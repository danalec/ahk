; The IniRead of the v1: the key that is not there is the word "ERROR", the
; section that is not there is the empty text, and the default of the script
; is the answer when the script gives one.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the reader of an ini file
; does not find the section of a line that carries the quotes that the
; FileAppend of the v1 writes, the key that is not there is "ERROR" in the
; variable of the caller, and the section that is not there, without a key,
; is the empty text and not the failure of the reader.
;
; The answer of the probe is the four answers: they are the same in the v1
; and in the tree.

f := A_ScriptDir "\probe-ini-read.ini"
If FileExist(f)
   FileDelete, %f%
FileAppend, [S]`r`nE1=one`r`n, %f%

IniRead, a, %f%, S, NoSuchKey
IniRead, b, %f%, S, NoSuchKey, the default
IniRead, c, %f%, NoSuchSection
IniRead, d, %f%, S, E1

out := "(a) the key that is not there: [" a "]`n"
out := out "(b) the key that is not there with a default: [" b "]`n"
out := out "(c) the section that is not there: [" c "]`n"
out := out "(d) the key that is there: [" d "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-ini-read.txt
ExitApp
