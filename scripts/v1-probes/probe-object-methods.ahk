; The methods of the object of the v1 and of its array: the capacity of
; the fields, the integer keys, `Insert`, `InsertAt`, `RemoveAt`, `Push`
; and `Pop`, the identity of the objects and the answer of `IsFunc`.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script_object.cpp`, `script_object.h`, `script2.cpp`):
; - the fields of an object grow by four and then twice the last one,
;   and `SetCapacity` clamps to the count of the fields;
; - `MinIndex`, `MaxIndex` and `Length` of a plain object are the integer
;   keys it has;
; - `Insert` and `InsertAt` move the integer keys from the inserted key
;   onward up by the count of the values, and `RemoveAt` moves the higher
;   integer keys down by one;
; - `Push` answers the new last key and `Insert` answers one;
; - the equality of two objects is the identity of the two objects.
;
; The answer of this probe is `probe-object-methods.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-object-methods.txt
F0() {
    return 1
}
F1(a) {
    return a
}
F2(a, b := 2) {
    return a
}
F3(a, b, c) {
    return a
}
V(a, rest*) {
    return a
}

out := ""
o := Object()
o["a"] := 1
out .= "j=" o.Insert("x", "y") "|" o.x "|" o.Count() "|" o.GetCapacity() "|"
c := o.Clone()
out .= "clonecap=" c.GetCapacity() "|"
o2 := Object()
for i, k in ["a", "b", "c", "d", "e", "f"]
    o2[k] := i
out .= "cap6=" o2.GetCapacity() "|count=" o2.Count() "|"
o2.Delete("b")
out .= "capdel=" o2.GetCapacity() "|count=" o2.Count() "|"
o2.SetCapacity(2)
out .= "setcap2=" o2.GetCapacity() "|count=" o2.Count() "|"
o2.SetCapacity(100)
out .= "setcap100=" o2.GetCapacity() "|"

n := Object()
n[10] := "ten"
n[20] := "twenty"
n[30] := "thirty"
out .= "n=" n.MinIndex() "|" n.MaxIndex() "|" n.Length() "|" n.Count() "|"
n.InsertAt(15, "fifteen")
out .= "nins=" n.MinIndex() "|" n.MaxIndex() "|" n.Length() "|" n.Count() "|" n[10] "|" n[15] "|" n[20] "|" n[30] "|" n[31] "|"
out .= "nrem=" n.RemoveAt(20) "|" n.MaxIndex() "|" n.HasKey(20) "|" n.HasKey(21) "|" n.HasKey(31) "|"
out .= "nremmiss=" n.RemoveAt(99) "|" n.MaxIndex() "|"

n2 := Object()
n2[1] := "a"
n2[2] := "b"
n2.Insert(1, "x", "y")
out .= "n2ins=" n2.MaxIndex() "|" n2[1] "|" n2[2] "|" n2[3] "|" n2[4] "|"

p := Object()
out .= "push=" p.Push("a", "b") "|" p.MaxIndex() "|" p[1] "|" p[2] "|"
out .= "pop=" p.Pop() "|" p.MaxIndex() "|"

out .= "isf0=" IsFunc(Func("F0")) "|" IsFunc("F0") "|" IsFunc("F1") "|" IsFunc("F2") "|" IsFunc("F3") "|" IsFunc("V") "|" IsFunc("StrLen") "|" IsFunc("MsgBox") "|" IsFunc(Func("MsgBox")) "|"

a := Object()
b := Object()
c := a
out .= "ident=" (a = a) "|" (a = b) "|" (a = c) "|" (a == a) "|" (a == b) "|" (a != b) "|" (a != c) "|" (a !== b) "|" (a = "") "|" (a != "") "|"

arr := [10, 20, 30]
out .= "arr=" arr.MaxIndex() "|" arr.MinIndex() "|" arr.Length() "|" arr.Count() "|" arr[2] "|"
out .= "arrhas=" arr.HasKey(1) arr.HasKey(0) arr.HasKey(4) "|"
out .= "arrpush=" arr.Push(40, 50) "|" arr.MaxIndex() "|" arr[4] "|" arr[5] "|"
out .= "arrpop=" arr.Pop() "|" arr.MaxIndex() "|"
out .= "arrinsat=" arr.InsertAt(2, 15) "|" arr.MaxIndex() "|" arr[2] "|" arr[3] "|"
out .= "arrremat=" arr.RemoveAt(2) "|" arr.MaxIndex() "|" arr[2] "|" arr[3] "|"
out .= "arrdel=" arr.Delete(1) "|" arr.HasKey(1) "|" arr.MaxIndex() "|"
out .= "arrgetcap=" arr.GetCapacity() "|"
out .= "arrins=" arr.Insert(5, 99) "|" arr.MaxIndex() "|" arr[5] "|"

FileAppend, %out%, %A_ScriptDir%\probe-object-methods.txt
ExitApp
