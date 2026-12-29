; The FileOpen of the v1: the mode, the flags, the encoding and the LastError.
;
; Read in the source of v1.1.37.02 (`TextIO.cpp`, BIF_FileOpen): the mode is
; a pure number (the flags of TextStream) or the access letter followed by
; the flags; the third parameter is a pure number or a name that
; ConvertFileEncoding reads (UTF-8, UTF-8-RAW, UTF-16, UTF-16-RAW, CPnnn);
; an invalid parameter answers zero, sets LastError to 87 and throws
; "Parameter #2 invalid." inside a try block.
;
; The answer of this probe is `probe-fileopen-v1.txt` next to it.

#Requires AutoHotkey v1.1
dir := A_Temp . "\ahk-v1-probe-fileopen\"
FileRemoveDir, %dir%, 1
FileCreateDir, %dir%
out := ""
esc(s)
{
    s := StrReplace(s, "`r", "\r")
    s := StrReplace(s, "`n", "\n")
    return s
}

a := dir . "a.txt"
FileAppend, hello, %a%

; invalid mode
f := FileOpen(a, "q")
out .= "badmode=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
try {
    f := FileOpen(a, "q")
    out .= "badmode-try=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
} catch e {
    out .= "badmode-catch=" e.What ":" e.Message ":" e.Extra ":le=" A_LastError "`n"
}

; invalid encoding
f := FileOpen(a, "r", "NOPE")
out .= "badenc=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
try {
    f := FileOpen(a, "r", "NOPE")
    out .= "badenc-try=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
} catch e {
    out .= "badenc-catch=" e.What ":" e.Message ":" e.Extra ":le=" A_LastError "`n"
}

; missing file
f := FileOpen(dir . "missing.txt", "r")
out .= "missing=" (IsObject(f) ? 1 : 0) ":le=" A_LastError "`n"
f := FileOpen(a, "r")
out .= "okopen=" (IsObject(f) ? 1 : 0) ":le=" A_LastError ":" f.Encoding "`n"
if (IsObject(f)) {
    t := f.Read()
    f.Close()
    out .= "okread=[" t "]`n"
}

; the encodings given by name or by number
enc_try(label, enc)
{
    global dir, out
    p := dir . "enc_" . label . ".txt"
    FileDelete, %p%
        try {
        f := FileOpen(p, "w", enc)
    } catch e {
        out .= label "=throw:" e.What ":" e.Message ":" e.Extra ":le=" A_LastError "`n"
        return
    }
    if (!IsObject(f)) {
        out .= label "=0:le=" A_LastError "`n"
        return
    }
    name := f.Encoding
    f.Write("AB")
    f.Close()
    FileGetSize, sz, %p%
    out .= label "=" name ":" sz ":" FileExist(p) "`n"
}
enc_try("utf8", "UTF-8")
enc_try("utf8raw", "UTF-8-RAW")
enc_try("utf16", "UTF-16")
enc_try("utf16raw", "UTF-16-RAW")
enc_try("cp65001", "CP65001")
enc_try("cp1200", "CP1200")
enc_try("cp437", "CP437")
enc_try("cp0", "CP0")
enc_try("empty", "")
enc_try("n65001", 65001)
enc_try("n1200", 1200)
enc_try("nrawutf8", 0x80000000 + 65001)
enc_try("n437", 437)

; reading with a named encoding
enc_read(label, enc)
{
    global dir, out
    p := dir . "rd_" . label . ".txt"
    FileDelete, %p%
    f := FileOpen(p, "w", enc)
    f.Write("A")
    f.Close()
    f := FileOpen(p, "r")
    name := f.Encoding
    t := f.Read()
    f.Close()
    out .= "rd_" label "=" name ":" t "`n"
}
enc_read("utf8", "UTF-8")
enc_read("utf16", "UTF-16")
enc_read("cp1252", "CP1252")

; numeric modes
f := FileOpen(a, 0)
out .= "m0=" (IsObject(f) ? 1 : 0)
if (IsObject(f)) {
    t := f.Read()
    f.Close()
    out .= ":" t
}
out .= "`n"
b := dir . "b.txt"
FileDelete, %b%
f := FileOpen(b, 1)
out .= "m1=" (IsObject(f) ? 1 : 0)
if (IsObject(f)) {
    f.Write("AB")
    f.Close()
}
FileGetSize, sz, %b%
out .= ":" sz "`n"
f := FileOpen(b, 2)
out .= "m2=" (IsObject(f) ? 1 : 0)
if (IsObject(f)) {
    f.Write("C")
    f.Close()
}
FileRead, rb, %b%
out .= ":" rb "`n"
f := FileOpen(b, 3)
out .= "m3=" (IsObject(f) ? 1 : 0)
if (IsObject(f)) {
    t := f.Read()
    f.Close()
    out .= ":" t
}
out .= "`n"

; the end of line flags on reading: CRLF and orphan CR
crlf := dir . "crlf.txt"
FileAppend, % "a`r`nb`r`nc`r`n", %crlf%
orphan := dir . "orphan.txt"
FileAppend, % "a`rb`nc`r`n", %orphan%
read_lines(label, p, mode)
{
    global out
    f := FileOpen(p, mode)
    if (!IsObject(f)) {
        out .= label "=0`n"
        return
    }
    l1 := f.ReadLine()
    l2 := f.ReadLine()
    l3 := f.ReadLine()
    f.Close()
    out .= label "=[" esc(l1) "][" esc(l2) "][" esc(l3) "]`n"
}
read_all(label, p, mode)
{
    global out
    f := FileOpen(p, mode)
    if (!IsObject(f)) {
        out .= label "=0`n"
        return
    }
    t := f.Read()
    f.Close()
    out .= label "=[" esc(t) "]`n"
}
read_lines("crlf_plain", crlf, "r")
read_lines("crlf_n", crlf, "r" . Chr(10))
read_lines("crlf_cr", crlf, "r" . Chr(13))
read_lines("crlf_both", crlf, "r" . Chr(10) . Chr(13))
read_lines("orphan_plain", orphan, "r")
read_lines("orphan_n", orphan, "r" . Chr(10))
read_lines("orphan_cr", orphan, "r" . Chr(13))
read_lines("orphan_both", orphan, "r" . Chr(10) . Chr(13))
read_all("all_plain", crlf, "r")
read_all("all_n", crlf, "r" . Chr(10))
read_all("all_both", orphan, "r" . Chr(10) . Chr(13))
read_lines("num4", crlf, 4)
read_lines("num8", orphan, 8)
read_lines("num12", orphan, 12)

; the end of line flag on writing: LF becomes CRLF
wcrlf := dir . "wcrlf.txt"
FileDelete, %wcrlf%
f := FileOpen(wcrlf, "w" . Chr(10))
f.Write("a" . Chr(10) . "b")
f.Close()
FileRead, rw, %wcrlf%
out .= "wcrlf_sz=" StrLen(rw) ":" esc(rw) "`n"
FileGetSize, wsz, %wcrlf%
out .= "wcrlf_bytes=" wsz "`n"

FileAppend, %out%, %A_ScriptDir%\probe-fileopen-v1.txt
FileRemoveDir, %dir%, 1
ExitApp
