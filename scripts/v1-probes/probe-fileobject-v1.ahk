; The File object of the v1: the return of Write and WriteLine, and the
; reads, the positions and the seek.
;
; Read in the source of v1.1.37.02 (`TextIO.cpp`, FileObject): Write answers
; the number of bytes written after the translation of the ends of the lines
; and the encoding; Read answers the characters it read; ReadLine answers the
; line with its terminator; Seek takes the distance and the origin (0 begin,
; 1 current, 2 end).
;
; The answer of this probe is `probe-fileobject-v1.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileobject\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""
esc(s)
{
    s := StrReplace(s, "`r", "\r")
    s := StrReplace(s, "`n", "\n")
    return s
}

; Write return of the code page
p := dir . "cp.txt"
f := FileOpen(p, "w")
w1 := f.Write("abc")
w2 := f.Write(Chr(0xE9))
w3 := f.WriteLine("ab")
f.Close()
FileGetSize, sz, %p%
out .= "cp=" w1 "," w2 "," w3 ":" sz "`n"

; Write return of UTF-8 raw
p := dir . "u8.txt"
f := FileOpen(p, "w", "UTF-8-RAW")
w1 := f.Write("abc")
w2 := f.Write(Chr(0xE9))
w3 := f.WriteLine("ab")
f.Close()
FileGetSize, sz, %p%
out .= "u8=" w1 "," w2 "," w3 ":" sz "`n"

; Write return of UTF-16 raw
p := dir . "u16.txt"
f := FileOpen(p, "w", "UTF-16-RAW")
w1 := f.Write("abc")
w2 := f.Write(Chr(0xE9))
w3 := f.WriteLine("ab")
f.Close()
FileGetSize, sz, %p%
out .= "u16=" w1 "," w2 "," w3 ":" sz "`n"

; Write return with the CRLF translation flag
p := dir . "crlfw.txt"
f := FileOpen(p, "w" . Chr(10), "UTF-8-RAW")
w1 := f.Write("a" . Chr(10))
w2 := f.Write("b")
f.Close()
FileGetSize, sz, %p%
out .= "crlfw=" w1 "," w2 ":" sz "`n"

; Read count and position
p := dir . "read.txt"
FileAppend, abcdef, %p%
f := FileOpen(p, "r")
r1 := f.Read(2)
pos1 := f.Pos
r2 := f.Read(2)
r3 := f.Read()
r4 := f.Read()
pos2 := f.Pos
len := f.Length
eof := f.AtEOF
f.Close()
out .= "read=[" r1 "][" r2 "][" r3 "][" r4 "]:" pos1 "," pos2 "," len "," eof "`n"

; Read(0) and Read(-1)
f := FileOpen(p, "r")
r0 := f.Read(0)
p0 := f.Pos
rm := f.Read(-1)
pm := f.Pos
f.Close()
out .= "read0=[" r0 "]:" p0 " readm=[" rm "]:" pm "`n"

; Read of UTF-8 with count
u := dir . "u8read.txt"
f := FileOpen(u, "w", "UTF-8-RAW")
f.Write(Chr(0xE9) . "ab")
f.Close()
f := FileOpen(u, "r", "UTF-8-RAW")
a1 := f.Read(1)
pa := f.Pos
a2 := f.Read(1)
pb := f.Pos
a3 := f.Read()
f.Close()
out .= "u8read=[" a1 "][" a2 "][" a3 "]:" pa "," pb "`n"

; Read of a numeric text and a count past the end
f := FileOpen(p, "r")
q1 := f.Read("2")
q2 := f.Read("2abc")
q3 := f.Read("abc")
f.Close()
out .= "readtext=[" q1 "][" q2 "][" q3 "]`n"
f := FileOpen(p, "r")
big := f.Read(100)
f.Close()
out .= "readbig=[" big "]`n"

; Writes that do not go
o := dir . "other.txt"
FileAppend, abc, %o%
f := FileOpen(o, "r")
wr := f.Write("Z")
f.Close()
FileRead, other1, %o%
out .= "write_r=" wr " other1=[" other1 "]`n"
f := FileOpen(o, "w")
f.Close()
wc := f.Write("Z")
FileRead, other2, %o%
out .= "write_closed=" wc " other2=[" other2 "]`n"

; ReadLine at end
f := FileOpen(p, "r")
l1 := f.ReadLine()
l2 := f.ReadLine()
l3 := f.ReadLine()
f.Close()
out .= "line=[" esc(l1) "][" esc(l2) "][" esc(l3) "]`n"

; Seek and positions
f := FileOpen(p, "r")
f.Seek(2)
s1 := f.Read(1)
f.Seek(-1, 2)
s2 := f.Read(1)
f.Seek(1, 1)
s3 := f.Read(1)
f.Close()
out .= "seek=" s1 "," s2 "," s3 "`n"

; AtEOF
f := FileOpen(p, "r")
e1 := f.AtEOF
f.Read()
e2 := f.AtEOF
f.Close()
out .= "eof=" e1 "," e2 "`n"

; Length of a file opened to read and write
f := FileOpen(p, "rw")
ln1 := f.Length
f.Write("XY")
ln2 := f.Length
f.Close()
out .= "len=" ln1 "," ln2 "`n"

; Read of a closed file and a file opened to write
f := FileOpen(p, "w")
rc := f.Read()
f.Close()
rc2 := f.Read()
out .= "closed=[" rc "][" rc2 "]`n"

; Position after writing a multibyte character
pp := dir . "posw.txt"
f := FileOpen(pp, "w", "UTF-8-RAW")
wp := f.Write(Chr(0xE9))
posp := f.Pos
f.Close()
out .= "posw=" wp "," posp "`n"

; A method of v2 on the File object of the v1
pm := dir . "methods.txt"
FileAppend, ab, %pm%
f := FileOpen(pm, "r")
try {
    v := f.ReadChar()
    out .= "readchar=" v "`n"
} catch e {
    out .= "readchar-catch=" e.What ":" e.Message "`n"
}
f.Close()

; The Encoding property written
f := FileOpen(pm, "r")
try {
    f.Encoding := "UTF-8"
    out .= "setenc=" f.Encoding "`n"
} catch e {
    out .= "setenc-catch=" e.What ":" e.Message "`n"
}
f.Close()

FileAppend, %out%, %A_ScriptDir%\probe-fileobject-v1.txt
FileRemoveDir, %dir%, 1
ExitApp
