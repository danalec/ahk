; The objects of the v1: Object(), the literal, the methods, the classes,
; the Func value, IsFunc and the Obj* functions.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script_object.cpp`, `script2.cpp`):
; - the capacity of the fields grows four, then twice the last one, and
;   the fields hold the integer keys apart from the text keys;
; - `Insert`, `InsertAt`, `RemoveAt`, `Push`, `Pop` are the ones of the
;   object of the v1;
; - `IsFunc` answers the minimum number of the parameters plus one;
; - the equality of two objects is the identity of the two objects.
;
; The answer of this probe is `probe-objects.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-objects.txt
out := ""

MyFunc(a, b := 5) {
    return a + b
}

Many(a, b, c) {
    return a
}

Variadic(a, rest*) {
    return a . ":" . rest.MaxIndex()
}

class Base {
    x := 10
    Show() {
        return "base:" . this.x
    }
}

class Child extends Base {
    y := 20
    Show() {
        return "child:" . this.x ":" . this.y
    }
}

o := Object()
o["a"] := 1
o.b := 2
o[3] := "three"
out .= "o=" o.a "|" o["b"] "|" o[3] "|" o.HasKey("a") o.HasKey("z") o.HasKey(3) "|"
out .= "maxi=" o.MaxIndex() "|"
out .= "cap=" o.GetCapacity() "|"
c := o.Clone()
c[1] := "one"
out .= "clone=" o.HasKey(1) c[1] "|"
o.Remove(3)
out .= "remove=" o.HasKey(3) o.MaxIndex() "|"
o.Insert("x", "y")
out .= "insert=" o.MaxIndex() o[1] o[2] o[3] o[4] "|"
o.SetCapacity(10)
out .= "setcap=" o.GetCapacity() "|"

lit := {a: 1, b: "two"}
out .= "lit=" lit.a "|" lit["b"] "|" IsObject(lit) "|" IsObject(3) "|"
num := {1: "one", 2: "two"}
out .= "num=" num[1] num[2] "|"

for k, v in lit
    out .= "loop:" k "=" v ","
out .= "|"

b := new Base()
ch := new Child()
out .= "class=" b.x "|" b.Show() "|" ch.x "|" ch.y "|" ch.Show() "|"
out .= "base=" (ch.base = Base) "|" (b.base = Base) "|"

f := Func("MyFunc")
g := Func("StrLen")
out .= "func=" f.Name "|" f.IsBuiltIn "|" g.Name "|" g.IsBuiltIn "|" f.MinParams "|" f.MaxParams "|" g.MinParams "|" g.MaxParams "|"
out .= "call=" f.Call(3) "|" g.Call("abcd") "|"
out .= "isfunc=" IsFunc("MyFunc") "|" IsFunc("NoSuchFunc") "|" IsFunc("StrLen") "|" IsFunc(f) "|"
out .= "dyn=" %f%(4) "|"

v := Func("Variadic")
out .= "var=" v.IsVariadic "|" v.Call("a", 1, 2, 3) "|"
m := Func("Many")
out .= "many=" m.MinParams "|" m.MaxParams "|"

out .= "raw=" IsObject(o) "|" ObjHasKey(o, "a") "|" ObjGetCapacity(o) "|"

FileAppend, %out%, %A_ScriptDir%\probe-objects.txt
ExitApp
