; The defaults of the capture: what the official and the tree answer for
; the four properties of a fresh InputHook.
;
; The record of the measurement is in docs/corpus/hook-windows.tsv.
out := "C:\Users\danalec\AppData\Local\Temp\hook_defaults.out"
hook := InputHook()
FileAppend("visibletext: " hook.VisibleText "`n", out)
FileAppend("visiblenontext: " hook.VisibleNonText "`n", out)
FileAppend("notifynontext: " hook.NotifyNonText "`n", out)
FileAppend("minsendlevel: " hook.MinSendLevel "`n", out)
