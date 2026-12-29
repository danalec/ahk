; The arithmetic of the v1 with a text literal: the join of a bare literal
; and the sign or the address that follows it, the text in parentheses,
; and the dereference of a low address.
;
; Measured on the binary of v1.1.37.02 and read in `script_expression.cpp`:
; - the bare literal text joins with the sign or the dereference that
;   follows it: `"5" + 1` is "51", `"5" - 1` is "5-1", `"5" * 2` is "50"
;   (the dereference of address two is zero), and `"5abc" & 3` is "5abc";
; - the literal in parentheses is the string operand of the operator:
;   `("5") + 1`, `("5") * 2` and `("5") - 1` are the empty text, and
;   `("5") & 3` is the empty text;
; - the variable that holds "5" is the number five: `s + 1` is 6, `s * 2`
;   is 10 and `s & 3` is 1;
; - the dereference `*` answers zero for an address below 4096 and the
;   empty text for a text that is not a number.
;
; The answer of this probe is `probe-literal-group.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-literal-group.txt
out := ""

a := "5" + 1
b := ("5") + 1
c := "5" - 1
d := ("5") - 1
e := "5" * 2
f := ("5") * 2
g := "5" & 3
h := ("5") & 3
i := "5abc" & 3
j := ("5abc") & 3
out .= "lit=[" a "][" b "][" c "][" d "][" e "][" f "][" g "][" h "][" i "][" j "]`n"

s := "5"
n := 5
out .= "var=" (s + 1) "|" (s * 2) "|" (s - 1) "|" (s & 3) "|" (n + 1) "|" (n + "5") "`n"

m := *2
o := *0
p := *("abc")
r := *(2+2)
out .= "deref=" m "|" o "|" p "|" r "`n"

FileAppend, %out%, %A_ScriptDir%\probe-literal-group.txt
ExitApp
