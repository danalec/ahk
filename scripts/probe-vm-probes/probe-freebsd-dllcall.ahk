#Requires AutoHotkey v2.0
#ErrorStdOut
#Warn All, StdOut

probe(name, fn) {
    try {
        value := fn.Call()
        return name "=" value "`n"
    } catch as err {
        return name "=ERROR: " err.Message "`n"
    }
}

out := ""
out .= probe("bare-getpid", () => DllCall("getpid", "Int"))
out .= probe("libc-strlen", () => DllCall("libc\strlen", "AStr", "hello", "Int64"))
out .= probe("libc.so.6-strlen", () => DllCall("libc.so.6\strlen", "AStr", "hello", "Int64"))
out .= probe("libc.so.7-strlen", () => DllCall("libc.so.7\strlen", "AStr", "hello", "Int64"))
out .= probe("libc.so-strlen", () => DllCall("libc.so\strlen", "AStr", "hello", "Int64"))
out .= probe("missing-lib", () => DllCall("definitely-not-a-library\fn", "Int"))

; The memory of the process at an address: the read of a number.
buf := Buffer(16)
NumPut("UInt", 0x11223344, buf, 0)
out .= probe("numget-buffer", () => NumGet(buf, 0, "UInt"))
out .= probe("numget-address", () => NumGet(buf.Ptr, 0, "UInt"))
out .= probe("numput-address", () => NumPut("UInt", 0x55667788, buf.Ptr, 0))
out .= probe("numget-after-put", () => NumGet(buf, 0, "UInt"))
out .= probe("numget-bad-address", () => NumGet(0xdead00000000, 0, "UInt"))

; The callback of eight arguments.
sum8(a, b, c, d, e, f, g, h) => a + b + c + d + e + f + g + h
fn := CallbackCreate(sum8, "C", 8)
out .= probe("callback-eight", () => DllCall(fn, "Int64", 1, "Int64", 2, "Int64", 3, "Int64", 4,
    "Int64", 5, "Int64", 6, "Int64", 7, "Int64", 8, "Int64"))
CallbackFree(fn)

FileAppend out, "*"
FileAppend out, "probe-out.txt"
ExitApp
