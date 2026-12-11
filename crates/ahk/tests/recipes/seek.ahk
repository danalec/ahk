; The files of a folder are read, their names are split, and the file
; whose name says which one it is, is run.
;
; The recipe is the combination of the AHK_X11: the loop of the files, the
; split of the text, and the run.

Loop Files, A_ScriptDir "\*.txt"
    parts := StrSplit(A_LoopFileName, "-")
    if parts.Length > 1
        Run(A_ScriptDir "\" parts[1] ".txt")
        FileAppend(parts[1], "*")
