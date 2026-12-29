; The `DllCall` of the v1 goes to the address that a variable holds, the
; way every library that caches the answer of `GetProcAddress` calls its
; exports.
;
; The v1 keeps the numbers of its variables as texts, and an address that
; lands in a variable arrives at the call as the text of its digits:
; measured on the binary of v1.1.37.02, the number the variable holds is
; the address the call goes to. The probe takes the address of
; `msvcrt!strlen`, which every Windows process carries, and calls it.
;
; The answer of this probe is `probe-dllcall-address.txt` next to it.

p := DllCall("Kernel32.dll\GetProcAddress", "Ptr"
    , DllCall("Kernel32.dll\GetModuleHandle", "Str", "MSVCRT.dll", "Ptr")
    , "AStr", "strlen", "Ptr")
FileAppend, % "addr=" ((p > 0) ? 1 : 0) "`n", %A_ScriptDir%\probe-dllcall-address.txt
r := DllCall(p, "AStr", "abc", "Cdecl Int")
FileAppend, % "strlen=" r "|el=" ErrorLevel "`n", %A_ScriptDir%\probe-dllcall-address.txt
ExitApp
