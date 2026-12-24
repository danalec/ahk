#Requires AutoHotkey
#SingleInstance
; The hotkeys that go to the hook of the keyboard: the combinations that
; another program of the machine owns (`#e` is the one of the Explorer), and
; the one that fires when the key goes up. The answer is the file that
; `AHK_PROBE_LOG` names (`hook-probe.py` names it).
;
;   hook-probe.py hook-keys.ahk official Win+e Ctrl+Alt+e Ctrl+e {F9} Ctrl+q
thelog := EnvGet("AHK_PROBE_LOG")
FileAppend("start`n", thelog)
#e::FileAppend("#e`n", thelog)
^!e::FileAppend("^!e`n", thelog)
^e::FileAppend("^e`n", thelog)
F9::FileAppend("F9`n", thelog)
^q up::FileAppend("^q up`n", thelog)
