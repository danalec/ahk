; The `Round(x, n)` of the v1 with the digits of the number and with the
; special values of the double: the infinity and the NaN that the MSVC
; runtime prints in the format of `_stprintf("%0.*f")`.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, `BIF_Round`):
; - the answer is the text of `_stprintf("%0.*f", digits, value)`;
; - a finite number is the decimal text with the digits asked for;
; - the infinity is `1.#INF` (with the minus for the negative one), and the
;   precision shorter than four cuts the marker and lets the next letter
;   round the last one (`1.$`, `1.#J`, `1.#IO`); a longer precision pads
;   the marker with zeros;
; - the NaN of an overflow past the doubles (`Round(1.5, 309)`) is
;   `-1.#IND` followed by zeros up to the precision;
; - `Round(10, 308)` overflows to the infinity of the positive sign and
;   answers `1.#INF` followed by zeros.
;
; The answer of this probe is `probe-round-special.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-round-special.txt
out := ""

out .= "inf=" Round("1e400", 1) "|" Round("1e400", 2) "|" Round("1e400", 3) "|" Round("1e400", 4) "|" Round("1e400", 5) "`n"
out .= "neginf=" Round("-1e400", 1) "|" Round("-1e400", 2) "|" Round("-1e400", 3) "|" Round("-1e400", 4) "|" Round("-1e400", 5) "`n"
out .= "r308=" Round(1.5, 308) "`n"
out .= "r309=" Round(1.5, 309) "`n"
out .= "r310=" Round(1.5, 310) "`n"
out .= "r320=" Round(1.2345, 320) "`n"
out .= "r400=" Round(1.5, 400) "`n"
out .= "rneg=" Round(-1.5, 400) "`n"
out .= "rbig=" Round(123456, 320) "`n"
out .= "rzero=" Round(0, 320) "`n"
out .= "ovf308=" Round(10, 308) "`n"
out .= "ovf308b=" Round(2, 308) "`n"

FileAppend, %out%, %A_ScriptDir%\probe-round-special.txt
ExitApp
