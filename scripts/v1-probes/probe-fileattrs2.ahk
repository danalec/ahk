dir := A_Temp . "\ahk-v1-fa-probe\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
p := dir . "a.txt"
FileAppend, abc, %p%
FileSetAttrib, +RH, %p%
FileGetAttrib, a, %p%
fx := FileExist(p)
ku := "kb"
sp := " K"
FileGetSize, sk, %p%, %ku%
FileGetSize, ss, %p%, %sp%
FileGetSize, sb, %p%, B
FileGetSize, sz, %p%
FileAppend, % "a=" a " fx=" fx " ku=" sk " ss=" ss " sb=" sb " b=" sz "`n", %A_ScriptDir%\probe-fileattrs2.txt
FileRemoveDir, %dir%, 1
ExitApp