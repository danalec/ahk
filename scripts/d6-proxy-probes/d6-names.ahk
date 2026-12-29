#NoTrayIcon
; The names of D6 on the release of the v2-H, read without any library
; included by hand, and the two directions of `ObjShare` in one process.
; Every answer is written as it is measured, so that a refusal or a hang
; leaves the lines before it in the file.
out := A_ScriptDir "\d6-names.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

class D6Thing {
    zz := 5
    Call(a, b) => "called " a "|" b
    Add(n) => this.zz + n
}

theThing := D6Thing()

log("main: version=" A_AhkVersion)
for name in ["ObjShare", "ThreadObj", "NewThread", "getvar", "ahkExec", "addScript", "FindFunc", "FindLabel", "CriticalSection", "A_ParentThread", "A_ThreadID", "A_MainThreadID"] {
    try {
        value := %name%
        log(name ": read -> type=" Type(value))
    } catch as e {
        log(name ": read failed -> " e.Message)
    }
}
log("main: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)

; The first direction of ObjShare: an object goes in.
try {
    n := ObjShare(theThing)
    log("ObjShare(object) -> type=" Type(n) " isobject=" (IsObject(n) ? 1 : 0) " number=" (n is Number ? n : "(not a number)"))
} catch as e {
    log("ObjShare(object) failed -> " e.Message)
    n := 0
}
; The second direction: the number that came out goes in.
if (n is Number) {
    try {
        o := ObjShare(n)
        log("ObjShare(number) -> type=" Type(o) " isobject=" (IsObject(o) ? 1 : 0))
        try log("  the proxy reads .zz -> " o.zz)
        catch as e2
            log("  the proxy read of .zz failed -> " e2.Message)
        try log("  the proxy reads .nosuch -> " o.nosuch)
        catch as e3
            log("  the proxy read of .nosuch failed -> " e3.Message)
        try log("  the proxy calls .Call(1,2) -> " o.Call("1", "2"))
        catch as e4
            log("  the proxy call of .Call failed -> " e4.Message)
        try log("  the proxy calls .Add(3) -> " o.Add(3))
        catch as e5
            log("  the proxy call of .Add failed -> " e5.Message)
        try {
            o.zz := 9
            log("  the proxy wrote .zz := 9 and the object reads " theThing.zz)
        } catch as e6 {
            log("  the proxy write of .zz failed -> " e6.Message)
        }
        try log("  the proxy concatenated -> " "x" o)
        catch as e7
            log("  the proxy concatenated failed -> " e7.Message)
        try log("  the proxy type -> " Type(o))
        catch as e8
            log("  the proxy type failed -> " e8.Message)
        try {
            keys := ""
            for key, value in o
                keys .= "[" key "]"
            log("  the keys of the proxy -> " keys)
        } catch as e9 {
            log("  the keys of the proxy failed -> " e9.Message)
        }
    } catch as e {
        log("ObjShare(number) failed -> " e.Message)
    }
}
ExitApp
