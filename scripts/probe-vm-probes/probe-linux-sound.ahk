#Requires AutoHotkey v1.1
#ErrorStdOut
#Warn All, StdOut

out := ""

; The volume of the master: the `SoundGet` without a component and without
; a control answers the volume of the master.
;
; WHY the code and not the number: the volume of the machine changes with
; the machine, and the code says what the measurement is -- the call
; answered, or it did not.
SoundGet, master
out .= "sound-get-master=" (ErrorLevel = 0 ? "ok" : "err") "`n"
out .= "sound-master-volume=" master "`n"

; The mute of the master.
SoundGet, mute, Master, Mute
out .= "sound-get-mute=" (ErrorLevel = 0 ? "ok" : "err") "`n"

; The wave is the component that the machine has and that has no control
; at all, and the `ErrorLevel` is the phrase of the v1.
SoundGet, wave, Wave, Volume
out .= "sound-get-wave=" ErrorLevel "`n"

; A component that the mixer of the machine does not have.
SoundGet, cd, CD, Volume
out .= "sound-get-cd=" ErrorLevel "`n"

; The microphone is the source of the mixer, and the machine of the
; measurement has no capture source: the call says so.
SoundGet, mic, Microphone, Volume
out .= "sound-get-microphone=" (ErrorLevel = 0 ? "ok" : "err") "`n"

FileAppend out, "probe-out.txt"
ExitApp
