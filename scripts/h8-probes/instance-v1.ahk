#Persistent
#NoTrayIcon
; The instance of the v1-H the probes of the exports load: a script that
; stays alive in its message loop, so that the exports that are sent to the
; main window are served.
myvar := "hello"
touched := 0
f(a, b) {
    return a "|" b
}
k(a, b, c) {
    return a "/" b "/" c
}
m(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11) {
    return "eleven"
}
setit() {
    global posted
    posted := 1
}
mylabel:
    touched += 1
