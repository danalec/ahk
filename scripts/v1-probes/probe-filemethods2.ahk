; The File object of the v1: the numeric reads and writes, the aliases of the
; position and the length setter.
;
; Read in the source of v1.1.37.02 (`TextIO.cpp`, FileObject): the numeric
; members are Read/Write of Int, UInt, Int64, UInt64, Short, UShort, Char,
; UChar, Float, Double and Ptr; Pos, Position, Seek and Tell are the same
; member; Length with a parameter sets the length.
;
; The answer of this probe is `probe-filemethods2.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-filemethods2\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""

p := dir . "bin.dat"
f := FileOpen(p, "w")
w1 := f.WriteUInt(0x12345678)
w2 := f.WriteInt(-2)
w3 := f.WriteShort(-3)
w4 := f.WriteUShort(65535)
w5 := f.WriteChar(65)
w6 := f.WriteUChar(200)
w7 := f.WriteInt64(0x1122334455667788)
f.Close()
FileGetSize, sz, %p%
out .= "w=" w1 "," w2 "," w3 "," w4 "," w5 "," w6 "," w7 ":" sz "`n"

f := FileOpen(p, "r")
r1 := f.ReadUInt()
r2 := f.ReadInt()
r3 := f.ReadShort()
r4 := f.ReadUShort()
r5 := f.ReadChar()
r6 := f.ReadUChar()
r7 := f.ReadInt64()
f.Close()
out .= "r=" r1 "," r2 "," r3 "," r4 "," r5 "," r6 "," r7 "`n"

f := FileOpen(p, "r")
try {
    u64 := f.ReadUInt64()
    out .= "u64=" u64 "`n"
} catch e {
    out .= "u64-catch=" e.What ":" e.Message "`n"
}
f.Close()

f := FileOpen(p, "r")
try {
    rp := f.ReadPtr()
    out .= "ptr=" rp "`n"
} catch e {
    out .= "ptr-catch=" e.What ":" e.Message "`n"
}
f.Close()

; A read at the end of the file and a write at a closed file
f := FileOpen(p, "r")
f.Seek(0, 2)
try {
    re := f.ReadInt()
    out .= "reof=[" re "]`n"
} catch e {
    out .= "reof-catch=" e.What ":" e.Message "`n"
}
f.Close()
f := FileOpen(p, "r")
f.Seek(0, 2)
re2 := f.ReadInt()
re3 := f.ReadChar()
f.Close()
out .= "reof2=[" re2 "][" re3 "]`n"
f := FileOpen(p, "w")
f.Close()
try {
    we := f.WriteInt(1)
    out .= "weof=[" we "]`n"
} catch e {
    out .= "weof-catch=" e.What ":" e.Message "`n"
}

; The aliases of the position
f := FileOpen(p, "r")
t1 := f.Tell()
t2 := f.Position()
t3 := f.Pos
f.Seek(1)
t4 := f.Tell()
f.Position(2)
t5 := f.Pos
f.Tell(3)
t6 := f.Pos
f.Close()
out .= "alias=" t1 "," t2 "," t3 "," t4 "," t5 "," t6 "`n"

; The length written
f := FileOpen(p, "rw")
f.Length := 4
l1 := f.Length
f.Close()
FileGetSize, sz2, %p%
out .= "len4=" l1 ":" sz2 "`n"

FileAppend, %out%, %A_ScriptDir%\probe-filemethods2.txt
FileRemoveDir, %dir%, 1
ExitApp
