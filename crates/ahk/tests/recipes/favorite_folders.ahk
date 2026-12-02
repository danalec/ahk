; The favourite folders are written in an INI, read back from it, and
; the folder that is in the INI is opened.
;
; The recipe is the combination of the AHK_X11: the INI, the folders, and
; the run of a program. The INI is the one of the script, and not the one
; of the working directory: the recipe is the one of a script that a user
; carries with it.

IniWrite(A_ScriptDir, A_ScriptDir "\favorites.ini", "folders", "first")

folder := IniRead(A_ScriptDir "\favorites.ini", "folders", "first", "")

if folder != ""
    Run("explorer.exe " folder)

FileAppend(folder, "*")
