#Requires AutoHotkey v1.1
; A timer makes the script persistent: the auto-execute section sets the timer
; and ends at the Return, and the script keeps running to serve the timer.
SetTimer, the_timer, 1000
Return
the_timer:
Return
