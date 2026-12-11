; The IniWrite of the v1: the key that is new goes after the last key of the
; section, the writer does not find the section of a line that carries the
; quotes that the FileAppend of the v1 writes, and the file that is not
; there yet is made in Unicode.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the writer of an ini file
; does not take the quotes away, and the key of the section `S` of the file
; `"[S]` is written in a new section at the end of the file. The key that is
; new goes after the last key of the section, and the file that is not there
; yet is made in Unicode, with the lines ending with a carriage return and a
; linefeed.
;
; The three files that the probe leaves are the answer: they are the same in
; the v1 and in the tree, byte for byte.

f := A_ScriptDir "\probe-ini-write.ini"
If FileExist(f)
   FileDelete, %f%
FileAppend, [S]`r`nE1=one`r`n`r`n[T]`r`nT1=two`r`n, %f%
IniWrite, three, %f%, S, E2

g := A_ScriptDir "\probe-ini-write-quoted.ini"
If FileExist(g)
   FileDelete, %g%
FileAppend, "[S]`r`nE1=one`r`n", %g%
IniWrite, three, %g%, S, E2

h := A_ScriptDir "\probe-ini-write-new.ini"
If FileExist(h)
   FileDelete, %h%
IniWrite, one, %h%, S, E1

ExitApp
