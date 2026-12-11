#NoTrayIcon
; The turn-taking probe of `CriticalSection` on the tree under the h1: the
; main thread and one thread of the tree take the section five times each
; and raise a counter that lives in a file while they hold it. The two
; values the thread needs are written in the text of its script. The wait
; for the thread is bounded.
out := A_ScriptDir "\tree-h1-turns.txt"
FileDelete, %out%
path := A_ScriptDir "\tree-h1-turns-counter.txt"
FileDelete, %path%
FileAppend, 0, %path%
cs := CriticalSection()
FileAppend, % "cs -> " cs "`n", %out%
script := "cs := " cs "`npath := """ path """`nLoop 5`n{`n EnterCriticalSection(cs)`n FileRead, n, %path%`n Sleep 20`n FileDelete, %path%`n n := n + 1`n FileAppend, %n%, %path%`n LeaveCriticalSection(cs)`n Sleep 5`n}"
t := AhkThread(script, "", 0)
Loop 5
{
    EnterCriticalSection(cs)
    FileRead, n, %path%
    Sleep 20
    FileDelete, %path%
    n := n + 1
    FileAppend, %n%, %path%
    LeaveCriticalSection(cs)
    Sleep 5
}
Loop 600
{
    if (!t.ahkReady())
        break
    Sleep 100
}
FileRead, count, %path%
FileAppend, % "count -> " count "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
