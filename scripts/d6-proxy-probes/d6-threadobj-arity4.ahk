#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; The arity of `ThreadObj` on the release of the v2-H: the library declares
; three parameters (`script, cmdLine, title`), and this probe calls it with
; four. A refusal at the load leaves the line before the call in the file.
out := A_ScriptDir "\d6-threadobj-arity4.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before the call of four arguments")
t := ThreadObj("FileAppend(`"x`", `"*`")", "", "The Title", "one more")
log("main: after the call of four arguments, isobject=" (IsObject(t) ? "yes" : "no"))
ExitApp
