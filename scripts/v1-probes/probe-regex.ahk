; The `RegExMatch` and the `RegExReplace` of the v1: the output variables and
; their subpatterns, the `P)` and `O)` modes, the duplicate names of `J)`,
; the compile errors that write `ErrorLevel`, the replacements and their
; references, the empty matches and the newline options.
;
; Measured on the binary of v1.1.37.02 and read in its source (`script2.cpp`,
; `BIF_RegEx`, `RegExSetSubpatternVars`, `RegExReplace`,
; `get_compiled_regex`):
; - a pattern that does not compile is not the end of the script: outside a
;   `try` its message goes into `ErrorLevel`, the function answers the empty
;   text and the output variable is not touched; inside a `try` it throws;
; - a success, matched or not, writes zero into `ErrorLevel`;
; - a group with a name is written under the name alone, and the variable of
;   its number is not touched; a text that does not match writes every
;   subpattern variable blank (or zero in the `P)` mode);
; - the `P)` mode writes the length into the output variable and the places
;   and the lengths into `Pos<name>`/`Len<name>` or `Pos<n>`/`Len<n>`;
; - the `O)` mode writes a plain object (`__Class` is empty) whose `Value`,
;   `Pos`, `Len`, `Name`, `Count` and `Mark` answer the match;
; - the replacement of the v1 knows only the `$`: `$15` is the group one and
;   a literal `5`, `${1.5}` cuts the float to a whole number, `${name}` of a
;   group that is not there is empty, and the backslash is a literal;
; - after an empty match the engine tries once more at the same place for a
;   match of at least one character (`RegExReplace("ABC", "Z*|A", "x")` is
;   `"xxxBxCx"`);
; - the options ahead of the pattern are the letters and the control
;   characters of the newlines, not a `-` of negation.
;
; The answer of this probe is `probe-regex.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-regex.txt
out := ""

; The default output variable and the subpattern variables.
m := "oldm", m1 := "oldm1", m2 := "oldm2"
p := RegExMatch("abc123def", "(\d+)([a-z]*)", m)
out .= "default=" p "|" m "|" m1 "|" m2 "`n"
x := "oldx", x1 := "oldx1", xnum := "oldnum"
p := RegExMatch("abc123def", "(?<num>\d+)", x)
out .= "named=" p "|" x "|" x1 "|" xnum "`n"
x := "oldx", x1 := "oldx1", xnum := "oldnum"
p := RegExMatch("abc", "(zz)(?<num>\d+)", x)
out .= "nomatch=" p "|" x "|[" x1 "]|[" x2 "]|[" xnum "]`n"

; The compile errors and the ErrorLevel.
x := "oldx", x1 := "oldx1", ErrorLevel := 55
p := RegExMatch("abc", "(", x)
out .= "compile=" p "|" x "|" x1 "|" ErrorLevel "|" StrLen(p) "`n"
ErrorLevel := 55
p := RegExMatch("abc", "b")
out .= "el_match=" p "|" ErrorLevel "`n"
ErrorLevel := 55
p := RegExMatch("abc", "zz")
out .= "el_nomatch=" p "|" ErrorLevel "`n"
ErrorLevel := 55
try {
    r := RegExMatch("abc", "(", x)
    out .= "try_match=notthrown`n"
} catch e {
    out .= "try_match=caught|" e.What "|" e.Message "|" e.Extra "|" ErrorLevel "`n"
}
cnt := "oldcnt", ErrorLevel := 55
r := RegExReplace("abc", "(", "X", cnt)
out .= "repl_compile=" r "|" StrLen(r) "|" cnt "|" ErrorLevel "`n"
cnt := "oldcnt", ErrorLevel := 55
try {
    r := RegExReplace("abc", "(", "X", cnt)
    out .= "try_replace=notthrown`n"
} catch e {
    out .= "try_replace=caught|" e.What "|" e.Message "|" ErrorLevel "|" cnt "`n"
}

; The `P)` mode.
pp := "", ppPos1 := "", ppLen1 := "", ppPos2 := "", ppLen2 := ""
p := RegExMatch("abc123def", "P)(\d+)([a-z]*)", pp)
out .= "p_mode=" p "|" pp "|" ppPos1 "|" ppLen1 "|" ppPos2 "|" ppLen2 "`n"
pp := "", pp1 := "old1", ppnum := "oldnum", ppPos1 := "oldPos1"
p := RegExMatch("abc123def", "P)(?<num>\d+)", pp)
out .= "p_named=" p "|" pp "|" pp1 "|" ppnum "|" ppPos1 "|" ppPosnum "|" ppLennum "`n"
pp := "oldpp", ppPos1 := "oldpos", ppLen1 := "oldlen"
p := RegExMatch("abc", "P)(zz)(\d+)", pp)
out .= "p_nomatch=" p "|" pp "|" ppPos1 "|" ppLen1 "`n"
pp := "", ppPos1 := "old", ppLen1 := "old"
p := RegExMatch("abc123def", "P)(\d+)", pp, 5)
out .= "p_start=" p "|" pp "|" ppPos1 "|" ppLen1 "`n"
pp := "", pp1 := "old1", ppPos1 := "oldPos1", ErrorLevel := 55
p := RegExMatch("abc", "P)" . Chr(0xD83D) . "(a)", pp)
out .= "p_high_surrogate=" p "|" pp "|" ppPos1 "|" ppLen1 "|" ErrorLevel "`n"

; The `O)` mode.
om := ""
p := RegExMatch("abc123def", "O)(\d+)([a-z]*)", om)
out .= "o_mode=" p "|" IsObject(om) "|" om.Value() "|" om.Value(1) "|" om.Value(2) "|" om.Pos "|" om.Len "|" om.Pos(1) "|" om.Len(1) "|" om.Count() "|" om[0] "|" om.__Class "`n"
p := RegExMatch("abc123def", "O)(?<num>\d+)", on)
out .= "o_named=" p "|" IsObject(on) "|" on.Value("num") "|" on.Name(1) "|" on.Value(1) "|" on.Pos("num") "|" on["num"] "`n"
on := "old"
p := RegExMatch("abc", "O)(zz)", on)
out .= "o_nomatch=" p "|" IsObject(on) "|" on "|" ErrorLevel "`n"
on := "old", ErrorLevel := 55
p := RegExMatch("abc", "O)(", on)
out .= "o_compile=" p "|" IsObject(on) "|" on "|" ErrorLevel "`n"
om := ""
p := RegExMatch("abc", "O)(x)?(a)", om)
out .= "o_optional=" p "|" om.Count() "|[" om.Value(1) "]|" om.Pos(1) "|" om.Len(1) "|" om.Value(2) "|" om.Pos(2) "`n"
om := ""
p := RegExMatch("abc", "O)(?<n>b)", om)
out .= "o_members=" IsObject(om.base) "|" om.base "|" IsObject(om.prototype) "|" om.HasKey("__Class") "`n"

; The duplicate names of the `J)` option.
j := "", jn := "oldn", j1 := "old1"
p := RegExMatch("a", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_a=" p "|" j "|" jn "|" j1 "`n"
j := "", jn := "oldn", j1 := "old1"
p := RegExMatch("b", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_b=" p "|" j "|" jn "|" j1 "`n"
j := "", jn := "oldn"
p := RegExMatch("x", "J)(?<n>a)|(?<n>b)", j)
out .= "j_text_none=" p "|" j "|[" jn "]`n"
pp := "", ppPosn := "oldp", ppLenn := "oldl"
p := RegExMatch("a", "PJ)(?<n>a)|(?<n>b)", pp)
out .= "j_p_a=" p "|" pp "|" ppPosn "|" ppLenn "`n"
pp := "", ppPosn := "oldp", ppLenn := "oldl"
p := RegExMatch("b", "PJ)(?<n>a)|(?<n>b)", pp)
out .= "j_p_b=" p "|" pp "|" ppPosn "|" ppLenn "`n"

; The replacements.
r := RegExReplace("ab", "(a)", "\1")
out .= "repl_backslash=" r "`n"
r := RegExReplace("ab", "(a)", "\\1")
out .= "repl_two_backslash=" r "`n"
r := RegExReplace("abcdefghijklmnop", "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)(l)(m)(n)(o)", "$15")
out .= "repl_digit=" r "`n"
r := RegExReplace("abc", "(a)(b)", "$0|$2$1|${1}|${1.0}|${1.5}|${01}|$01|$$|$")
out .= "repl_refs=" r "`n"
r := RegExReplace("hello world", "(\w+) (\w+)", "$U1 $L2 $T1$T2")
out .= "repl_case=" r "`n"
r := RegExReplace("abc", "(a)", "[${99}][$x][${}][${abc]")
out .= "repl_bad=" r "`n"
r := RegExReplace("abc", "(a)", "$U$")
out .= "repl_u_dollar=" r "`n"
r := RegExReplace("abc", "(a)", "${1e3}")
out .= "repl_exp=" r "`n"
r := RegExReplace("abc", "(a)", "${0x5}")
out .= "repl_hex=" r "`n"
r := RegExReplace("abc", "(a)", "${ 1 }")
out .= "repl_space=" r "`n"
r := RegExReplace("abc", "(a)", "$U{zz}")
out .= "repl_missing_name=" r "`n"
r := RegExReplace("abc", "(a)", "${123456789012345678901234567890123}")
out .= "repl_long=" r "`n"
ErrorLevel := 55, cnt := "old"
r := RegExReplace("abc", "z", "X", cnt)
out .= "repl_nomatch=" r "|" cnt "|" ErrorLevel "`n"

; The replacements of an empty match.
r := RegExReplace("ABC", "Z*|A", "x")
out .= "repl_empty_alt=" r "`n"
r := RegExReplace("xy", "x?", "z")
out .= "repl_empty_greedy=" r "`n"
r := RegExReplace("abc", "x*", "-", c1, 2)
out .= "repl_empty_limit=" r "|" c1 "`n"
r := RegExReplace("aa", "a*?", "X")
out .= "repl_empty_lazy=" r "`n"
r := RegExReplace("ab", "(a)?", "X")
out .= "repl_empty_opt=" r "`n"

; The newline options and the invalid option letter.
r1 := RegExReplace("a`nb", "m)^b", "X")
r2 := RegExReplace("a`r`nb", "m)^b", "X")
r3 := RegExReplace("a`nb", "m`n)^b", "X")
r4 := RegExReplace("a`r`nb", "m`r`n)^b", "X")
r5 := RegExReplace("a`rb", "m`r)^b", "X")
r6 := RegExReplace("a`r`nb", "m`a)^b", "X")
r7 := RegExReplace("a`nb", "`nm)^b", "X")
out .= "newline=" (r1 = "a`nb") "|" (r2 = "a`r`nX") "|" (r3 = "a`nX") "|" (r4 = "a`r`nX") "|" (r5 = "a`rX") "|" (r6 = "a`r`nX") "|" (r7 = "a`nX") "`n"
ErrorLevel := 0
p := RegExMatch("ABC", "-i)abc")
out .= "option_dash=" p "|" ErrorLevel "`n"
ErrorLevel := 0
p := RegExMatch("abc", "i)abc")
out .= "option_i=" p "|" ErrorLevel "`n"

; The StartingPos below zero and the StartingPos of zero.
x := "", ErrorLevel := 0
p := RegExMatch("abc", "b", x, -1)
out .= "start_match_neg=" p "|" x "`n"
p := RegExMatch("abc", "c", x, 0)
out .= "start_match_zero=" p "|" x "`n"
r := RegExReplace("a1b2c3", "\d", "X", c2, -1, 5)
out .= "start_replace=" r "|" c2 "`n"
r := RegExReplace("abc", "", "X", c3, -1, 5)
out .= "start_replace_end=" r "|" c3 "`n"

; A high surrogate that no low surrogate follows is an atom that never
; matches, and the alternatives around it still match.
hs := Chr(0xD83D)
out .= "high_surrogate_alt=" RegExMatch("abc", hs . "|a") "`n"
out .= "high_surrogate_repl=" RegExReplace("abc", "(" . hs . ")|(a)", "X") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-regex.txt
ExitApp
