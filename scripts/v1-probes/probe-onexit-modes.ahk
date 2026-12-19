; The mode of OnExit and OnError of the v1: the text of the second
; parameter is read with ATOI64, which skips the spaces, allows the sign
; and the hex, and stops at the first character that is not a digit.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, BIF_On and
; TokenToInt64): the mode is an int and a mode that is not -1, 0 or 1 is
; the failure "Parameter #2 invalid.".
;
; The answer of this probe is `probe-onexit-modes.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
Try {
  OnExit({}, "2abc")
  out .= "2abc=ok`n"
} Catch e {
  out .= "2abc=throw:" e.Message "`n"
}
Try {
  OnExit({}, "0x2")
  out .= "0x2=ok`n"
} Catch e {
  out .= "0x2=throw:" e.Message "`n"
}
Try {
  OnExit({}, "99999999999999999999")
  out .= "big=ok`n"
} Catch e {
  out .= "big=throw:" e.Message "`n"
}
Try {
  OnExit({}, " 1 ")
  out .= "space1=ok`n"
} Catch e {
  out .= "space1=throw:" e.Message "`n"
}
Try {
  OnExit({}, "1abc")
  out .= "1abc=ok`n"
} Catch e {
  out .= "1abc=throw:" e.Message "`n"
}

FileAppend, %out%, %A_ScriptDir%\probe-onexit-modes.txt
ExitApp
