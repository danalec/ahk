; A parameter ByRef of the v1 that receives a static of the caller reads
; it, and the write of the parameter writes it.
;
; Measured on the binary of AutoHotkey v1.1.37.02: the static belongs to
; the function that declares it, and the parameter that is written `ByRef`
; is an alias of it: the value that the parameter reads is the value of the
; static of the caller, and the write of the parameter goes there.
;
; The answer of the probe is the two texts: they are the same in the v1 and
; in the tree.

F(ByRef x) {
   FileAppend, [%x%], %A_ScriptDir%\probe-byref-static.txt
   x := "changed"
}

G() {
   Static y
   y := "the value"
   F(y)
   FileAppend, [%y%], %A_ScriptDir%\probe-byref-static.txt
}

G()
ExitApp
