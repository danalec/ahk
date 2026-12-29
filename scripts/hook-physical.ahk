; The hook of the input and an event that a person made.
;
; No program injects anything here: the observation of an event of a person
; needs a hand on the machine. A key is what the proof wants, and a click
; of the mouse is not: the `InputHook` of the v2.0.33 is the keyboard
; alone, and the tree installs the keyboard alone too.
;
; The script installs the hook, waits an hour, and writes every key that
; arrives into hook_physical.out.
;
; The record of the measurement is in docs/corpus/hook-windows.tsv.
out := "C:\Users\danalec\AppData\Local\Temp\hook_physical.out"
hook := InputHook()
hook.Timeout := 3600
hook.OnKeyDown := (a, b, c) => FileAppend("down: " a " vk=" b " sc=" c "`n", out)
hook.OnKeyUp := (a, b, c) => FileAppend("up: " a " vk=" b " sc=" c "`n", out)
hook.Start()
hook.Wait()
FileAppend("end: " hook.EndReason "`n", out)
