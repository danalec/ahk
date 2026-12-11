#Requires AutoHotkey v2.0
#Include %A_LineFile%\..\SegoeStr.ahk
; Headless examples from the SegoeStr() forum thread (autohotkey.com/r?t=139120).
MsgBox SegoeStr("7:Hello world")
MsgBox SegoeStr("Word1 \6:Word2 \Word3")
MsgBox SegoeStr("0:Word1: \6:Word2: \0:Word3:")
MsgBox SegoeStr("0:A_WinDir: |9:C:\Windows", "|")
MsgBox SegoeStr("3:I \U:0x1F49C\ \A:A\3:uto\A:H\3:ot\A:K\3:ey")
MsgBox SegoeStr("4:Great Britan \F:GB`n\4:United States \F:US`n\4:Canada \F:CA")
