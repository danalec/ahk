#NoTrayIcon
; A function defined with the `macro` prefix of the page `Macro` of the v2-H: the answer is the load, and the call of it.
out := A_ScriptDir "\tree-h2-macro-prefix.txt"
if FileExist(out)
    FileDelete(out)
macro probe(x) {
    return x
}
FileAppend("loaded`n", out)
y := probe("a")
FileAppend("probe(a) -> " y "`n", out)
ExitApp()
