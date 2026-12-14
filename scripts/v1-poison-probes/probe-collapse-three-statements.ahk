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
x := 9, z := 7
y := 5, q := 1, x := ()
FileAppend, % "[y=" y " q=" q " x=" x "]`n", %out%
