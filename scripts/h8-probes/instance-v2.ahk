; The thread of the v2-H the probes of the exports start: a script that
; stays alive on a timer, so that the exports that are sent to the window of
; the thread are served.
SetTimer(() => 0, 500)
myvar := "hello"
touched := 0
f(a, b) => a "|" b
k(a, b, c) => a "/" b "/" c
setit() {
    global posted
    posted := 1
}
mylabel:
    touched += 1
