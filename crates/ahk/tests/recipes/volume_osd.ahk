; The volume of the sound is read, the window of the volume is drawn,
; and the volume is changed back.
;
; The recipe is the combination of the AHK_X11: the sound, the progress,
; and the timer that draws the window.

volume := SoundGetVolume()

SoundSetVolume(50)
SoundBeep(440, 50)

SetTimer(() => SoundSetVolume(volume), -100)

FileAppend(volume, "*")
