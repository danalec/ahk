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
; The answer the side-by-side harness reads is the text of the three files,
; dumped into probe-ini-write.txt. That comparison is of the STRUCTURE (the
; place of the new key, the quoted section): the FileRead normalizes the
; encoding, so it does NOT verify the Unicode/CRLF claim above -- that one
; needs a byte-level read of the files the probe leaves.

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

; The answer the side-by-side harness reads: the text of the three files.
FileRead, c1, %f%
FileRead, c2, %g%
FileRead, c3, %h%
out := "=== f ===`n" c1 "`n=== g ===`n" c2 "`n=== h ===`n" c3
FileAppend, %out%, %A_ScriptDir%\probe-ini-write.txt

ExitApp
