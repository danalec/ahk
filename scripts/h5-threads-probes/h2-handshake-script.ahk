; The script a thread of the v2-H runs when the `Wait` of `NewThread` is
; the default: the library puts `SetEvent(<handle>)` before it, so this
; script must not begin with a directive, and the line number of its first
; statement tells whether that line was put there.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
FileAppend("line=" A_LineNumber "`n", out)
Sleep 800
FileAppend("after the sleep`n", out)
