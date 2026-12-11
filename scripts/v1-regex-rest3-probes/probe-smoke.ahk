#NoTrayIcon
p := "\p{L}"
hay := "abc"
pos := RegExMatch(hay, p, ov)
FileAppend, % "RESULT|pos=" pos "|ov=" ov "`n", *
ExitApp
