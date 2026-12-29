; probe-showmode: the show mode of the Gui Show, measured on the v1.
; The v1 default show mode is SW_SHOWNORMAL (script_gui.cpp): it activates the
; window and restores it when it is minimized. The NA / NoActivate show the
; window without making it the active one. The answer is probe-showmode.txt.
DetectHiddenWindows, On
SetTitleMatchMode, 2
out := ""

Gui, SM: +ToolWindow +hwndHSM
Gui, SM: Add, Text,, the show mode probe
Gui, SM: Show, x50 y50 w200 h80, ShowMode Probe 7731
Sleep, 250
; the negative control of the NA / NoActivate below: a plain Show makes the
; window the active one, so their "no" is a real difference and not a trivial pass.
fg0 := WinExist("A")
out .= "00 plain Show the active is the new window = " (fg0 = HSM ? "yes" : "no") "`n"

; minimize, then Show again: does the Show restore the window?
WinMinimize, ShowMode Probe 7731
Sleep, 250
WinGet, mm1, MinMax, ShowMode Probe 7731
Gui, SM: Show
Sleep, 250
WinGet, mm2, MinMax, ShowMode Probe 7731
out .= "01 minimized before the re-Show = " mm1 "`n"
out .= "02 the state after the re-Show = " mm2 "`n"

; NoActivate: the window must not become the active one.
Gui, SM2: +ToolWindow +hwndHSM2
Gui, SM2: Add, Text,, the noactivate probe
Gui, SM2: Show, NoActivate x80 y80 w200 h80, ShowMode NA 7731
Sleep, 250
fg := WinExist("A")
out .= "03 NoActivate the active is the new window = " (fg = HSM2 ? "yes" : "no") "`n"

; NA (the short form)
Gui, SM3: +ToolWindow +hwndHSM3
Gui, SM3: Add, Text,, the na probe
Gui, SM3: Show, NA x110 y110 w200 h80, ShowMode NAshort 7731
Sleep, 250
fg := WinExist("A")
out .= "04 NA the active is the new window = " (fg = HSM3 ? "yes" : "no") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-showmode.txt
Gui, SM: Destroy
Gui, SM2: Destroy
Gui, SM3: Destroy
ExitApp
