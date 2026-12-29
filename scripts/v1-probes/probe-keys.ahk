; The names, virtual keys and scan codes of the v1: `GetKeyName`, `GetKeyVK`
; and `GetKeySC`.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`globaldata.cpp`, `g_key_to_vk` and `g_key_to_sc`; `keyboard_mouse.h`,
; `SC_*`; `keyboard_mouse.cpp`, `TextToVK`, `TextToSC`, `TextToVKandSC`,
; `vk_to_sc`, `sc_to_vk` and `GetKeyName`):
; - the table of the names has the aliases of the v1 (`Esc`, `Return`,
;   `Del`, `Ins`, `LCtrl`) and the names it does not know answer the empty
;   text and zero (`Win` and `PrtSc` are not keys of the v1);
; - the keys that share a virtual key with a key of the number pad are
;   handled by the scan code (`Delete` is 0x153 and `Insert` is 0x152);
; - the scan code of the extended keys carries the flag 0x100, and the
;   virtual key of a scan code is asked of the machine (`MapVirtualKey`);
; - `vkXX` and `scXX` are hexadecimal, cut to the byte or the word of the
;   source, and `vkXXscYY` names both.
;
; The answer of this probe is `probe-keys.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-keys.txt
out := ""
names := ["a", "A", "1", "Space", "Return", "Enter", "Esc", "Escape", "BS", "Backspace", "Del", "Delete", "Ins", "Insert", "Ctrl", "Control", "LControl", "LCtrl", "LWin", "RWin", "Win", "PrtSc", "PrintScreen", "NumpadIns", "NumpadEnter", "Joy1", "Joy32", "2Joy1", "17Joy1", "JoyX", "JoyName", "vk41", "VK41", "vk0x41", "vkFF", "vk100", "vk00", "sc01E", "SC01e", "sc0x01E", "sc001", "sc000", "sc056", "sc055", "sc11E", "sc11F", "scF01", "scF02", "-", "=", "[", "]", ";", Chr(39), Chr(96), Chr(92), ",", ".", "/", " ", "?", "!", "@", "Tab", "CapsLock", "NumLock", "Numlock", "ScrollLock", "F1", "F24", "F25", "LButton", "RButton", "WheelUp", "WheelDown", "WheelLeft", "WheelRight", "AppsKey", "CtrlBreak", "Pause", "Break", "Help", "Sleep", "Launch_Media", "Media_Play_Pause", "vk0D", "vk2E", "vk2D", "vk21", "vk24", "vk2C", "vk0", "vk", "vk-1", "vk 41", "VK41SC01E", "vk41sc01e", "vk41sc01eZZ", "vk41zz", "sc153", "sc152", "sc147", "sc14F", "sc11C", "sc1FF", "scFF", "sc-1", "sc", "SC 01E", "sc0x1E", "SC01E", "sc01ezz", " a "]
for i, n in names {
    out .= i "=" n "|" GetKeyName(n) "|" GetKeyVK(n) "|" GetKeySC(n) "`n"
}
out .= "newline=" GetKeyName(Chr(10)) "|" GetKeyVK(Chr(10)) "|" GetKeySC(Chr(10)) "`n"
FileAppend, %out%, %A_ScriptDir%\probe-keys.txt
ExitApp
