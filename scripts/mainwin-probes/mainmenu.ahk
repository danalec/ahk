#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
Sleep 1500
h := A_ScriptHwnd
hm := DllCall("user32\GetMenu", "Ptr", h, "Ptr")
out := "menu=" (menu != 0) "`n"
if hm {
    n := DllCall("user32\GetMenuItemCount", "Ptr", hm, "Int")
    out .= "top=" n "`n"
    Loop n {
        i := A_Index - 1
        buf := Buffer(512, 0)
        DllCall("user32\GetMenuStringW", "Ptr", hm, "UInt", i, "Ptr", buf, "Int", 256, "UInt", 0x400)
        top := StrGet(buf, "UTF-16")
        sub := DllCall("user32\GetSubMenu", "Ptr", hm, "Int", i, "Ptr")
        out .= "[" top "]`n"
        if sub {
            m := DllCall("user32\GetMenuItemCount", "Ptr", sub, "Int")
            Loop m {
                j := A_Index - 1
                b2 := Buffer(512, 0)
                DllCall("user32\GetMenuStringW", "Ptr", sub, "UInt", j, "Ptr", b2, "Int", 256, "UInt", 0x400)
                id := DllCall("user32\GetMenuItemID", "Ptr", sub, "Int", j, "UInt")
                out .= "  " StrGet(b2, "UTF-16") " id=" id "`n"
            }
        }
    }
}
FileAppend out, "*"
ExitApp

