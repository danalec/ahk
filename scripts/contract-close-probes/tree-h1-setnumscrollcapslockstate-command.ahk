#NoTrayIcon
; `SetNumScrollCapsLockState` written as a command, inside a function that is never called: the answer is the load, and the command never runs.
out := A_ScriptDir "\tree-h1-setnumscrollcapslockstate-command.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
probe() {
    SetNumScrollCapsLockState, On
}
ExitApp
