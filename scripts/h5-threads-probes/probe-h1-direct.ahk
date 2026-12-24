#NoTrayIcon
; The names of the phase H5 called directly on the release of the v1-H,
; without the library included by hand: the release carries the library in
; its resources, so the question is whether the resolver of the script
; finds `AhkThread` and `AhkExported` there.
out := A_ScriptDir "\probe-h1-direct.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
t := AhkThread("#Persistent`n#NoTrayIcon", "", 0)
log("direct AhkThread: isobject=" (IsObject(t) ? "yes" : "no") " hThread=" (t.HasKey("hThread") ? t.hThread : "absent") " ready=" t.ahkReady())
Sleep 400
log("direct AhkThread: hwnd=[" t.ahkgetvar("A_ScriptHwnd", 0, 0) "] version=[" t.ahkgetvar("A_AhkVersion", 0, 0) "]")
log("direct AhkThread: terminate=" t.ahkTerminate(0))
e := AhkExported()
log("direct AhkExported: isobject=" (IsObject(e) ? "yes" : "no"))
for key, value in e
    log("exported key=[" key "] object=" (IsObject(value) ? "yes" : "no"))
log("direct AhkExported: ahkgetvar A_AhkVersion=[" e.ahkgetvar("A_AhkVersion", 0, 0) "]")
log("direct AhkExported: ahkReady=" (e.HasKey("ahkReady") ? e.ahkReady() : "absent"))
ExitApp
