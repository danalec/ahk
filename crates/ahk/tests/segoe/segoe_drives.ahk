#Requires AutoHotkey v2.0
#Include %A_LineFile%\..\SegoeStr.ahk
#SingleInstance

DrvLst := ""
Loop Parse DriveGetList("FIXED")
    Drv := A_LoopField ":"
  , DrvLst .= Format("{} {:-11} {:08X}`n", Drv, DriveGetLabel(Drv), DriveGetSerial(Drv))

MsgBox( DrvLst "`n`n" SegoeStr("1:" StrReplace(DrvLst, A_Space, Chr(0x2007))), "Normal vs Monospace" )
