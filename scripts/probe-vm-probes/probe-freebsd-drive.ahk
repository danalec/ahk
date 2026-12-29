#Requires ks
#ErrorStdOut
#Warn All, StdOut

out := ""

; The space of the drive of the root: the `df` of the machine answers it,
; and the type of the filesystem comes from the table of the volumes.
;
; WHY the code and not the number: the free space of a machine changes with
; the machine, and the code says what the measurement is -- the call
; answered, or it did not.
try {
    out .= "drive-free=" (DriveGetSpaceFree("/") > 0 ? "yes" : "no") "`n"
    out .= "drive-filesystem=" (DriveGetFilesystem("/") = "" ? "empty" : "named") "`n"
    out .= "drive-type=" (DriveGetType("/") = "" ? "empty" : "named") "`n"
} catch as err {
    out .= "drive-space=ERROR: " err.Message "`n"
}

; The filesystem of a path is the volume of the longest mount point under
; it, and the `/proc` of the machine is a volume of its own.
try {
    out .= "drive-filesystem-proc=" DriveGetFilesystem("/proc") "`n"
} catch as err {
    out .= "drive-filesystem-proc=ERROR: " err.Message "`n"
}

; A path that is not there is a drive that is not there, and not a failure
; of the machine.
try {
    out .= "drive-missing=" DriveGetSpaceFree("/no-such-place-of-a-drive") "`n"
} catch as err {
    out .= "drive-missing=not-there`n"
}

; The label of a drive is read with the `lsblk` of a Linux, and a FreeBSD
; has none of them: the call refuses with the reason of the machine.
try {
    out .= "drive-label=" (DriveGetLabel("/") = "" ? "empty" : "named") "`n"
} catch as err {
    out .= "drive-label=" (InStr(err.Message, "Linux") ? "linux-tools" : "other") "`n"
}

FileAppend out, "probe-out.txt"
ExitApp
