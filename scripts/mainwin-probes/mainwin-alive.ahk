#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
h := A_ScriptHwnd
if FileExist(A_ScriptDir "\mainwin-alive.hwnd")
    FileDelete A_ScriptDir "\mainwin-alive.hwnd"
FileAppend String(h), A_ScriptDir "\mainwin-alive.hwnd"
Loop {
  Sleep 200
}
