; the groups of windows of the v1, measured against the binary of the
; v1.1.37.02
;
; The answer of this probe is the file `probe-wingroup.txt` next to it.
;
; Two windows are made, and the groups are asked about them with the
; commands of the family: the `ahk_group` criterion of a title, the match
; mode of the moment of the use, the text and the exclusions of a
; specification, the count, the list, the activation, the label and the
; close.
;
; The syntax of the v1 is `GroupAdd, GroupName, WinTitle, WinText, Label,
; ExcludeTitle, ExcludeText`: the label is the fourth parameter.

#NoEnv
SetBatchLines, -1
out := ""
visited := ""

W(title) {
	IfWinExist, %title%
		return "yes"
	return "no"
}
N(h, h1, h2) {
	if (h = 0)
		return "none"
	if (h = h2)
		return "the top one"
	if (h = h1)
		return "the bottom one"
	return "another one"
}
; The group of the class is written before the window is there: the
; specification is kept and not the window.
GroupAdd, ByClass, ahk_class AutoHotkeyGUI
GroupAdd, OnlyTwo, AHK Group Two 7731
GroupAdd, WithText, AHK Group One 7731, the first one
GroupAdd, WithOtherText, AHK Group One 7731, no such text
GroupAdd, Excluded, AHK Group One 7731, , , AHK Group One 7731
GroupAdd, ExcludedOther, AHK Group One 7731, , , AHK Group Two 7731
GroupAdd, ExcludedText, AHK Group One 7731, , , , the second one
GroupAdd, Both, AHK Group One 7731
GroupAdd, Both, AHK Group Two 7731
GroupAdd, Both, AHK Group One 7731
GroupAdd, MYCase, ahk_class AutoHotkeyGUI
GroupAdd, WithLabel, AHK No Such Window 7731, , TheLabel
GroupAdd, NoLabel, AHK No Such Window 7731
GroupAdd, EveryOne
GroupAdd, NoSpecification
GroupAdd,	Tabbed, AHK Group One 7731
SetTitleMatchMode, 2
GroupAdd, UseMode, Group One

Gui, One: +ToolWindow +hwndH1
Gui, One: Add, Text,, the first one
Gui, One: Show, x40 y40 w200 h80, AHK Group One 7731
Gui, Two: +ToolWindow +hwndH2
Gui, Two: Add, Text,, the second one
Gui, Two: Show, x60 y60 w200 h80, AHK Group Two 7731
Sleep, 300
SetTitleMatchMode, 1

out .= "01 ahk_group ByClass = " W("ahk_group ByClass") "`n"
out .= "04 ahk_group WithText = " W("ahk_group WithText") "`n"
out .= "05 ahk_group WithOtherText = " W("ahk_group WithOtherText") "`n"
out .= "06 ahk_group Excluded = " W("ahk_group Excluded") "`n"
out .= "07 ahk_group ExcludedOther = " W("ahk_group ExcludedOther") "`n"
out .= "08 ahk_group ExcludedText = " W("ahk_group ExcludedText") "`n"
out .= "09 ahk_group NoSuchGroup = " W("ahk_group NoSuchGroup") "`n"
out .= "10 AHK_GROUP ByClass (the case of the criterion) = " W("AHK_GROUP ByClass") "`n"
out .= "11 ahk_group  ByClass (two spaces) = " W("ahk_group  ByClass") "`n"
out .= "12 ahk_group mycase (the case of the group) = " W("ahk_group mycase") "`n"
out .= "13 ahk_group ByClass ahk_class Notepad = " W("ahk_group ByClass ahk_class Notepad") "`n"
out .= "14 ahk_group ByClass ahk_class AutoHotkeyGUI = " W("ahk_group ByClass ahk_class AutoHotkeyGUI") "`n"
out .= "15 the title before the group (no window has it) = " W("zzz ahk_group ByClass") "`n"
out .= "16 ahk_group (no name) = " W("ahk_group") "`n"
out .= "17 ahk_group EveryOne (no criteria) = " W("ahk_group EveryOne") "`n"
out .= "18 ahk_group UseMode (added in the mode 2, used in the mode 1) = " W("ahk_group UseMode") "`n"
SetTitleMatchMode, 2
out .= "19 ahk_group UseMode (used in the mode 2) = " W("ahk_group UseMode") "`n"
out .= "39 a tab after the comma of the GroupAdd = " W("ahk_group Tabbed") "`n"
SetTitleMatchMode, 1
WinGet, n, Count, ahk_group Both
out .= "20 WinGet Count ahk_group Both (the same spec twice) = " n "`n"
WinGet, list, List, ahk_group Both
out .= "21 WinGet List ahk_group Both = " list "`n"
WinGetTitle, t, ahk_group Both
out .= "22 WinGetTitle ahk_group Both = " (t = "AHK Group Two 7731" ? "the top one" : (t = "AHK Group One 7731" ? "the bottom one" : "[" t "]")) "`n"
WinGetClass, t, ahk_group Both
out .= "23 WinGetClass ahk_group Both = " t "`n"
e := WinExist("ahk_group ByClass")
out .= "24 WinExist(expression ahk_group ByClass) = " N(e, H1, H2) "`n"
WinGet, n, Count, ahk_group ByClass
out .= "25 WinGet Count ahk_group ByClass = " n "`n"
WinGet, n, Count, ahk_group NoLabel
out .= "26 WinGet Count ahk_group NoLabel = " n "`n"
WinActivate, ahk_group WithText
Sleep, 150
IfWinActive, ahk_group WithText
	out .= "27 WinActivate ahk_group WithText, then IfWinActive ahk_group WithText = yes`n"
else
	out .= "27 WinActivate ahk_group WithText, then IfWinActive ahk_group WithText = no`n"
WinActivate, AHK Group Two 7731
Sleep, 150
GroupDeactivate, OnlyTwo
Sleep, 150
IfWinActive, AHK Group Two 7731
	out .= "28 GroupDeactivate OnlyTwo leaves the group = no`n"
else
	out .= "28 GroupDeactivate OnlyTwo leaves the group = yes`n"

WinActivate, AHK Group Two 7731
Sleep, 100
GroupActivate, NoSpecification
out .= "40 GroupActivate of a group with no specification: ErrorLevel = " ErrorLevel "`n"
GroupActivate, NoSuchGroupAtAll
out .= "41 GroupActivate of a group nobody added: ErrorLevel = " ErrorLevel "`n"
GroupActivate, NoLabel
out .= "29 GroupActivate NoLabel (no window): ErrorLevel = " ErrorLevel "`n"
GroupActivate, WithLabel
out .= "30 GroupActivate WithLabel (no window): ErrorLevel = " ErrorLevel ", the label ran = " (InStr(visited, "L") ? "yes" : "no") "`n"
WinActivate, AHK Group Two 7731
Sleep, 100
GroupActivate, Both
Sleep, 150
out .= "31 GroupActivate Both (the top one is in front) = " N(ErrorLevel, H1, H2) "`n"
GroupActivate, Both
Sleep, 150
out .= "32 GroupActivate Both again = " N(ErrorLevel, H1, H2) "`n"
GroupActivate, Both
Sleep, 150
out .= "33 GroupActivate Both a third time = " N(ErrorLevel, H1, H2) "`n"
WinActivate, zzz no such window 7731
Sleep, 100
GroupActivate, Both
Sleep, 150
out .= "34 GroupActivate Both (no member is in front) = " N(ErrorLevel, H1, H2) "`n"

WinClose, ahk_group Both
Sleep, 300
n := 0
WinGet, n, Count, ahk_class AutoHotkeyGUI
out .= "35 WinClose ahk_group Both leaves of the class = " n "`n"

Gui, Three: +ToolWindow +hwndH3
Gui, Three: Add, Text,, the first one again
Gui, Three: Show, x40 y40 w200 h80, AHK Group One 7731
Gui, Four: +ToolWindow +hwndH4
Gui, Four: Add, Text,, the second one again
Gui, Four: Show, x60 y60 w200 h80, AHK Group Two 7731
Sleep, 300
GroupClose, Both
Sleep, 300
WinGet, n, Count, ahk_class AutoHotkeyGUI
out .= "36 GroupClose Both leaves of the class = " n "`n"

FileAppend, %out%, %A_ScriptDir%\probe-wingroup.txt
Gui, One: Destroy
Gui, Two: Destroy
Gui, Three: Destroy
Gui, Four: Destroy
ExitApp

TheLabel:
visited .= "L"
return
