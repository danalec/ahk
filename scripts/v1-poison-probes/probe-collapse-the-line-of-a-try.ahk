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
x := 9
try {
  y := 5, x := ()
}
FileAppend, % "[y=" y " x=" x "]`n", %out%
