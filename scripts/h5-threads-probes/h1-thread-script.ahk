#NoTrayIcon
#Persistent
; The script the thread of the v1-H runs: the text `AhkThread` is given.
; It writes what it sees to the file of its first parameter and then stays
; alive, so that the thread the script made can be asked things.
;
; `A_ThreadID` is not a variable of the v1-H (the contract of the fork puts
; it in the h2 alone): the line below writes what the v1 answers for it.
out = %1%
if (out = "")
    out = %A_ScriptDir%\probe-h1-thread-in.txt
FileDelete, %out%
ostid := DllCall("GetCurrentThreadId")
zz := 5
FileAppend, thread: version=%A_AhkVersion%`n, %out%
FileAppend, thread: scriptname=[%A_ScriptName%]`n, %out%
FileAppend, thread: scriptdir=[%A_ScriptDir%]`n, %out%
FileAppend, thread: scriptfullpath=[%A_ScriptFullPath%]`n, %out%
FileAppend, thread: hwnd=%A_ScriptHwnd%`n, %out%
FileAppend, thread: A_ThreadID=[%A_ThreadID%]`n, %out%
FileAppend, thread: ostid=%ostid%`n, %out%
FileAppend, thread: 1=[%1%] 2=[%2%] 3=[%3%] 0=[%0%]`n, %out%
FileAppend, thread: workingdir=[%A_WorkingDir%]`n, %out%
Sleep 200
FileAppend, thread: after the sleep`n, %out%

f(a, b) {
    return a "|" b
}

mylabel:
FileAppend, thread: the label ran`n, %out%
return
