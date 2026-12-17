#NoTrayIcon
; The counter of the page of `CriticalObject` on the release of the v2-H:
; four threads, one million increments each, with the critical section
; locked by hand. The wait for the threads is bounded: the probe never waits
; for ever.
out := A_ScriptDir "\probe-h2-counter.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
shared := CriticalObject({count: 0})
p1 := CriticalObject(shared, 1)
p2 := CriticalObject(shared, 2)
log("pointers obj=" p1 " cs=" p2)
script := "obj := CriticalObject(" p1 "," p2 ")`nlpCS := CriticalObject(obj, 2)`nloop 1000000`n  EnterCriticalSection(lpCS), obj.count++, LeaveCriticalSection(lpCS)"
threads := []
loop 4
    threads.Push(NewThread(script, "", "", 0))
loop 600 {
    alive := 0
    for t in threads
        alive += t.ahkReady()
    if !alive
        break
    Sleep(100)
}
log("count=" shared.count)
log("end")
ExitApp
