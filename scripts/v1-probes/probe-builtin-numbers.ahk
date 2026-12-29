; Built-in variables of the v1 and SetFormat: most of the numbers are text
; and do not follow the format, while the screen size, the event info, the
; tick count, the idle times and the critical level are numbers that do.
;
; Measured on the binary of v1.1.37.02 under `SetFormat, Integer, H` with
; the values printed after the format returns to "D":
; - Text: A_PtrSize "8", A_IsUnicode "1", A_IsAdmin "0", A_LastError "0",
;   A_ScreenDPI "96", A_KeyDelay "10", A_TitleMatchMode "1", A_IsCritical
;   "0" (and "0x10" after Critical, On), A_IsSuspended "0",
;   A_IconHidden "0", A_HotkeyInterval empty, A_TimeSincePriorHotkey "-1",
;   the initial ErrorLevel "0".
; - Numbers: A_ScreenWidth "0xF00", A_EventInfo "0x0".
;
; The answer of this probe is `probe-builtin-numbers.txt` next to it.

#Requires AutoHotkey v1.1
SetFormat, Integer, H
p := A_PtrSize
u := A_IsUnicode
adm := A_IsAdmin
le := A_LastError
dpi := A_ScreenDPI
kd := A_KeyDelay
tm := A_TitleMatchMode
c0 := A_IsCritical
sus := A_IsSuspended
hid := A_IconHidden
hki := A_HotkeyInterval
tsp := A_TimeSincePriorHotkey
err := ErrorLevel
ev := A_EventInfo
w := A_ScreenWidth
Critical, On
c1 := A_IsCritical
Critical, Off
SetFormat, Integer, D
FileAppend, % "p=" p " u=" u " adm=" adm " le=" le " dpi=" dpi " kd=" kd " tm=" tm " c0=" c0 " sus=" sus " hid=" hid " hki=[" hki "] tsp=" tsp " err=" err " ev=" ev " w=" w " c1=" c1 "`n", %A_ScriptDir%/probe-builtin-numbers.txt
ExitApp
