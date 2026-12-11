#NoTrayIcon
; The turn-taking probe of the page of `CriticalSection` on the release of
; the v2-H: the main thread and one thread take the critical section five
; times each, and every one of them says whether it found another thread
; inside. The wait for the thread is bounded.
out := A_ScriptDir "\probe-h2-turns.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
cs := CriticalSection()
shared := CriticalObject({inside: 0, overlaps: 0, turns: 0}, cs)
p1 := CriticalObject(shared, 1)
p2 := CriticalObject(shared, 2)
log("pointers obj=" p1 " cs=" p2 " same_cs=" (p2 = cs ? 1 : 0))
script := "cs := " p2 "`nobj := CriticalObject(" p1 "," p2 ")`nloop 5 {`n  EnterCriticalSection(cs)`n  if (obj.inside)`n    obj.overlaps := obj.overlaps + 1`n  obj.inside := 1`n  obj.turns := obj.turns + 1`n  Sleep(20)`n  obj.inside := 0`n  LeaveCriticalSection(cs)`n  Sleep(5)`n}"
t := NewThread(script, "", "", 0)
loop 5 {
    EnterCriticalSection(cs)
    if (shared.inside)
        shared.overlaps := shared.overlaps + 1
    shared.inside := 1
    shared.turns := shared.turns + 1
    Sleep(20)
    shared.inside := 0
    LeaveCriticalSection(cs)
    Sleep(5)
}
loop 600 {
    if !t.ahkReady()
        break
    Sleep(100)
}
log("turns=" shared.turns " overlaps=" shared.overlaps)
log("end")
ExitApp
