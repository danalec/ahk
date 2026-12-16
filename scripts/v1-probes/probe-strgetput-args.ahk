; The length and the encoding of StrGet and StrPut of the v1.
;
; Read in the source of v1.1.37.02 (`script2.cpp`, `BIF_StrGetPut`): a
; length of -1 is the actual length (the text up to the terminator), and
; the length 0 or less than -1 answers the empty text and writes nothing;
; an omitted length with the third parameter is the encoding; the encoding
; may be the number of the code page.
;
; The answer of this probe is `probe-strgetput-args.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
u := ""
VarSetCapacity(u, 16, 0)
StrPut("abc", &u, "UTF-16")
v := ""
VarSetCapacity(v, 16, 0)
StrPut("abc", &v, "UTF-8")

out .= "g_neg1_u=[" StrGet(&u, -1, "UTF-16") "]`n"
out .= "g_neg2_u=[" StrGet(&u, -2, "UTF-16") "]`n"
out .= "g_zero_u=[" StrGet(&u, 0, "UTF-16") "]`n"
out .= "g_omit_enc_num=[" StrGet(&v, , 65001) "]`n"
out .= "g_omit_enc_name=[" StrGet(&v, , "UTF-8") "]`n"
out .= "g_enc_num=[" StrGet(&v, 3, 65001) "]`n"
out .= "g_enc_num16=[" StrGet(&u, 2, 1200) "]`n"
out .= "g_neg1_v=[" StrGet(&v, -1, "UTF-8") "]`n"
out .= "g_neg2_v=[" StrGet(&v, -2, "UTF-8") "]`n"
out .= "g_low=[" StrGet(100, 3, "UTF-8") "]`n"

w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -1, "UTF-16")
out .= "p_neg1_u=" r "|" NumGet(&w, 0, "UInt") "|" NumGet(&w, 4, "UInt") "|" StrGet(&w, "UTF-16") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -1, "UTF-8")
out .= "p_neg1_v=" r "|" NumGet(&w, 0, "UInt") "|" StrGet(&w, "UTF-8") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -2, "UTF-16")
out .= "p_neg2_u=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, -2, "UTF-8")
out .= "p_neg2_v=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, 0, "UTF-8")
out .= "p_zero=[" r "]|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut(Chr(0xE9), &w, , 65001)
out .= "p_enc_num65001=" r "|" NumGet(&w, 0, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, 4, 1200)
out .= "p_enc_num1200=" r "|" NumGet(&w, 0, "UInt") "|" NumGet(&w, 4, "UInt") "`n"
w := ""
VarSetCapacity(w, 16, 0)
r := StrPut("abc", &w, , 1200)
out .= "p_enc_num1200_omit=" r "|" NumGet(&w, 0, "UInt") "|" StrGet(&w, 1200) "`n"

FileAppend, %out%, %A_ScriptDir%\probe-strgetput-args.txt
ExitApp
