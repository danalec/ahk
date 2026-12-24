#Requires AutoHotkey v1.1
; A_IsPersistent must be true when the script has a hotkey, even though the
; auto-execute section ends before the hotkey label. The ExitApp here is in
; the auto-execute section, so the script prints and ends at once.
FileAppend, persist=%A_IsPersistent%, *
ExitApp
^!z::Return
