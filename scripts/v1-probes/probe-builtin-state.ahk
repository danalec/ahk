; The state of the settings as the built-in variables of the v1 see it.
;
; The answer of this probe is `probe-builtin-state.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
out .= "start=" A_BatchLines "|" A_FormatFloat "|" A_FormatInteger "|" A_TitleMatchMode "|" A_TitleMatchModeSpeed "`n"

SetBatchLines, 5
out .= "batch5=" A_BatchLines "`n"
SetBatchLines, 5ms
out .= "batch5ms=" A_BatchLines "`n"
SetBatchLines, 0
out .= "batch0=" A_BatchLines "`n"
SetBatchLines, 0ms
out .= "batch0ms=" A_BatchLines "`n"
SetBatchLines, abcms
out .= "batchabcms=" A_BatchLines "`n"
SetBatchLines, 5msx
out .= "batch5msx=" A_BatchLines "`n"
SetBatchLines, 10 MS
out .= "batch10spaceMS=" A_BatchLines "`n"

SetFormat, Float, 0.3
out .= "fmt03=" A_FormatFloat "|" A_FormatInteger "`n"
SetFormat, Float, 0
out .= "fmt0=" A_FormatFloat "`n"
SetFormat, Float, 0.
out .= "fmt0dot=" A_FormatFloat "`n"
SetFormat, Float, .3
out .= "fmtdot3=" A_FormatFloat "`n"
SetFormat, Float, 006.2
out .= "fmt006p2=" A_FormatFloat "`n"
SetFormat, Float, 6.2
out .= "fmt62=" A_FormatFloat "`n"
SetFormat, Float, -6.2
out .= "fmtneg62=" A_FormatFloat "`n"
SetFormat, Float, 0.6f
out .= "fmt06f=" A_FormatFloat "`n"
SetFormat, Float, 0.6e
out .= "fmt06e=" A_FormatFloat "`n"
SetFormat, Float, 0.6E
out .= "fmt06E=" A_FormatFloat "`n"
SetFormat, Integer, h
out .= "int_h=" A_FormatInteger "`n"
SetFormat, Integer, d
out .= "int_d=" A_FormatInteger "`n"
SetFormat, Integer, H
out .= "int_H=" A_FormatInteger "`n"

SetTitleMatchMode, 2
out .= "tmm2=" A_TitleMatchMode "|" A_TitleMatchModeSpeed "`n"
SetTitleMatchMode, RegEx
out .= "tmmre=" A_TitleMatchMode "|" A_TitleMatchModeSpeed "`n"
SetTitleMatchMode, Fast
out .= "tmmfast=" A_TitleMatchMode "|" A_TitleMatchModeSpeed "`n"
SetTitleMatchMode, Slow
out .= "tmmslow=" A_TitleMatchMode "|" A_TitleMatchModeSpeed "`n"

CoordMode, Mouse, Window
CoordMode, Pixel, Client
CoordMode, ToolTip, Screen
CoordMode, Menu, Window
CoordMode, Caret, Client
out .= "coord=" A_CoordModeCaret "|" A_CoordModeMenu "|" A_CoordModeMouse "|" A_CoordModePixel "|" A_CoordModeToolTip "`n"

SetRegView, 32
out .= "reg32=" A_RegView "`n"
SetRegView, 64
out .= "reg64=" A_RegView "`n"
SetRegView, Default
out .= "regdef=" A_RegView "`n"

SetKeyDelay, 15, 20
out .= "key1=" A_KeyDelay "|" A_KeyDuration "`n"
SetKeyDelay, 25, 30, Play
out .= "key2=" A_KeyDelayPlay "|" A_KeyDurationPlay "`n"
SetMouseDelay, 7
out .= "mouse=" A_MouseDelay "|" A_MouseDelayPlay "`n"
SetMouseDelay, 9, Play
out .= "mouseplay=" A_MouseDelayPlay "`n"
SetWinDelay, 11
out .= "win=" A_WinDelay "`n"
SetControlDelay, 12
out .= "control=" A_ControlDelay "`n"
SetDefaultMouseSpeed, 3
out .= "speed=" A_DefaultMouseSpeed "`n"
SendLevel, 2
out .= "sendlevel=" A_SendLevel "`n"
SetStoreCapsLockMode, Off
out .= "caps=" A_StoreCapsLockMode "`n"
AutoTrim, Off
out .= "autotrim=" A_AutoTrim "`n"
StringCaseSense, Locale
out .= "case=" A_StringCaseSense "`n"
ListLines, Off
out .= "listlines=" A_ListLines "`n"

FileAppend, %out%, %A_ScriptDir%\probe-builtin-state.txt
ExitApp
