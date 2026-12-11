#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; The other direction of the proxy: a thread writes a global of the parent
; through `A_ParentThread`, and the parent reads what the thread wrote.
out := A_ScriptDir "\d6-write.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

pzz := 5

log("main: before")
script := FileRead(A_ScriptDir "\d6-write-script.ahk")
t := ThreadObj(script, '"' A_ScriptDir '\d6-write-in.txt"', "The Title Of The Write")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
Sleep 1200
log("main: pzz after the write of the thread -> " pzz)
name := "pnew"
try log("main: pnew after the write of the thread -> " %name%)
catch as e
    log("main: pnew was not read -> " e.Message)
log("main: the file of the thread:")
try log(FileRead(A_ScriptDir "\d6-write-in.txt"))
catch as e
    log("main: the file of the thread could not be read: " e.Message)
ExitApp
