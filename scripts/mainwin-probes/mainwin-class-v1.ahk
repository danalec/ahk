#NoEnv
h := A_ScriptHwnd
WinGetTitle, title, ahk_id %h%
FileAppend, title=%title%, *
ExitApp
