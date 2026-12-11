#NoTrayIcon
; The answers of the tree to the patterns of the probes official-rest3i and
; official-rest3f, one line each, in the shape of the official probe.
out := A_ScriptDir "\tree-rest3i.txt"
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
ask("call1", "abab", "(ab)(?1)")
ask("call-named", "abab", "(?<n>ab)(?&n)")
ask("call-relative", "abab", "(ab)(?+0)|x")
ask("call-recursion", "((a))", "(?R)")
ask("call-infinite", "aaa", "(a(?1)?)")
ask("cond-group", "ab", "(a)?(?(1)b|c)")
ask("cond-named", "ab", "(?<n>a)?(?(n)b|c)")
ask("cond-look", "ab", "(?(?=a)ab|cd)")
ask("cond-recursion", "aa", "(a)(?(R)b|c)")
ask("cond-define", "ab", "(?(DEFINE)(?<d>ab))(?&d)")
ask("callout1", "abc", "(?C1)")
ask("callout-bare", "abc", "(?C)")
ask("callout99", "abc", "(?C99)")
ask("callout-in-group", "abc", "((?C1))")
ask("m-caret-lf", "a" Chr(10) "b", "m)^b")
ask("m-caret-crlf", "a" Chr(13) Chr(10) "b", "m)^b")
ask("plain-dot-crlf", "a" Chr(13) Chr(10) "b", "a.")
ask("plain-dollar-crlf", "a" Chr(13) Chr(10) "b", "a$")
ask("cr-only", "a" Chr(13) Chr(13) Chr(10) "b", "(?m)^b")
FileAppend, % "END`n", %out%
ExitApp
