#NoTrayIcon
; The smoke of the launcher with a window: a gui of the v1-H lives for a
; second and a half on the desktop of the probe. The watcher of the probe
; desktop must see it, and the watcher of the interactive desktop must not.
out = %A_ScriptDir%\smoke-v1b.txt
Gui, Show, w200 h100, The Title Of The Probe
Sleep 1500
Gui, Destroy
FileAppend, done`n, %out%
ExitApp
