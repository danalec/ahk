; Hotkey of the v1 and UseErrorLevel: the option of the command is not an
; option of the hotkey, and the codes are literal texts that SetFormat
; does not touch.
;
; Measured on the binary of v1.1.37.02: under `SetFormat, Integer, H`,
; `Hotkey, #!F11, SomeLabel, UseErrorLevel` registers the hotkey and
; leaves "0"; `Hotkey, invalid++key, SomeLabel, UseErrorLevel` leaves "2";
; `Hotkey, #!F10, Off, UseErrorLevel` leaves "5".
;
; The answer of this probe is `probe-hotkey-errorlevel.txt` next to it.

#Requires AutoHotkey v1.1
SetFormat, Integer, H
Hotkey, #!F11, SomeLabel, UseErrorLevel
SetFormat, Integer, D
y := ErrorLevel
SetFormat, Integer, H
Hotkey, invalid++key, SomeLabel, UseErrorLevel
SetFormat, Integer, D
z := ErrorLevel
SetFormat, Integer, H
Hotkey, #!F10, Off, UseErrorLevel
SetFormat, Integer, D
w := ErrorLevel
FileAppend, % "ok=" y " badkey=" z " off=" w "`n", %A_ScriptDir%/probe-hotkey-errorlevel.txt
ExitApp
SomeLabel:
return
