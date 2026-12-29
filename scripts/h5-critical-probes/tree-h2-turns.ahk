#NoTrayIcon
; The turn-taking probe of `CriticalSection` on the tree under the h2: the
; main thread and one thread of the tree take the section five times each
; and raise a counter that lives in a file while they hold it. The wait for
; the thread is bounded.
out := A_ScriptDir "\tree-h2-turns.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

path := A_ScriptDir "\tree-h2-turns-counter.txt"
if FileExist(path)
    FileDelete(path)
FileAppend("0", path)
cs := CriticalSection()
log("cs -> " cs)
script := "cs := A_Args[1]`npath := A_Args[2]`nloop 5 {`n  EnterCriticalSection(cs)`n  n := Integer(FileRead(path))`n  Sleep(20)`n  FileDelete(path)`n  FileAppend(n + 1, path)`n  LeaveCriticalSection(cs)`n  Sleep(5)`n}"
t := NewThread(script, cs " " path, "", 0)
loop 5 {
    EnterCriticalSection(cs)
    n := Integer(FileRead(path))
    Sleep(20)
    FileDelete(path)
    FileAppend(n + 1, path)
    LeaveCriticalSection(cs)
    Sleep(5)
}
loop 600 {
    if !t.ahkReady()
        break
    Sleep(100)
}
log("count -> " FileRead(path))
log("end")
ExitApp
