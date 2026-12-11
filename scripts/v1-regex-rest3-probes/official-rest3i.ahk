#NoTrayIcon
; The calls, the conditions and the callouts of the v1.1.37.02.
out := A_ScriptDir "\official-rest3i.official.txt"
FileDelete, %out%
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p, ov)
        FileAppend, % name "|TAKEN|pos=" pos "|ov=[" ov "]`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
; the calls
ask("call1", "abab", "(ab)(?1)")
ask("call-named", "abab", "(?<n>ab)(?&n)")
ask("call-relative", "abab", "(ab)(?+0)|x")
ask("call-recursion", "((a))", "(?R)")
ask("call-infinite", "aaa", "(a(?1)?)")
; the conditions
ask("cond-group", "ab", "(a)?(?(1)b|c)")
ask("cond-named", "ab", "(?<n>a)?(?(n)b|c)")
ask("cond-look", "ab", "(?(?=a)ab|cd)")
ask("cond-recursion", "aa", "(a)(?(R)b|c)")
ask("cond-define", "ab", "(?(DEFINE)(?<d>ab))(?&d)")
; the callouts
ask("callout1", "abc", "(?C1)")
ask("callout-bare", "abc", "(?C)")
ask("callout99", "abc", "(?C99)")
ask("callout-in-group", "abc", "((?C1))")
FileAppend, % "END`n", %out%
ExitApp
