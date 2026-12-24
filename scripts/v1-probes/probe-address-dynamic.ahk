; The address of a variable whose name the script builds: `&b%i%` and
; `&%vn%` of the v1.
;
; Measured on the binary of v1.1.37.02: the `&` of a name built with
; percent signs is the address of the memory of the variable whose name is
; the pieces of it, and the `NumPut`, the `NumGet` and the `StrGet` of that
; address read and write that variable.
;
; The answer of this probe is `probe-address-dynamic.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-address-dynamic.txt
out := ""

i := 1
b1 := "hello"
VarSetCapacity(b1, 16, 0)
q := &b%i%
out .= "nonzero=" (q != 0) "`n"
NumPut(0x41, &b%i%, 0, "UChar")
out .= "num=" NumGet(&b%i%, 0, "UChar") "|" NumGet(&b1, 0, "UChar") "`n"
out .= "str=" StrGet(&b1, "UTF-16") "`n"
vn := "b1"
NumPut(0x42, &%vn%, 1, "UChar")
out .= "dyn2=" NumGet(&b1, 1, "UChar") "`n"
i := 2
b2 := "x"
VarSetCapacity(b2, 16, 0)
NumPut(0x43, &b%i%, 0, "UChar")
out .= "i2=" NumGet(&b2, 0, "UChar") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-address-dynamic.txt
ExitApp
