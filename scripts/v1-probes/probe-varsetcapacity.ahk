; The capacity of the memory of a variable of the v1: the capacity that
; `VarSetCapacity` answers, the fill of the memory, the free of it and the
; negative requests.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, `BIF_VarSetCapacity`; `var.cpp`, `Var::AssignString`,
; `Var::Free`, `Var::SetCapacity`; `var.h`, `MAX_ALLOC_SIMPLE`):
; - the capacity is the `ByteCapacity` of the variable less the two bytes
;   of the terminator; a text of 1 to 3 characters answers 6, of 4 to 7
;   answers 14, of 8 to 63 answers 126, and a longer one takes the margins
;   of the heap (64 and 65 characters answer 518);
; - the request is in bytes, the characters are half of it rounded up, and
;   the memory that fits the request keeps the capacity it had; the fill
;   writes the whole capacity of it;
; - the `0` frees the memory that came from the heap and keeps the memory
;   of the SimpleHeap, blanking the contents; the `-1` answers the length
;   of the contents in bytes; the `-2` and the `-3` wrap to a request of
;   zero bytes, blank the contents and answer the capacity;
; - a missing second parameter (`VarSetCapacity(v, , b)`) fills the
;   capacity that the variable has.
;
; The answer of this probe is `probe-varsetcapacity.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-varsetcapacity.txt
out := ""

y := "hello"
x := VarSetCapacity(y, 100)
out .= "set_text_100=" x "|" StrLen(y) "`n"

buf := "hello world"
a := VarSetCapacity(buf, -1)
b := VarSetCapacity(buf, 0)
c := VarSetCapacity(buf)
out .= "hello_world=" a "|" b "|" c "|" StrLen(buf) "`n"

x1 := "a"
x3 := "abc"
x4 := "abcd"
x7 := "abcdefg"
x8 := "abcdefgh"
x64 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
x65 := x64 "a"
out .= "classes=" VarSetCapacity(x1) "|" VarSetCapacity(x3) "|" VarSetCapacity(x4) "|" VarSetCapacity(x7) "|" VarSetCapacity(x8) "|" VarSetCapacity(x64) "|" VarSetCapacity(x65) "`n"

empty := ""
assigned_empty := ""
out .= "empty=" VarSetCapacity(empty) "|" VarSetCapacity(assigned_empty) "`n"
fresh_cap := VarSetCapacity(fresh)
out .= "fresh=" fresh_cap "`n"

q := ""
VarSetCapacity(q, 10)
c1 := VarSetCapacity(q)
VarSetCapacity(q, 10)
c2 := VarSetCapacity(q)
VarSetCapacity(q, 8)
c3 := VarSetCapacity(q)
VarSetCapacity(q, 100)
c4 := VarSetCapacity(q)
VarSetCapacity(q, 0)
c5 := VarSetCapacity(q)
out .= "set_round=" c1 "|" c2 "|" c3 "|" c4 "|" c5 "`n"

p := ""
VarSetCapacity(p, 101, 65)
cp := VarSetCapacity(p)
lp := StrLen(p)
op := Asc(SubStr(p, 1, 1))
VarSetCapacity(p, 8, 66)
cs := VarSetCapacity(p)
ls := StrLen(p)
VarSetCapacity(p, 0, 66)
cz := VarSetCapacity(p)
lz := StrLen(p)
out .= "set_odd=" cp "|" lp "|" op "|" cs "|" ls "|" cz "|" lz "`n"

k1 := ""
VarSetCapacity(k1, 125)
b125 := VarSetCapacity(k1)
k2 := ""
VarSetCapacity(k2, 126)
b126 := VarSetCapacity(k2)
k3 := ""
VarSetCapacity(k3, 127)
b127 := VarSetCapacity(k3)
k4 := ""
VarSetCapacity(k4, 128)
b128 := VarSetCapacity(k4)
k5 := ""
VarSetCapacity(k5, 129)
b129 := VarSetCapacity(k5)
k6 := ""
VarSetCapacity(k6, 1)
b1 := VarSetCapacity(k6)
k7 := ""
VarSetCapacity(k7, 7)
b7 := VarSetCapacity(k7)
out .= "bounds=" b125 "|" b126 "|" b127 "|" b128 "|" b129 "|" b1 "|" b7 "`n"

m := ""
VarSetCapacity(m, 200)
VarSetCapacity(m, 0)
cm1 := VarSetCapacity(m)
VarSetCapacity(m, 10)
cm2 := VarSetCapacity(m)
VarSetCapacity(m, 0)
cm3 := VarSetCapacity(m)
out .= "malloc_track=" cm1 "|" cm2 "|" cm3 "`n"
VarSetCapacity(m, 200)
VarSetCapacity(m, 0)
m := "abc"
out .= "malloc_reassign=" VarSetCapacity(m) "`n"

q2 := ""
VarSetCapacity(q2, 200)
VarSetCapacity(q2, 10)
cq := VarSetCapacity(q2)
VarSetCapacity(q2, 0)
cq0 := VarSetCapacity(q2)
out .= "no_shrink=" cq "|" cq0 "`n"

t63 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
t64 := t63 "a"
out .= "text_caps=" VarSetCapacity(t63) "|" VarSetCapacity(t64) "`n"
t63 := ""
t64 := ""
out .= "text_empty_caps=" VarSetCapacity(t63) "|" VarSetCapacity(t64) "`n"
t64 := "abc"
out .= "text_reassign_cap=" VarSetCapacity(t64) "`n"
t63 := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
t63 := "bb"
out .= "text_shrink_cap=" VarSetCapacity(t63) "`n"

big := ""
VarSetCapacity(big, 5000)
cb := VarSetCapacity(big)
big := "abc"
cb2 := VarSetCapacity(big)
lb := StrLen(big)
big := ""
out .= "big=" cb "|" cb2 "|" lb "|" VarSetCapacity(big) "`n"
n := ""
VarSetCapacity(n, 1000)
n := "abc"
cn := VarSetCapacity(n)
n := ""
out .= "keep_small=" cn "|" VarSetCapacity(n) "`n"

f := ""
VarSetCapacity(f, 100)
f0 := VarSetCapacity(f)
f := "abc"
f1 := VarSetCapacity(f)
VarSetCapacity(f, , 66)
f2 := VarSetCapacity(f)
l2 := StrLen(f)
g := ""
VarSetCapacity(g, , 66)
out .= "fill_missing=" f0 "|" f1 "|" f2 "|" l2 "|" VarSetCapacity(g) "|" StrLen(g) "`n"

VarSetCapacity(h, 10, 257)
VarSetCapacity(i, 10, -1)
VarSetCapacity(j, 10, "A")
out .= "fills=" VarSetCapacity(h) "|" StrLen(h) "|" Asc(SubStr(h, 1, 1)) "|" VarSetCapacity(i) "|" StrLen(i) "|" Asc(SubStr(i, 1, 1)) "|" VarSetCapacity(j) "|" StrLen(j) "`n"
VarSetCapacity(f1c, 1, 65)
out .= "fill_one=" VarSetCapacity(f1c) "|" StrLen(f1c) "`n"

z := ""
VarSetCapacity(z, 100)
VarSetCapacity(z, 97, 66)
r2 := VarSetCapacity(z, -2)
out .= "neg2=" r2 "|" StrLen(z) "|" z "|" VarSetCapacity(z) "`n"
z2 := ""
VarSetCapacity(z2, 100)
r3 := VarSetCapacity(z2, -3)
out .= "neg3=" r3 "|" StrLen(z2) "|" VarSetCapacity(z2) "`n"
a1 := "hello"
r1 := VarSetCapacity(a1, -1)
out .= "neg1=" r1 "|" VarSetCapacity(a1) "|" StrLen(a1) "`n"

FileAppend, %out%, %A_ScriptDir%\probe-varsetcapacity.txt
ExitApp
