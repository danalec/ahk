; The arithmetic of the date of the EnvAdd and EnvSub of the v1.
;
; Measured on the binary of v1.1.37.02 (`script.cpp` ACT_ADD/ACT_SUB with a
; time unit, `util.cpp` YYYYMMDDToSystemTime and YYYYMMDDSecondsUntil):
; - EnvAdd with a time unit and an amount that is not a pure number (with
;   `allowImpure` false: "abc", "5abc" and "1e2" without a point) leaves the
;   variable unchanged.
; - EnvSub with a blank second parameter uses the current time in its place,
;   so a non-blank variable gives the seconds until the date of the variable.
; - The date string is read in fixed slices (4 year, 2 month, 2 day, 2 hour,
;   2 minute, 2 second) without trimming: a space inside a slice is skipped
;   by `_ttoi` but shifts the following slices, and a space before the year
;   makes the year invalid.
;
; The answer of this probe is `probe-env-date.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
zero := "0"
blank := ""

; EnvAdd amount text with a fixed base
x := "20200101120000"
arg := "abc"
EnvAdd, x, %arg%, S
out .= "add_abc=" x "`n"
x := "20200101120000"
arg := "5abc"
EnvAdd, x, %arg%, S
out .= "add_5abc=" x "`n"
x := "20200101120000"
arg := " 5 "
EnvAdd, x, %arg%, S
out .= "add_space5=" x "`n"
x := "20200101120000"
arg := "2.5"
EnvAdd, x, %arg%, S
out .= "add_2p5=" x "`n"
x := "20200101120000"
arg := "1e2"
EnvAdd, x, %arg%, S
out .= "add_1e2=" x "`n"
x := "20200101120000"
arg := "1.5e1"
EnvAdd, x, %arg%, S
out .= "add_1p5e1=" x "`n"
x := "20200101120000"
arg := "0x10"
EnvAdd, x, %arg%, S
out .= "add_0x10=" x "`n"
x := "20200101120000"
EnvAdd, x, %blank%, S
out .= "add_blank=" x "`n"
x := "20200101120000"
arg := "-1.5"
EnvAdd, x, %arg%, S
out .= "add_neg1p5=" x "`n"
x := "20200101120000"
arg := "5"
EnvAdd, x, %arg%, M
out .= "add_5m=" x "`n"
x := "20200101120000"
arg := "1.2.3"
EnvAdd, x, %arg%, S
out .= "add_1p2p3=" x "`n"
x := "20200101120000"
arg := "3600"
unit := " S"
EnvAdd, x, %arg%, %unit%
out .= "add_unit_space=" x "`n"
x := "20200101120000"
arg := "3600"
unit := "s"
EnvAdd, x, %arg%, %unit%
out .= "add_unit_lower=" x "`n"

; EnvAdd base date text (amount zero)
bases := ["20200101", "20200101120000", "20200101 120000", "20200101abc", " 20200101", "202001011", "20200101125960", "5", "abc", "20201301", "20200230", "20200101120000.5", "20200101240000", "2020", "20200101`t120000", "20200101x120000", "2020-01-01"]
for i, b in bases
{
  x := b
  EnvAdd, x, %zero%, S
  out .= "base[" b "]=" x "`n"
}
x := "   "
EnvAdd, x, %zero%, S
out .= "base_spaces_blank=" (x = "") ":" (StrLen(x)) "`n"
x := ""
EnvAdd, x, %zero%, S
out .= "base_blank_len14=" (StrLen(x) = 14) "`n"

; EnvSub fixed dates
x := "20200102000000"
arg := "20200101000000"
EnvSub, x, %arg%, D
out .= "sub_fixed=" x "`n"
x := "20200101120000"
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_sec=" x "`n"

; EnvSub with blank second parameter
x := "20200101000000"
arg := ""
EnvSub, x, %arg%, D
out .= "sub_blank_arg_past=" (x != 0) ":" (x < 0) "`n"
x := "20990101000000"
arg := ""
EnvSub, x, %arg%, D
out .= "sub_blank_arg_future=" (x != 0) ":" (x > 0) "`n"
x := ""
arg := ""
EnvSub, x, %arg%, D
out .= "sub_both_blank=" x "`n"

; EnvSub date text variations
x := "20200101120000"
arg := "20200101 120000"
EnvSub, x, %arg%, S
out .= "sub_space_arg=" x "`n"
x := "20200101120000"
arg := "20200101x120000"
EnvSub, x, %arg%, S
out .= "sub_x_arg=" x "`n"
x := "20200101120000"
arg := "2020-01-01"
EnvSub, x, %arg%, S
out .= "sub_dash_arg=" x "`n"
x := "20200101120000"
arg := " 20200101"
EnvSub, x, %arg%, S
out .= "sub_lead_space_arg=" x "`n"
x := "20200101120000"
arg := "abc"
EnvSub, x, %arg%, S
out .= "sub_abc_arg=" x "`n"
x := "20200101120000"
arg := "20200101abc"
EnvSub, x, %arg%, S
out .= "sub_suffix_arg=" x "`n"
x := "   "
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_space_base_blank=" (x = "") ":" (StrLen(x)) "`n"
x := "abc"
arg := "20200101000000"
EnvSub, x, %arg%, S
out .= "sub_abc_base=" x "`n"

FileAppend, %out%, %A_ScriptDir%\probe-env-date.txt
ExitApp
