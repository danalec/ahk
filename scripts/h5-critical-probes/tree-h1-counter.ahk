#NoTrayIcon
; The counter of the page of `CriticalObject` on the tree under the h1: four
; threads, and the number of increments of each one is given on the command
; line. The wait for the threads is bounded: the probe never waits for ever.
out := A_ScriptDir "\tree-h1-counter.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}
n := A_Args.Length() ? A_Args[1] : 100000
log("version=" A_AhkVersion)
shared := CriticalObject({count: 0})
p1 := CriticalObject(shared, 1)
p2 := CriticalObject(shared, 2)
log("pointers obj=" p1 " cs=" p2)
script := "obj := CriticalObject(" p1 "," p2 ")`nlpCS := CriticalObject(obj, 2)`nLoop " n "`n{`n EnterCriticalSection(lpCS)`n obj.count++`n LeaveCriticalSection(lpCS)`n}"
threads := []
Loop 4
    threads.Push(AhkThread(script, "", 0))
Loop 600
{
    alive := 0
    Loop % threads.Length()
        alive += threads[A_Index].ahkReady()
    if (!alive)
        break
    Sleep 100
}
log("count=" shared.count)
log("end")
ExitApp
