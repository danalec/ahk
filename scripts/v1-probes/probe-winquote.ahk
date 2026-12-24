; the quotes of a literal title in the window family of the v1, measured
; against the binary of the v1.1.37.02
;
; The answer of this probe is the file `probe-winquote.txt` next to it.
;
; Two windows are made: one whose title has no quote, and one whose title
; is a quoted text. Every command of the family is asked about them with
; the title written the legacy way -- bare, and in quotes -- and the
; expression way. The numbers of the machine are not printed: what is
; printed is whether the window was found.

#NoEnv
SetBatchLines, -1
out := ""

Gui, Plain: +ToolWindow
Gui, Plain: Add, Text, w180, the plain one
Gui, Plain: Show, x40 y40 w200 h80, AHK Probe Plain 7731
Gui, Quoted: +ToolWindow +hwndHQuoted
Gui, Quoted: Add, Text, w180, the quoted one
Gui, Quoted: Show, x60 y60 w200 h80, "AHK Probe Quoted 7731"
Sleep, 300

F(v) {
	if (v = "")
		return "empty"
	return "found"
}

T(v, want) {
	if (v = want)
		return "the title"
	return F(v)
}

; ---- the window whose title has no quote, the legacy title
WinGetTitle, t, AHK Probe Plain 7731
out .= "01 WinGetTitle, bare title = " T(t, "AHK Probe Plain 7731") "`n"
WinGetTitle, t, "AHK Probe Plain 7731"
out .= "02 WinGetTitle, quoted title = " T(t, "AHK Probe Plain 7731") "`n"
WinGetClass, t, AHK Probe Plain 7731
out .= "03 WinGetClass, bare title = " F(t) "`n"
WinGetClass, t, "AHK Probe Plain 7731"
out .= "04 WinGetClass, quoted title = " F(t) "`n"
WinGetText, t, AHK Probe Plain 7731
out .= "05 WinGetText, bare title = " F(t) "`n"
WinGetText, t, "AHK Probe Plain 7731"
out .= "06 WinGetText, quoted title = " F(t) "`n"
WinGet, t, Count, AHK Probe Plain 7731
out .= "07 WinGet Count, bare title = " t "`n"
WinGet, t, Count, "AHK Probe Plain 7731"
out .= "08 WinGet Count, quoted title = " t "`n"
w := "unset"
WinGetPos, x, y, w, h, AHK Probe Plain 7731
out .= "09 WinGetPos, bare title = " F(w) "`n"
w := "unset"
WinGetPos, x, y, w, h, "AHK Probe Plain 7731"
out .= "10 WinGetPos, quoted title = " F(w) "`n"
IfWinExist, AHK Probe Plain 7731
	out .= "11 IfWinExist, bare title = yes`n"
else
	out .= "11 IfWinExist, bare title = no`n"
IfWinExist, "AHK Probe Plain 7731"
	out .= "12 IfWinExist, quoted title = yes`n"
else
	out .= "12 IfWinExist, quoted title = no`n"
WinWait, AHK Probe Plain 7731,, 0
out .= "13 WinWait, bare title: ErrorLevel = " ErrorLevel "`n"
WinWait, "AHK Probe Plain 7731",, 0
out .= "14 WinWait, quoted title: ErrorLevel = " ErrorLevel "`n"
ErrorLevel := 7
WinGetTitle, t, "AHK Probe Plain 7731"
out .= "15 WinGetTitle leaves the ErrorLevel = " ErrorLevel "`n"
WinGetTitle, t, AHK Probe
out .= "16 WinGetTitle, the start of the title = " T(t, "AHK Probe Plain 7731") "`n"

; ---- the same window, the expression way and the variable
e := WinExist("AHK Probe Plain 7731")
out .= "17 WinExist(expression) = " (e ? "found" : "none") "`n"
WinGetTitle, t, % "AHK Probe Plain 7731"
out .= "18 WinGetTitle, forced expression = " T(t, "AHK Probe Plain 7731") "`n"
v := "AHK Probe Plain 7731"
WinGetTitle, t, %v%
out .= "19 WinGetTitle, the variable = " T(t, "AHK Probe Plain 7731") "`n"

; ---- the window whose title is a quoted text
WinGetTitle, t, ahk_id %HQuoted%
out .= "20 the title of the quoted window = " T(t, """AHK Probe Quoted 7731""") "`n"
WinGetTitle, t, "AHK Probe Quoted 7731"
out .= "21 WinGetTitle, the title written the way it is = " T(t, """AHK Probe Quoted 7731""") "`n"
WinGetClass, t, "AHK Probe Quoted 7731"
out .= "22 WinGetClass, the title written the way it is = " F(t) "`n"
IfWinExist, "AHK Probe Quoted 7731"
	out .= "23 IfWinExist, the title written the way it is = yes`n"
else
	out .= "23 IfWinExist, the title written the way it is = no`n"
e := WinExist("""AHK Probe Quoted 7731""")
out .= "24 WinExist(expression of the quoted text) = " (e ? "found" : "none") "`n"
WinGetTitle, t, AHK Probe Quoted 7731
out .= "25 WinGetTitle, the quoted window without the quotes = " T(t, """AHK Probe Quoted 7731""") "`n"

; ---- the groups, the move, the close and the set
GroupAdd, PlainQuoted, "AHK Probe Plain 7731"
IfWinExist, ahk_group PlainQuoted
	out .= "26 IfWinExist, the group of the quoted title = yes`n"
else
	out .= "26 IfWinExist, the group of the quoted title = no`n"
GroupAdd, PlainBare, AHK Probe Plain 7731
IfWinExist, ahk_group PlainBare
	out .= "27 IfWinExist, the group of the bare title = yes`n"
else
	out .= "27 IfWinExist, the group of the bare title = no`n"
WinMove, "AHK Probe Plain 7731",, 70, 70
WinGetPos, x, y, w, h, AHK Probe Plain 7731
out .= "28 WinMove with the quoted title: x = " x "`n"
WinSet, AlwaysOnTop, On, "AHK Probe Quoted 7731"
Sleep, 150
WinGet, ex, ExStyle, ahk_id %HQuoted%
out .= "29 WinSet AlwaysOnTop with the title of the quoted window = " ((ex & 0x8) ? "on" : "off") "`n"
WinSet, AlwaysOnTop, Off, "AHK Probe Quoted 7731"
WinClose, "AHK Probe Plain 7731"
Sleep, 200
e := WinExist("AHK Probe Plain 7731")
out .= "30 WinClose with the quoted title leaves the window = " (e ? "open" : "closed") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-winquote.txt
Gui, Plain: Destroy
Gui, Quoted: Destroy
ExitApp
