; The parse loop of the v1: the delimiters, the omitted characters and the
; CSV format.
;
; Read in the source of v1.1.37.02 (`script.cpp`, PerformLoopParse and
; PerformLoopParseCSV): the omitted characters are stripped from the leading
; and the trailing end of every field, in the plain delimited format and in
; the CSV format as well.
;
; The answer of this probe is `probe-loop-parse.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
q := Chr(34)

; CSV with omitted characters
r := ""
x := "_a_,_b_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit=" r "`n"

r := ""
x := "_a_b_,c_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_inside=" r "`n"

r := ""
x := q "_a_" q ",_b_"
Loop, Parse, x, CSV, _
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_quoted=" r "`n"

r := ""
x := " a , b "
sp := " "
Loop, Parse, x, CSV, %sp%
{
  r .= "[" A_LoopField "]"
}
out .= "csv_omit_space=" r "`n"

; CSV quotes and commas
r := ""
x := q "a" q q "b" q ",c"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quotes=" r "`n"

r := ""
x := q "a" q "x,b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_after_quote=" r "`n"

r := ""
x := "a,"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_trailing_comma=" r "`n"

r := ""
x := ","
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_only_comma=" r "`n"

r := ""
x := ""
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_empty=" r "`n"

r := ""
x := q "a" q ","
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_trailing_comma=" r "`n"

r := ""
x := q "a" q " , b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quote_spaces=" r "`n"

r := ""
x := q "a" q q q ",b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_pairs=" r "`n"

r := ""
x := q "a,b"
Loop, Parse, x, CSV
{
  r .= "[" A_LoopField "]"
}
out .= "csv_quoted_unclosed=" r "`n"

; Plain delimited format with omitted characters
r := ""
x := "__a__|___|__"
Loop, Parse, x, |, _
{
  r .= "[" A_LoopField "]"
}
out .= "delim_omit=" r "`n"

r := ""
x := "___"
Loop, Parse, x, |, _
{
  r .= "[" A_LoopField "]"
}
out .= "delim_only_omit=" r "`n"

; No delimiters: every character is a field, less the omitted ones
r := ""
x := "a_b_c"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit=" r "`n"

r := ""
x := "___"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit_all=" r "`n"

r := ""
x := "ab_"
Loop, Parse, x, , _
{
  r .= "[" A_LoopField "]"
}
out .= "no_delim_omit_end=" r "`n"

FileAppend, %out%, %A_ScriptDir%\probe-loop-parse.txt
ExitApp
