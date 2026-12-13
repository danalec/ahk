# AutoHotkey gaps report: work order and closed items (§3)

> ← [Gaps report summary](../ahk-gaps-report.md) | Previous: [Behaviour differences (§2)](gaps-behaviour.md)

## 3. The order of the work

1. **The quote that a string of the v1 begins with** (§2.2) — *closed*.
   The check of the name was the work: the v1 reads the tail of a
   list as symbols, and the tree swallowed the complaint.
2. **The point of the operand and the text of a member of the v1** (§2.2) —
   *closed*. The operand of the v1 was the work: it does not end
   at the point, and the tree ended the name at it.
3. **The `ObjBindMethod`** (§1.1) — *closed*. The tree binds
   the method of an object, and the value of it is of the class `BoundFunc`.
4. **The mode of the `Loop Files` of the v2** (§2.3) — *closed*.
   The mode is a set of letters, and the tree refuses the letter that the v2
   refuses.
5. **The second parameter of the `Loop Read` of the v2** (§2.3) — *closed*.
   The tree does what the v2 does: the file is not opened when
   the loop begins, and the `FileAppend` of the body writes to it.
6. **The `Loop Files` of the v1** (§2.2) — *closed*. The v1
   has two forms of the loop of the files, and the tree carried the one whose
   mode is a number and not the one whose mode is a set of letters.
7. **The warnings of the v2** (§2.3) — *closed*. The runtime
   has a warning channel now: the warnings go to the report, and the mode of
   the "StdOut" writes them to the standard output. The three types of the v2
   are carried.
8. **The `#Warn` of the v1** (§2.2) — *closed*. The directive
   of the v1 is carried, and its six types are: the variable of the script that
   is read and never written, the variable of a function that is read and
   never written, the environment variable that is accessed, the local that has
   the name of a global, the class that is overwritten and the line that never
   runs.
9. **The nested classes of the GUI** (§2.3) — *closed*. The classes of the
   controls of a window are members of the class `Gui` and classes of their
   own, and the tables of their members are the ones of the binary.
10. **The load of the v1 that checks the value of a parameter** (§2.2) —
   *closed*. The sweep of the loads -- the script
   `scripts/sweep-v1-loads.py`, which asks the binary of v1.1.37.02 and the
   tree the same line with zero to five parameters -- found the family that
   was not carried: the `ControlGetPos` and the `FileSetAttrib` want a
   parameter that may be left out, the mode of the `GroupClose` is the "A" or
   the "R", the first parameter of the `Thread` is an expression, and the
   command that the machine cannot do is not a failure of the script: the
   `FileSetAttrib`, the `FileCreateDir`, the `FileInstall`, the
   `SetWorkingDir`, the `IniRead`, the `IniWrite` and the `IniDelete` go on
   with the `ErrorLevel` of the machine. The only difference that is left is
   the exclusions of the `WinGetTitle`, and the refusal of it is the same one
   of the v2.
11. **The `%var%` of a variable that has no value** (§2.2) — *closed*. The v1
    refuses the line and ends the thread of the script; the tree answered the
    empty text. The check of the blank name is a rule of its own now, and the
    write of a name that is blank inside a function was refused before.

12. **The target of the family of the windows of the v2** (§2.5) — *closed*.
    The call that names no window asks about the window that the script
    found last, and the tree keeps one now: the `WinExist` puts it there,
    and the tree answers about it the way the v2 answers. The tree kept no
    window at all, and it answered with the window that was in the
    foreground of the machine.
13. **The names of the family that read a window of another program** (§2.5)
    — *closed*. The `WinGetTransparent` of a window of another program reads
    the attributes of the layered window (the source `lib/win.cpp:1859` of
    the v2.0.33), and a window that is not layered has no alpha at all: the
    answer of the official is the empty text. The `WinGetProcessPath` of it
    reads the path of the program with the `QueryFullProcessImageNameW` of
    the kernel32 -- which is of Windows Vista, and the tree resolves it at
    the run, the way the `DwmGetWindowAttribute` is resolved -- and it
    opens the process with the `PROCESS_QUERY_LIMITED_INFORMATION` of the
    official (the source `lib/process.cpp:193` of it). Measured with
    `scripts/measure-window-targets-2.0.33.py`: the nineteen names of the
    family agree with the binary of the official, the nineteen.
14. **The `FileAppend` to the console** — *closed*. The console of the
    official is a text, and the writes of it are appended to that text:
    the `FileAppend("a`n", "*")` and the `FileAppend("b", "*")` leave the
    `a\nb` there, and the line break of the first write is not a blank
    line between them. The report of the tree is a list of lines, and the
    list alone cannot say that a write ends with a line break: the report
    carries the text of the console beside the list, in the `console` of
    it. Measured on the binary of the v2.0.33 and of the v1.1.37.02: the
    console of the tree is the console of the official, write after write.
15. The line of the v1 that is a name that the script builds — *closed*.
    Measured on the binary of the v1.1.37.02: the `%A%`
    alone is refused with "This line does not contain a recognized
    action.\n     Specifically: %A%", and the text that is named is the
    line of the script -- the spaces that surround it are not a part of
    it. The v1 has no expression that is a statement of its own, and a
    name that the script builds is a name and not a value.
    The tree refuses the line now, and it names the line of the script:
    the text of the tokens cannot say that the line was `%A%\%B%`, and
    the text of the line is the text of the script. The v2 keeps the name
    as a statement of its own, and it may be written to.
    The probe is `scripts/measure-the-open-items.py`.
16. The refusal of the v2 that comes after the refusal of a line — *closed*.
    Measured on the binary of the v2.0.33: the script is
    loaded in two phases -- the lines of it are read and classified, and
    the expressions of them are parsed after -- and the refusal of the
    load is the one that is reported, whatever the order of the lines.
    The rule is measured in `scripts/measure-the-phases.py`: the refusal
    of the load wins over the refusal of an expression, and the first
    refusal of each phase is the one that is reported. The refusals of
    the load are these, and they are the ones that the probe paired with
    the refusal of an expression:
    - "Unexpected declaration." -- the declaration at the top level;
    - "Unexpected \"}\"" -- the brace that closes nothing;
    - "Missing \"}\"" -- the block that is not closed;
    - "Missing \")\"" -- the parenthesis that is not closed, in a line and
      in an expression alike;
    - "Unexpected \"Else\"" -- the else that has no if before it;
    - the text that is not closed -- the quote that no text closes;
    - the directive that is not one -- the line holds no action, and the
      hash of it is in the text that is named;
    - "Duplicate label." and "Duplicate hotkey.".
    Every other refusal is the refusal of an expression, and the first one
    of them is the one that is reported when the load has none.
    The tree parses the script in one pass, and the first refusal in the
    order of the lines was the one that it reported. The parser goes on
    after the refusal of an expression now: the statement that failed is
    skipped, the state of the parser is the one that it had before it --
    the depth of the blocks, the scope of the functions and the hotkeys are
    the things that the refusal of the load is decided by -- and the
    refusal of the load is the one that is reported. The text that is not
    closed is a refusal of the load, and the lexer keeps it and the parser
    refuses it.
    The statement that failed is not ended by its braces alone: the `else`
    and the `catch` and the `finally` that follow the body of a construct
    are a part of it, and the skip of the statement carries them.
    What is left of it: the refusals of the lexer that are of an
    expression -- the illegal character and the name that begins with a
    number -- stop the script at once, and the lexer has to keep them too.
    It is the item 20 below.
    The v1 has no such phase: the first refusal in the order of the lines
    is the one that the official of the v1 reports, in every case that was
    measured -- the declaration of the second line and the line that holds
    no action of the first one, and the call of a name that is not a
    function of the second one. The change is for the v2 alone.
17. The call of the v1 that carries a continuation section — *closed*.
    Measured on the binary of the v1.1.37.02: the call
    that carries a continuation section is named with the text of the
    section -- the `MyFunction("` and the text that the section holds --
    and the text of the section is the text of the lines of it.
    The tree named it with the text of the line only -- the `MyFunction("`
    -- because the section is a text that the line holds, and the text of
    the line did not carry it. The line of a text that holds a section is
    the line of the script with the section in it now, and the name of the
    call carries it.
    The probe is `scripts/measure-the-open-items.py`.
18. The section of the v1 whose lines begin with a hash — *closed*.
    Measured on the binary of the v1.1.37.02: the lines of a
    section are the text of the line, and the hash of them is a character of
    it and not the hash of a directive: the `x =` and a section whose lines
    begin with a hash is a script that loads, and the value of it is the text
    of the section.
    The tree refused the script with "This line does not contain a recognized
    action." and named the line of the section: the text of a line that a
    section joined is read again as code, and the hash that follows a newline
    of it was taken for the hash of a directive. The number of the line of the
    merged text does not go up now, and the hash of it is a character of the
    text.
19. The line of the v1 that begins with a comma — *closed*.
    Measured on the binary of the v1.1.37.02: the line that
    begins with a comma continues the statement of the line before it, and
    the text of the two is one: the `SystemCursors = 32512IDC_ARROW,` and
    the `,32516IDC_UPARROW,` that comes on the next line are one assignment,
    and the value of it is the text of the two.
    The tree refused the line that comes with "Function calls require a space
    or ""("".  Use comma only between parameters.": the continuation is
    carried by the commands of the v1 and by the declarations of it, and the
    legacy assignment of it did not carry it. The text of the legacy
    assignment goes on with the lines that begin with a comma now.
    With the items 17 and 18, the file of the upstream that carries all of
    them -- the "Continuation MIX 2025-06.ah1" -- is refused by the tree
    with the refusal of the official: "Call to nonexistent function." and
    the text of the section of the call.
20. The percent sign of the v2 that does not close a name — *closed*.
    Measured on the binary of the v2.0.33: the name that the
    percent sign opens ends at the percent sign that closes it, and the
    bracket that comes before it and closes nothing is the failure: the
    `MsgBox % "[" str1 "]")` is refused with "Unexpected ")" and the line,
    and not with the missing ending of the name. The bracket that opens and
    does not close is a failure too: the `x := % "a" {` is refused with
    "Missing "}"" and the line, and the `x := % "a" [1` with "Missing "]"" and
    the line. The bracket that closes itself is not a failure: the
    `x := % "a" (1)` is refused with "Missing ending "%"" and the text of the
    name.
    The tree refused the script with "Missing ending "%"" and the text of the
    percent sign: it read the percent sign as the beginning of a name that
    the script builds, and it did not look at the bracket that came after it.
    The tree looks at it now, and the bracket that closes nothing is the
    failure of the statement: the parenthesis that closes the call of the v2
    is not a part of the text that the refusal names.
    The brackets that the name holds are counted from the statement: the
    parenthesis that closes the call that holds the name is not a bracket
    that closes nothing, and the `Tray.Add(arg3, % arg3)` is refused with
    "Missing ending "%"" and the text of the name, and not with the
    parenthesis of the call.
    The two refusals of the lexer that are of an expression are fixed too:
    the illegal character and the name that begins with a number. The
    official refuses the `x := %a%`b` with "Illegal character in
    expression." and the `x := 12abc` with "This variable name starts with
    a number, which is not allowed:", and both are the refusals of an
    expression -- the `Static A := 1` and the `x := 12abc` are refused by
    the official with the declaration. The lexer kept them and refused the
    script at once, so the refusal of the load that comes before them was
    never read. The lexer keeps them now and the parser refuses them.
    The upstream is refused by the tree with the refusal of the official in
    the two dialects: the "Accumulated Errors 01.ah1" with "Unexpected
    declaration.", the "Continuation MIX 2025-06.ah1" with "Call to
    nonexistent function." and the text of the section of the call (the line
    282), and the "Continuation MIX 2025-06.ah2" with "Missing """ and the
    text of its hundred and seventy-fourth line.
    The probe is `scripts/measure-the-percent-sign.py`.
21. The percent sign of the value of a legacy assignment of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the value
    of the legacy assignment is a parameter of the v1, and the percent sign of
    it is checked when the script loads: the `x = 5 % 2` is refused with "This
    parameter contains a variable name missing its ending percent sign." and
    the text of the value.
    The tree loaded the script. The value of the legacy assignment is a
    parameter of the v1 now, and the percent sign of it is checked like the
    percent sign of the parameters of the commands. The value that is an
    expression of the v1 -- the one that begins with a percent sign and a
    space -- names the operand of the percent sign: the `x = % %` is refused
    with the operand "%".
22. The line of the refusal of the bracket that is not closed — *closed*.
    Measured on the binary of the v2.0.33: the line of the
    refusal is the line of the bracket that opens the one that is not closed,
    and not the line where the script ends: the `x := [` of one line and the
    `1` of the next are refused with the line of the first, and the text that
    the refusal names is the statement whole.
    The tree named the line where the script ended. The parser names the line
    of the bracket that opens the one that is not closed now.
23. The byte order mark in the text of the refusal of a directive — *closed*.
    Measured on the binary of the v2.0.33: the byte order mark
    names the encoding of the script, and it is not a part of the line that
    the refusal of the directive names: the `#Include <v2DynGui>` of a script
    that begins with the mark is refused with the directive and not with the
    mark.
    The tree named the mark with the directive: the ninety-nine files of the
    upstream that begin with the mark were refused with the mark and the
    directive, and the official refused them with the directive alone. The
    runner takes the mark away before it reads the directives of the script.
24. The line that the v1 refuses when it ends with a name that the script
    builds — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the line
    of the v1 that begins with the percent sign holds no action, and not only
    when the name that the script builds is the whole of it: the `%A% + 1` is
    refused with "This line does not contain a recognized action." and the
    text of the line, and the refusal of it comes before the check of the
    names.
    The tree loaded the `%A% + 1`, and the `%A%\%B%` of the
    "A_LoopRegSubKey_conversion.ah1" of the upstream was refused with the text
    of the second line of it: the tree read the percent sign that closes the
    name as an operator, and the line went on to the next one. The v1 refuses
    the line that begins with the percent sign, and the text of it is the text
    of the script.
    The line that writes to a name that the script builds is an action: the
    `%a% := 7` is a script that loads, and the refusal of the line that holds
    no action is the refusal of the line that is not an assignment.
25. The backslash of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the
    backslash is a letter of a name of the v1, and it is an illegal character
    in an expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `A\B := 1` | refused at the load: *"The following variable name contains an illegal character:\n\"A\\B\""* | the same |
    | `x := a\b` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |

    The tree read the backslash as a name of its own, and the name of it is
    not a legal name of a variable: the `A\B := 1` was refused with "This
    line does not contain a recognized action." and the `x := a\b` with "The
    following variable name contains an illegal character:" and the name "\".
    The lexer reads the backslash as a letter of a name now, and the name of
    the target of an assignment is the name of a variable: the `A\B := 1` is
    refused with the name "A\B", and the legacy assignment with it as well.
    The backslash that is not in a name is an illegal character in an
    expression, and the parser refuses it with the symbol that begins at it:
    the `x := a\b` is refused with "\b".

    The tree agrees with the official in the other places too: the
    `x := A\B`, the `x := a\b.c`, the `x := a[1\2]`, the `f\g() {`, the
    `x := 1, A\B` and the `x := %a\b%` are refused with the symbol that begins
    at the backslash, and the `A\B` alone on a line is a line that holds no
    action, and the `A\B:` is a label that the official loads.

    Two places where the official refuses the backslash and the tree does not
    are the gaps of other items, and the quote of the v1 is refused the same
    way in them: the condition of an `if` does not report the failure of it
    (`if (a\b = 1)`), and the name that the script builds as the target of
    an assignment is not the one of the official (`a\b% := 1`).

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
26. The failure of a character of the condition of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the v1
    reads the characters of the condition before it reads the condition as an
    expression, and the complaint of the characters is reported: the
    `if (a\b = 1)` is refused with "The leftmost character above is illegal
    in an expression." and the symbol that begins at the backslash, and the
    `if (a"b")` with "The following variable name contains an illegal
    character:" and the name "a"b"".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (a\b = 1)` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |
    | `if (a"b")` | refused at the load: *"The following variable name contains an illegal character:\n\"a\"b\""* | the same |

    The tree swallowed the failure of the condition: the `if (a\b = 1)` and
    the `if (a"b")` were scripts that loaded, and the condition was false.
    The complaint of a character of the condition is reported now, and the
    complaint of the condition as an expression is not: the `if := 5` and the
    `if 1 := 5` are accepted, the condition is false, and the body of the
    construct does not run.

    The `while` is a construct of the same family, and the failure of its
    condition is reported the same way. The point of a member and the text of
    a member are complaints of their own -- the `if (a.)` is refused by the
    official with "Ambiguous or invalid use of "."." and the tree does not
    refuse it -- and they are gaps of their own: the tree refuses the
    `x := a.` with a "Syntax error." and not with the complaint of the
    official.

    The legacy condition of the v1 -- the `if x = 1` -- has a name of its own,
    and the name is the name of a variable: the `if a\b = 1` is refused with
    "The following variable name contains an illegal character:" and the name
    "a\b", and the `if a"b" = 1` with the name "a"b"". The form that is not a
    comparison is refused the same way: the `if a\b in c` is refused with the
    name "a\b". The complaint of the form comes first: the `if a\b between c,
    d` is refused with "BETWEEN requires the word AND.".
    The name of the legacy condition is the symbol that goes to the operator
    and not the token of it, and that is a gap of its own: the `if a;b = 1` is
    refused by the official with the name "a;b" and the tree does not refuse
    it.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
27. The percent sign of the name of the target of an assignment of the v1 —
    *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the
    target of an assignment is a name that the script builds, and the
    percent sign of it has to be closed: the `a\b% := 1` is refused with
    "This parameter contains a variable name missing its ending percent
    sign." and the operand "a\b%", and the `a"b% := 1` with the operand
    "a"b%".

    | The script | The v1 | The tree |
    |---|---|---|
    | `a\b% := 1` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\b%"* | the same |
    | `a"b% := 1` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\"b%"* | the same |

    The tree read the percent sign as the operator of an expression, and the
    failure of the name was a "Syntax error." and the text of the rest of the
    line: the `a\b% := 1` was refused with "Syntax error." and the text
    ":= 1", and the `a"b% := 1` with the same.
    The name that the percent sign opens is closed by a percent sign of the
    same operand, and the operand that holds no percent sign that closes it
    is a name that is not closed: the tree refuses it with the complaint of
    the official and the operand of it.

    The complaint is the one of every name that the script builds, and the
    tree refused the `x := %a` with it before: the `a% := 1` is refused with
    the operand "a%", the `a%5 := 1` with the operand "a%5", and the legacy
    assignment `a\b% = 1` with the operand "a\b%". The name that closes is a
    name: the `a%b% := 1` is a script that loads.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
28. The point of a member and the text of a member -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the point
    of a member that reaches into nothing is a complaint of its own, and the
    text of a member is a complaint of its own, and the v1 refuses them where
    they are -- in a condition and in an expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (a.)` | refused at the load: *"Ambiguous or invalid use of \".\"\n     Specifically: .)"* | the same |
    | `x := a.` | refused at the load: *"Ambiguous or invalid use of \".\"\n     Specifically: ."* | the same |
    | `if (a."b")` | refused at the load: *"This character is not allowed here.\n     Specifically: \"b\")"* | the same |

    The tree refused the `x := a.` with a "Syntax error." and the text of the
    rest of the line, and the `if (a.)` and the `if (a."b")` were scripts
    that loaded: the complaint of the condition was swallowed, and the point
    of a member and the text of a member are complaints of their own.
    The two complaints are refused now, and the complaint of the character of
    the condition is reported: the `if (a.)` and the `while (a.)` are refused
    with the complaint of the point, and the `if (a."b")` and the
    `while (a."b")` with the complaint of the text of the member.

    The text that is named is the rest of the line, from the point: the
    `x := a. + 1` is refused with the point and the operator that comes after
    it, the `x := a..b` with the two points, and the `x := a.b.` with the
    point that comes after the member. The dot that has a space before it is
    the operator of the concat of the v2, and the v1 loads it: the
    `x := a . b` is a script that loads.
    The member that is there is not a complaint: the `x := a.b` and the
    `if (a.b)` are scripts that load, and the member of a name that the
    script builds is refused the way it was before: the `x := a.b%c` with the
    point and the name that the script builds.
    The quote of the name is refused the way it was before: the `if (a"b")`
    is refused with "The following variable name contains an illegal
    character:" and the name "a"b"".

    The v2 does not have these two complaints: the `x := a.` is refused with
    a "Syntax error." and the `x := a."b"` with an "Illegal character in
    expression.", and the tree refuses them the same way.
    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-point-of-a-member.py`.
29. The name of the legacy condition -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the name
    of the legacy condition is the symbol that the script wrote and not the
    token of it, and the semicolon is a part of the symbol.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a;b = 1` | refused at the load: *"The following variable name contains an illegal character:\n\"a;b\""* | the same |
    | `if a;b in c` | refused at the load: *"The following variable name contains an illegal character:\n\"a;b\""* | the same |

    The tree named the token of the condition and not the symbol, and the
    `if a;b = 1` was a script that loaded. The name of the legacy condition
    is the run of the characters that are glued to each other, and the space
    ends it: the `if a;b = 1` is refused with the name "a;b", the
    `if a;b;c = 1` with the name "a;b;c", and the `if 1;b = 1` with the name
    "1;b". The form that is not a comparison names the symbol as well: the
    `if a;b in c` is refused with the name "a;b".

    The space and the comma end the symbol, and the semicolon that has a
    space before it is the comment of the line: the `if a b = 1`, the
    `if a, b = 1` and the `if a ; b = 1` are scripts that load. The point
    ends the symbol too, and the `if a. = 1` is not the legacy form: it is
    refused with the complaint of the point.
    The quote and the backslash of the name are refused the way they were
    before: the `if a"b" = 1` with the name "a"b"" and the `if a\b = 1` with
    the name "a\b".

    The `if a;b,b = 1` is not the legacy form either -- the comma ends the
    symbol -- and the official refuses it with the complaint of the
    expression ("The leftmost character above is illegal in an expression."
    and the symbol that begins at the semicolon). That is the family of the
    item 26, and it is the item 30 below.
    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-point-of-a-member.py`.

30. The semicolon of the v1 in the line of an `if` -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the comma
    ends the symbol of the legacy condition, and the line is not the legacy
    condition any more -- it is an expression -- and the semicolon that is
    glued to the token that comes before it is an illegal character in an
    expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a;b,b = 1` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;b"* | the same |
    | `if a;b` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;b"* | the same |
    | `if (1) x;y` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;y"* | the same |

    The tree loaded the three of them. The condition of the `if` of the v1 is
    the legacy condition when a name comes first, and the symbol of it is the
    name of a variable -- the `if a;b = 1` is refused with the name "a;b" (the
    item 29) -- and the line that is not the legacy form is read as an
    expression. The complaint of the character was swallowed in it, and the
    tail of the `if` was swallowed too: the tail is read as a text, and the
    text is not an expression.

    The rule is the one of the item 26 -- the complaint of a character of the
    condition is reported -- and the tail of the `if` of the v1 is read as an
    expression as well: the `if (1) x;y` is refused with the symbol that
    begins at the semicolon, and the `if (1) FileAppend, a;b, *` with the
    symbol ";b".

    The symbol that begins at the semicolon ends at the space and at the
    punctuation: the `if a;` and the `if a; b` are refused with the
    semicolon alone, and the `if a.b;c = 1` with ";c" -- the point ends the
    symbol of the legacy condition, and the line is an expression.

    The cases that the item 29 closed keep their answer -- the `if a;b = 1`,
    the `if a;b;c = 1` and the `if 1;b = 1` are refused with the name of the
    symbol -- and the space, the comma and the semicolon that has a space
    before it end the symbol: the `if a b = 1`, the `if a, b = 1` and the
    `if a ; b = 1` are scripts that load. The hash is not an illegal
    character of the v1: the `if a#b` and the `if (1) #x` are scripts that
    load.

    The v2 does not change: the `x := a;b` and the `if a;b` are refused with
    "Illegal character in expression." and the symbol ";b", and the tree
    refused them the same way before the change and refuses them the same way
    now.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-semicolon.py`.

31. The backtick in the tail of the `if` of the v1 -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the tail
    of the `if` of the v1 is read as an expression, and the names of it are
    the names of variables -- the name of a parameter of the command of the
    tail is a name and it is checked -- and the escape that the name carries
    is expanded before the name is looked at.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) FileAppend, a`b, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\""* | the same |
    | `if (1) MsgBox, a`b` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\""* | the same |
    | `if (1) FileAppend, a"b, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a\"b\""* | the same |
    | `if (1) FileAppend, a\b, *` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |
    | `if (1) FileAppend, a`n, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a\n\""* | the same |
    | `if (1) FileAppend, a`%b, *` | a script that loads | a script that loads |

    The tree loaded the five first ones: the tail of the `if` was read as a
    text, and the names of it were not checked -- the complaint of the name of
    the `if (1) a`b` came from the condition, and the parameters of the
    command of the tail were texts and not names.

    The tail of the `if` of the v1 is read as an expression now, and the names
    of it are checked: the parser refuses the name that the escape made, the
    way it refuses the backslash of an expression, and the complaint of a
    character of the expression comes before the complaint of the name (the
    `if (1) FileAppend, a`b;c, *` is refused with the symbol that begins at
    the semicolon).

    The escapes that the name of the v1 carries are the ones of the binary:
    the escape that carries a space or a tab ends the name, the escape that
    carries a newline keeps the newline in the name (the `x := a`n` is the
    name "a\n", and it is refused with it), and the escape at the end of the
    line carries nothing and is dropped (the `if (1) a`b`` is the name
    "a<backspace>").

    The name that carries a percent sign is a text and not the name of a
    variable: the `x := a`%b` is the text "a%b" and it loads, and the name of
    a variable may not carry it (the `a`%b := 5` is refused with the name
    "a%b"). The null ends the name in the v1: the `x := a`0` loads.

    The v2 does not change: the `x := a`b` is refused with "Illegal character
    in expression." and the symbol "`b", and the tree refused it the same way
    before the change and refuses it the same way now.

    What is left of the family: the complaint of the name comes before the
    complaint of a character of the expression when the name is in the
    condition of the `if` (the `if (1) a`b;c, *` is refused with the name and
    the official refuses it with the semicolon), and the name of the call is
    the text of the script and not the name that the escape made (the
    `if (1) a`b(1)` is refused with "Call to nonexistent function." and the
    text "a`b(1)"). The quote of the name has the same complaint, and it is a
    gap of its own.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backtick.py` (42 cases).

32. The order of the complaints of the v1, and the names that are not looked
    at — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the v1
    reads the name and the character that ends it, and the complaint of the
    character comes before the complaint of the name -- the character is the
    one that is glued to the name. The name of a call is the name that the
    escape made, and the percent sign that the escape carries does not open
    the name of a variable.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a`b;c, *` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;c"* | the same |
    | `if (1) a`b(1)` | refused at the load: *"Call to nonexistent function.\n     Specifically: a<backspace>(1)"* | the same |
    | `StringLen, out, a`%b` | refused at the load: *"The following variable name contains an illegal character:\n\"a%b\""* | the same |
    | `x := a`b` (the v2) | refused at the load: *"Illegal character in expression.\n     Specifically: <backspace>"* | the same |

    The tree refused the `if (1) a`b;c, *` with the complaint of the name,
    and the tree loaded the `StringLen, out, a`%b`. The order of the two
    complaints is the order of the checks of the parser: the tree looked at
    the name when it read it, and the character that ends it came after it.

    The character that ends the name is the one that is glued to it: the
    `x := a`b;c` is refused with the semicolon, and the `x := a`b + 1;c` and
    the `x := a`b ;c` with the name. The text of the complaint of a character
    has the escape expanded: the `x := 1;a`b` is refused with the symbol
    ";a<backspace>", and the `x := a`b` of the v2 with the character that the
    backtick carries.

    The name of a call is the name that the escape made: the `if (1) a`b(1)`
    is refused with "Call to nonexistent function." and the name
    "a<backspace>(1)", and the `if (1) a`b`c(1)` with the name
    "a<backspace>c(1)". The name of a call that carries a quote is the name
    as it was written -- the `if (1) a"b(1)` with the name "a"b"(1)" -- and
    the name of the call of a name that the script builds is not refused: the
    `if (1) %v%(1)` is a script that loads.

    The percent sign that the escape carries is a literal, and the name that
    carries it is not a legal name of a variable: the `StringLen, out, a`%b`
    is refused with the name "a%b", and the `Loop, Parse, a`%b, "|"` with the
    same name. The percent sign that is not carried by the escape opens the
    name of another variable: the `StringLen, out, a%b` is refused with "This
    parameter contains a variable name missing its ending percent sign." and
    the text "a%b", and the `StringLen, out, a%b%` is a script that loads.
    The name of a variable that the escape made is a text in an expression:
    the `x := a`%b` is a script that loads, and the name of a variable may
    not carry the percent sign (the `a`%b := 5` is refused with the name
    "a%b").

    The v2 does not change: the backtick of the v2 is the escape character,
    and the complaint of it names the character that it carries -- the `x :=
    a`b` is refused with "Illegal character in expression." and the character
    that the backtick carries, and the `if a`b` with the same complaint and
    not with the complaint of the body that is not there.

    The cases that the items 26, 29, 30 and 31 closed keep their answers (the
    `if a;b = 1` with the name "a;b", the `if a;b,b = 1` and the `if a;b` with
    the semicolon, the `if (a\b = 1)` with the backslash, the `if (a"b")` with
    the name "a"b"" and the `if (1) FileAppend, a`b, *` with the name
    "a<backspace>"), and the corpus of the upstream is refused by the tree
    with the refusal of the official in the two dialects.

    The probe is `scripts/measure-the-order-of-the-complaints.py` (54 cases).

33. The name that carries an escape and then a quote — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the name
    of the v1 carries the quote, and the escape that it carries does not end
    it: the `if (1) a`b"c, *` is refused by the official with "The following
    variable name contains an illegal character:" and the name
    "a<backspace>"c"".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a`b"c, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\"c\""* | the same |
    | `if a`b"c` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\"c\""* | the same |

    The name of the tree ended at the escape: the lexer did not carry the
    quote of a name whose escape made a character, and the name that the
    official names is the name with the escape expanded and the quote that
    comes after it. The order of the complaints is the one of the item 32: the
    quote is not a character that is illegal in an expression, and the
    complaint of the name is the one that is reported.

    The symbol of the v1 that carries a quote is read whole now, and the
    escapes of it are expanded: the quote that comes before the escape is a
    part of the name too -- the `if (1) a"b`c, *` is refused with the name
    "a"bc" -- the two quotes are a part of it -- the `if (1) a`b""c, *` with
    the name "a<backspace>""c" -- and the name of a call is the name that the
    escape made -- the `if (1) a`b"c(1)` is refused with "Call to nonexistent
    function." and the name "a<backspace>"c(1)".

    The name of a label of the v1 is the text that comes before the colon,
    and it may not carry the escape character: the `a`b:` is refused by the
    official with "This line does not contain a recognized action." and the
    text of the name, and the `a"b:` is a label that the official loads. The
    escape of the comment flag is the one that may be there: the `a`;b:` is a
    label that the official loads, and the `#CommentFlag @@` makes the `a`@b:`
    a label that is refused. The tree refuses the labels that carry an escape
    now, with the text of the name as the script wrote it, and the `a"b:` and
    the `a`;b:` are still labels that load.

    The corpus carries one of them -- the
    "@LBL,HK,HS,FUNC\2025\LabelNames 01.ah1" of the upstream has a label whose
    name begins with the escaped semicolon -- and the tree loads it as the
    official loads it.

    The cases that the items 26, 29, 30, 31 and 32 closed keep their answers
    -- the probe `scripts/measure-the-order-of-the-complaints.py` says the
    same for the fifty-four cases of it -- and the probe of this item is
    `scripts/measure-the-quote-and-the-percent-sign.py` (31 cases).

    The v2 does not change: the backtick of the v2 is the escape character,
    and the `x := a`b"c` is refused by the official v2 with "Missing """ and
    the tree with "Illegal character in expression." -- the tree refused it
    the same way before the change and refuses it the same way now.

34. The percent sign in the tail of the `if` of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the tail
    of the `if` of the v1 is read as an expression, and the percent sign that
    opens the name of a variable is refused in it: the `if (1) a%b` is refused
    by the official with "This parameter contains a variable name missing its
    ending percent sign." and the text "a%b".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a%b` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"* | the same |
    | `if (1) a%b(1)` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"* | the same |

    The expression of a statement refuses the percent sign -- the `x := a%b`
    is refused with the same complaint -- and the tail of the `if` does not:
    the failure of the expression of the tail is the failure of a text that is
    a parameter of a command, and the tree swallows it.

    The complaint of the percent sign is reported in the tail of the `if` and
    in the condition of it now: the `if (1) FileAppend, a%b, *` is refused
    with the same complaint and the same text, the `if (1%b) x` and the
    `while (1%b) x` with the text "1%b", the legacy condition `if a%b = 1`
    with the text "a%b", and the name that the script builds and does not
    close -- the `if (1) %v` -- with the text "%v". The name that the script
    builds and closes is a script that loads: the `if (1) %v%` loads, and the
    `if (1) %%` is refused with "Empty variable reference (%%)." and the text
    "%%".

    The v2 does not change: the `if (1) a%b` is refused by the official v2
    with "Missing ending "%"" and the text "a%b", and the tree refuses it
    the same way, and it refused it the same way before the change.

    The probe of this item is
    `scripts/measure-the-quote-and-the-percent-sign.py` (31 cases).

35. The name that carries an escape and then a quote, in the v2 — *closed*.
    Measured on the binary of the v2.0.33: the text that is
    not closed is refused when the lines of the script are read, and the
    refusal of the load is the one that is reported: the `x := a`b"c` is
    refused with the refusal of the quote that is not closed and the line of
    the script, and not with the complaint of the backtick, which is a
    refusal of an expression.

    | The script | The v2 | The tree |
    |---|---|---|
    | `x := a`b"c` | refused at the load: *"Missing \"\"\"\n     Specifically: x := a`b\"c"* | the same |
    | `if a`b"c` | refused at the load: *"Missing \"\"\"\n     Specifically: if a`b\"c"* | the same |
    | `if a`b"c = 1` | refused at the load: *"Missing \"\"\"\n     Specifically: if a`b\"c = 1"* | the same |
    | `x := a"b | refused at the load: *"Missing \"\"\"\n     Specifically: x := a\"b"* | the same |
    | `x := a"b`c` | refused at the load: *"Missing \"\"\"\n     Specifically: x := a\"b`c"* | the same |

    The tree stopped the name at the escape and refused the expression: the
    complaint of the backtick came before the refusal of the load. The v2
    loads the script in two phases -- the lines of it are read and
    classified, and the expressions of them are parsed after -- and the
    refusal of the load is the one that is reported, whatever the order of
    the lines (the item 16). The text that is not closed is a refusal of the
    load, and the parser looks for it in the statement that it skips: the
    refusal of the load is the one that is reported, and the complaint of
    the expression of the same line comes after it.

    The neighbours keep their answers: the `x := a`b` is refused with
    "Illegal character in expression." and the character that the backtick
    carries, and the `x := a`b"c"` and the `x := a`b""c` with the same
    complaint: the quote of the first one is closed, and the two quotes of
    the second one are a text.

    The v1 does not change: the `x := a`b"c` is refused by the official v1
    with "The following variable name contains an illegal character:" and
    the name "a<backspace>\"c", and the tree refuses it the same way (the
    item 33).

    The probe of this item is
    `scripts/measure-the-name-and-the-line.py` (60 cases).
36. The text of the line that holds no action, in the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the text
    that the refusal names is the text of the script, and not the name that
    the escape made.

    | The script | The v1 | The tree |
    |---|---|---|
    | `a`b` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`b"* | the same |
    | `a`b"c` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`b\"c"* | the same |
    | `a"b`c` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a\"b`c"* | the same |
    | `a`:b` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`:b"* | the same |

    The tree expanded the escape before naming the line, and the spaces of
    the script were not a part of the text: the `a  b` was the text "a b".
    The text that the refusal names is the text of the script: the escape
    is not expanded, and the spaces of the script are in it.

    The comment that ends the line is not a part of the text, and the escape
    that comes before the comment flag is not a part of it either: the
    `a`b ; comment` is the text "a`b", and the `a`;b` is the text "a;b".

    The text begins at the name of the command: the action of a hotkey is
    not at the start of the line, and the `a::b, c` is the text "b, c".

    The label twin keeps its answer: the `a`b"c:` is refused with the text
    "a`b\"c:" (the item 33), and the `a"b:` is a label that the official
    loads. The line that holds no action with a quote keeps it too: the
    `a"b` is the text "a\"b".

    The probe of this item is
    `scripts/measure-the-name-and-the-line.py` (60 cases).

37. The backslash of the v2 — *closed*.
    Measured on the binary of AutoHotkey v2.0.33: the
    backslash is not a letter of a name of the v2, and it is an illegal
    character in an expression: the `x := a\b` is refused with "Illegal
    character in expression." and the text that begins at it.

    | The script | The v2 | The tree |
    |---|---|---|
    | `x := a\b` | refused at the load: *"Illegal character in expression.\n     Specifically: \b"* | the same |
    | `A\B := 1` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: A\B := 1"* | the same |

    The tree refused the `x := a\b` with an "Unexpected" that names the
    backslash, and the line of the script, and the `A\B := 1` with a
    "Syntax error." and the text that comes after the backslash. The v2 has
    its own rule, and the tree does
    not follow it yet: the backslash is the fourth character of the v2 that
    may not be in the script -- the hash, the semicolon and the backtick are
    the three others -- and the complaint of it names the text that begins
    at it.

    The line that begins with a name and that carries the backslash is a
    line that holds no action: the `A\B` and the `A\B := 1` are refused
    with "This line does not contain a recognized action." and the line of
    the script, and the `A.B\C := 1` too. The item that is the target of the
    assignment is an expression of the v2, and the complaint of the
    backslash is the one of the expression: the `A[1]\B := 1` is refused
    with "Illegal character in expression." and the text that begins at the
    backslash.

    The name that the script builds is refused the same way, and the
    complaint of the backslash comes before the one of the name that is not
    closed: the `x := %a\b%` is refused with "Illegal character in
    expression." and the "\b%".

    The condition of the `if` and of the `while` is an expression, and the
    text that is named ends at the bracket that closes it: the `if (a\b)`
    is refused with "Illegal character in expression." and the "\b)", and
    the `if (a\b = 1)` with the "\b = 1)".

    The parameter of a command is refused before the expression of it is
    read: the `MsgBox, a\b` is refused with "Function calls require a space
    or \"(\"".  Use comma only between parameters." and the line of the
    script, and the tree refused it the same way before the change and
    refuses it the same way now.

    The backslash of a text is a backslash: the `x := "a\b"` is a script
    that loads.

    The v1 does not change: the backslash is a letter of a name of the v1
    (the item 25), and the tree refuses the cases of it the way it did.

    The probe of this item is `scripts/measure-the-backslash.py` (69 cases).
38. The padding of the complaint of the `between` of the legacy `if` of the
    v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the word
    of the form is replaced by a comma and by the spaces that keep the length
    of the line, and the name that an escape made is shorter than the name
    that the script wrote.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a`b between c, d` | refused at the load: *"BETWEEN requires the word AND.\n     Specifically: if a`b ,       c, d"* | the same |
    | `if x between` | refused at the load: *"BETWEEN requires the word AND.\n     Specifically: if x ,      "* | the same |

    The tree computed the width of the padding from the tokens of the line
    and not from the line of the script: the escape of the v1 made the name
    shorter, and the padding of the tree was one space short of the padding
    of the official. The text that is named is the line of the script, and
    the word of the form is replaced by a comma and by the six spaces that
    keep the length of the line.

    The bound that is not there is padded too: the `if x between` is
    refused with the six spaces that the word of the form takes, and the
    tree named the line of the condition with the comma alone.

    The spaces that come after the word are a part of the text, and the
    comment that ends the line is not: the `if x between 1 ; comment` is
    refused with the "1" and not with the comment, and the tab of the `if x
    between<TAB>1` is a part of the text.

    The other complaints of the v1 that name the text of the line are right
    -- the `in`, the `contains` and the `not in` -- and the `is` does not
    name the type of it: the `if x is 1` is refused by the official with
    "Parameter #2 invalid." and the "1", and the tree does not name the
    "1". That is a gap of its own, and it is closed in the item 39 below.

    The probe of this item is `scripts/measure-the-between.py` (22 cases).
39. The `is` of the legacy condition of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the `is`
    of the legacy `if` of the v1 names the type that was written, and the tree
    named the words of the complaint alone.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if x is 1` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1"* | the same |
    | `if x is Object` | refused at the load: *"Parameter #2 invalid.\n     Specifically: Object"* | the same |
    | `if x is not 1` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1"* | the same |
    | `if x is 1 or 2` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1 or 2"* | the same |
    | `if x is between 1 and 2` | refused at the load: *"Parameter #2 invalid.\n     Specifically: between 1 and 2"* | the same |
    | `if x is` | refused at the load: *"\"is\" requires at least 2 parameters.\n     Specifically: if x"* | the same |

    The type that the v1 does not know is refused with the words of the
    complaint and with the text of the type, and the text is the text of the
    script: the `if x is 1 or 2` is refused with the "1 or 2", and the
    `if x is between 1 and 2` with the "between 1 and 2" -- the word that
    comes after the `is` is a part of the text of the type, and the type is
    not one of the twelve types that the v1 knows. The name of a class of the
    v2 is not one of them: the `if x is Object` is refused with the "Object".

    The type that is not there wants a parameter, and the name of the form is
    the word of the form with the `not` that comes after it: the `if x is` is
    refused with "\"is\" requires at least 2 parameters." and the text of the
    condition up to the word, and the `if x is not` with the name "is not".
    The `not` that comes after the word is the negation of the form, and the
    text that is named is the type and not the `not`: the `if x is not 1` is
    refused with the "1".

    The name of the variable is looked at before the type of it: the
    `if a;b is 1` is refused with "The following variable name contains an
    illegal character:" and not with "Parameter #2 invalid.". The type that
    is not there is refused before the name: the `if a;b is` is refused with
    "\"is\" requires at least 2 parameters." and the "if a;b".

    The `not` that comes before the word of the form is a form of the v1 for
    the `in`, the `contains` and the `between`, and it is not one for the
    `is`: the `if x not is 1` is refused with "This line does not contain a
    recognized action." and the line of the condition with the word "not"
    replaced by a comma and by the spaces that keep the length of the line --
    the same padding that the complaint of the `between` has (the item 38).
    The tree took the `not` for the negation of the form, and it loaded the
    `if x not is Integer` that the official refuses.

    The type is a parameter of the form, and the escapes of it are made: the
    `if x is a`b` is refused with the "a<backspace>", and the `if x is a`;b`
    with the "a;b". The escape at the end of the line carries nothing: the
    `if x is Integer`` is a script that loads, and the type of it is the
    "Integer".

    The comment that ends the line is not a part of the text of the type: the
    `if x is 1 ; comment` is refused with the "1", and the `if x is 1;comment`
    with the "1;comment" -- the flag that is glued to the type is a part of
    it.

    The twelve types that the v1 knows are carried: the `if x is Integer` and
    the `if x is not Integer` are scripts that load, and the words of the type
    are words and not letters: the `if x is integer` loads too. The type that
    is a variable is carried as well: the `if x is %y%` loads, and the
    percent signs of it are checked at the load.

    The v2 has its own `is` -- the operator of an expression -- and the shape
    of the legacy condition is not one of its forms: the official refuses it
    with "Unexpected \"If\"", because the `if` of the v2 wants the condition
    between parentheses and a body. The tree refuses it too, and the two
    differences that were there -- the line of the refusal of the v2, which
    was the line that comes after the line of the `if`, and the `if x is`
    without a type, which was refused with the complaint of the expression of
    it -- are closed by the items 40 and 41 below.

    The probe of this item is `scripts/measure-the-is.py` (46 cases: forty of
    the v1 and six of the v2).

40. The line of the refusal of the `if` of the v2 — *closed*.
    Measured on the binary of the v2.0.33: the refusal of the
    `if` of the v2 names the line of the `if`, and the tree named the line
    that comes after it.

    | The script | The v2 | The tree |
    |---|---|---|
    | `if x is 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if (x) y := 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is` and a body | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `while 1` | refused at the load: *"Unexpected \"While\""* (line 1) | the same |
    | `for x in y` | refused at the load: *"Unexpected \"For\""* (line 1) | the same |
    | `loop 1` | refused at the load: *"Unexpected \"Loop\""* (line 1) | the same |
    | `try` | refused at the load: *"Unexpected \"Try\""* (line 1) | the same |
    | `z := 0` and `while 1` | refused at the load: *"Unexpected \"While\""* (line 2) | the same |

    The tree named the line that comes after the line of the construct: the
    `if x is 1` of the first line of a script was refused with
    "Unexpected \"If\"" and the line 2, and the `while 1` of the second line
    of a script with the line 3. The construct names itself, and the line of
    the refusal is the line of the construct.

    Every construct of the v2 is named this way: the `if`, the `while`, the
    `for`, the `loop` and the `try`. The `catch` named its own line already,
    and the `else` names it the same way now.

    The v1 does not change: the `if` of the v1 refuses the line that holds no
    action, and the answer of it is the one of the items 26 and 29 to 39.

    The probe of this item is `scripts/measure-the-if-of-the-v2.py` (24
    cases: fifteen of the v2 and nine of the v1).
41. The `if x is` of the v2 without a type — *closed*.
    Measured on the binary of the v2.0.33: the condition of a
    construct of the v2 that fails is the refusal of the load, and the
    construct names itself. The tree refused the `if x is` with the complaint
    of the expression of it ("Missing operand.").

    | The script | The v2 | The tree |
    |---|---|---|
    | `if x is` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is Object` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |

    The script of the v2 is loaded in two phases -- the lines of it are read
    and classified, and the expressions of them are parsed after -- and the
    refusal of the load is the one that is reported (the item 16). The
    condition of the `if` is read in the phase of the expressions, and the
    failure of it is the refusal of the load: the `if` names itself, and the
    line of the refusal is the line of the `if`.

    The rule is the same for the other conditions that fail at the end of the
    line: the `if 1 +`, the `if not`, the `if x and` and the `if x .` are
    refused with "Unexpected \"If\"" and the line of the `if`, and the
    `while 1 +` with "Unexpected \"While\"".

    The bracket of the condition keeps its own complaint, because it is
    refused when the lines of the script are read: the `if (` is refused with
    "Missing \")\"" and the line of the `if`, and the `if [1` with
    "Missing \"]\"".

    The `is` of the v2 with a type is an expression of the v2, and the script
    that has it runs: the `if x is Integer` is refused with
    "Unexpected \"If\"" because the body of the `if` is not there, and the
    `if x is Integer` with a body is a script that runs.

    The probe of this item is `scripts/measure-the-if-of-the-v2.py` (the same
    probe of the item 40).
42. The title of the window that has the focus and the criteria of it — *closed*.
    Measured on the tree: the tree died with a panic when the
    title of the window that has the focus carried a character of more than
    one byte -- the LRM of the title of this machine is one (source
    `crates/ahk/src/desktop/criteria.rs:232`): "end byte index 7 is not a
    char boundary; it is inside '\u{200e}' (bytes 5..8 of string)". The panic
    was measured with the title `<LRM>ab<LRM>`, whose eighth byte is inside
    the second LRM of it.

    | The title | The tree |
    |---|---|
    | `<LRM>ab<LRM>` | the title is the title, and no criterion is in it |

    The cut of the text of the criteria fell inside the character: the cut of
    the name of a criterion is the cut of seven bytes -- the `ahk_exe` and the
    `ahk_pid` are seven bytes long -- and it was not on the boundary of a
    character. The cut is on the boundary of a character now: the name of the
    criterion is not there when the cut falls inside a character, and the
    title is the title.

    The behaviour of the desktop does not change: the four names of the
    criteria are read as they were, and the criterion that is in a text that
    carries a character of more than one byte is found: the `<LRM>
    ahk_class Notepad` is the class "Notepad" and the title "<LRM>".

    The test of this item is `crates/ahk/tests/criteria.rs`.

The v1 is done: every name of its surface is carried, the pending table is
empty, and the `#Warn` of the v1 is carried with all of its types. The
behaviour is measured by the sweep of the loads, and what is left of it is
the table of §2.2. The number of
the warnings of the v1 is the number of the binary: the read of a variable
that has no value is warned about twice when the read is the value of an
assignment, and the tree warns twice as well
(`scripts/measure-v1-warnings.py`). The sweep of the loads
(`scripts/sweep-v1-loads.py`) says the same of the loads: the complaint of
the binary and the complaint of the tree are the same, with the
differences of the table of §2.2.

The v2 has no name that the tree refuses for lack of implementation either,
and the three types of its `#Warn` are carried. The warning of the variable
that is read and never written is given when the script is read, and the tree
gives it the way the binary gives it. The classes of the controls of a window
are carried as classes, and the tables of their members are the ones of the
binary.

---

← [Gaps report summary](../ahk-gaps-report.md) | Previous: [Behaviour differences (§2)](gaps-behaviour.md)
