F() {
  FileAppend, % "F;", %out%
  return "f"
}
G() {
  FileAppend, % "G;", %out%
  return "g"
}
K(a, b) {
  FileAppend, % "K a=[" a "] b=[" b "];", %out%
  return "k"
}
class C {
  Method() {
    FileAppend, % "M;", %out%
    return "m"
  }
}
H(a) {
  FileAppend, % "H a=[" a "];", %out%
  return "h"
}
f := new C
g := Func("F")
out := A_ScriptDir "\answer.txt"
FileDelete, %out%
a := [7, 8]
x := 9
a[1] := 5, x := ()
FileAppend, % "[a1=" a[1] " x=" x "]`n", %out%
