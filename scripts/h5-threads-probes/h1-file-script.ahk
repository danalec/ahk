#NoTrayIcon
#Persistent
; The script a thread of the v1-H runs when `AhkThread` is given a file
; (`IsFile` is 1): it writes what it sees to the file of its first
; parameter and stays alive.
out = %1%
if (out = "")
    out = %A_ScriptDir%\probe-h1-file-in.txt
FileDelete, %out%
ostid := DllCall("GetCurrentThreadId")
FileAppend, file thread: version=%A_AhkVersion%`n, %out%
FileAppend, file thread: scriptname=[%A_ScriptName%]`n, %out%
FileAppend, file thread: scriptfullpath=[%A_ScriptFullPath%]`n, %out%
FileAppend, file thread: scriptdir=[%A_ScriptDir%]`n, %out%
FileAppend, file thread: hwnd=%A_ScriptHwnd%`n, %out%
FileAppend, file thread: ostid=%ostid%`n, %out%
FileAppend, file thread: 1=[%1%] 2=[%2%] 0=[%0%]`n, %out%
FileAppend, file thread: A_ThreadID=[%A_ThreadID%]`n, %out%
