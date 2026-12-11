; Does the hook see the keys that a program injects?
;
; The script installs the hook, sends a Shift and an F24, and waits for the
; hook to end. Neither the official nor the tree sees the injected keys.
;
; The record of the measurement is in docs/corpus/hook-windows.tsv.
out := "C:\Users\danalec\AppData\Local\Temp\hook_own_send.out"
hook := InputHook()
hook.Timeout := 5
hook.OnKeyDown := (a, b, c) => FileAppend("down: " b " / " c "`n", out)
hook.Start()
Sleep(300)
Send("{Shift}")
Sleep(300)
Send("{F24}")
Sleep(300)
hook.Wait()
FileAppend("end: " hook.EndReason "`n", out)
