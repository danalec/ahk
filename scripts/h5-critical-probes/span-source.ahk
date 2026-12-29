#NoTrayIcon
; The source the probes of `CreateScript` read when they are given the path
; of another script: a span of two labels and a function of its own.
SpanFunc(a, b) {
    return a * b
}

SpanStart:
x := SpanFunc(2, 3)
SpanEnd:
return
