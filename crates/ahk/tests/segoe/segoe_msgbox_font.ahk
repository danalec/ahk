#Requires AutoHotkey v2.0
#Include %A_LineFile%\..\SegoeStr.ahk
; error: cuts off after unicode heart
;SegText := SegoeStr("3:I \U:0x1F49C\ \A:A\3:uto\A:H\3:ot\A:K\3:ey")
; works
SegText := SegoeStr("\A:A\3:uto\A:H\3:ot\A:K\3:ey")
; pad text so control fits new larger font
Pad := "`n                                        `n"
MsgBox(SegText, "Test 1") ; incorrect A
hFont := DllCall("CreateFont", "Int", -20, "Int", 0, "Int", 0, "Int", 0, "Int", 400, "UInt", 0, "UInt", 0, "UInt", 0, "UInt", 1, "UInt", 0, "UInt", 0, "UInt", 0, "UInt", 0, "Str", "Segoe UI Symbol", "Ptr")
SetTimer(ChangeFontTimer, 1)
MsgBox(SegText Pad, "Test 2") ; correct A
SetTimer(ChangeFontTimer, 0)
if hFont
    DllCall("DeleteObject", "Ptr", hFont)
ExitApp

ChangeFontTimer() {
    global hFont
    static WM_SETFONT := 0x0030
    if hWnd := DllCall("FindWindow", "Str", "#32770", "Ptr", 0, "Ptr")
        if hStatic := DllCall("FindWindowEx", "Ptr", hWnd, "Ptr", 0, "Str", "Static", "Ptr", 0, "Ptr")
        {
            DllCall("SendMessage", "Ptr", hStatic, "UInt", WM_SETFONT, "Ptr", hFont, "Ptr", 1)
            SetTimer(ChangeFontTimer, 0)
        }
}
