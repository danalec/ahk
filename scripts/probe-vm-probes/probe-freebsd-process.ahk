#Requires ks
#ErrorStdOut
#Warn All, StdOut

out := ""

; The table of the processes: the process of the script itself is there, and
; the tree answers the pid of it.
;
; WHY the yes and the no: a pid of zero is the answer of a machine that has
; no processes at all, and a gate that compares the text of the answer
; cannot tell it from the pid of a process.
try {
    out .= "process-exist-script=" (ProcessExist() > 0 ? "yes" : "no") "`n"
} catch as err {
    out .= "process-exist-script=ERROR: " err.Message "`n"
}

; The name of the executable of the process of the script.
try {
    out .= "process-name-script=" ProcessGetName() "`n"
} catch as err {
    out .= "process-name-script=ERROR: " err.Message "`n"
}

; The path of the executable of the process of the script.
try {
    out .= "process-path-script=" ProcessGetPath() "`n"
} catch as err {
    out .= "process-path-script=ERROR: " err.Message "`n"
}

; The shape of the pointer: the XFixes of the machine publishes the name of
; the cursor of the server.
;
; WHY the code and not the message: the refusal of the machine is the answer
; of the probe, and the gate compares the answer -- and the name of the
; library that is not there is a different answer than the name that the
; server does not give.
try {
    out .= "cursor-shape=" A_Cursor "`n"
} catch as err {
    out .= "cursor-shape=" (err.Message ~= "XFixes" ? "no-xfixes" : "no-name") "`n"
}

FileAppend out, "*"
FileAppend out, "probe-out.txt"
ExitApp
