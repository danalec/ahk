; FormatTime of the v1: the letters of the format, and the three names that
; are the formats of the machine of the user: ShortDate, LongDate and Time.
;
; Measured on the binary of v1.1.37.02: the 2nd of January of 2024 at
; 03:04:05 is 2024-01-02 03:04:05; ShortDate is 1/2/2024, LongDate is
; Tuesday, January 2, 2024 and Time is 3:04 AM on an en-US machine; YDay is
; 2, WDay is 3 and YWeek is 202401.
;
; The answer of this probe is `probe-formattime.txt` next to it.

t := 20240102030405
FormatTime, f1, %t%, yyyy-MM-dd HH:mm:ss
FormatTime, f2, %t%, ShortDate
FormatTime, f3, %t%, LongDate
FormatTime, f4, %t%, Time
FormatTime, f5, %t%, YDay
FormatTime, f6, %t%, WDay
FormatTime, f7, %t%, YWeek
FormatTime, f8, %t%, MMMM d, yyyy dddd
out := "f1=" f1 "`nf2=" f2 "`nf3=" f3 "`nf4=" f4 "`n"
out .= "f5=" f5 " f6=" f6 " f7=" f7 "`n"
out .= "f8=" f8 "`n"
FileAppend, %out%, %A_ScriptDir%/probe-formattime.txt
ExitApp
