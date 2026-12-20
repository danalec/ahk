# The order of the refusals of the v1, measured

The measurements behind `crates/ahk/tests/v1_order.rs` and
`crates/ahk-cli/tests/includes_order.rs` for the two open items of the bucket
"the divergences (v1)" of `docs/pending.md`: the refusal of a line that comes
after an unknown directive, and the `#NoSuchDirective` before an `#Include` of
a file that is not there.

Every answer here is the answer of the official binary of AutoHotkey
v1.1.37.02 (`scripts/reference_binaries.py`, `the_v1()`), run on a desktop of
its own and never on the desktop of the owner.

## How a probe is read

`read-the-dialog.py` starts the binary on a desktop of its own, polls the
child controls of the box of the error until the message of it is there, and
then answers the box so the process ends. It does not use
`scripts/h5-threads-probes/launcher.py`: that launcher records the children of
a window once, the moment the window is first seen, and the box of an error is
made before its text is put in it -- a probe whose failure comes late (an
`#Include` of a file that is not there) then answers with a box that holds the
`OK` alone. The launcher is still the harness for the rest of the folder.

```
python scripts/v1-refusal-order-probes/read-the-dialog.py \
    --exe "<the v1.1.37.02>" --script <probe.ahk> --report <probe.dialog.json>
```

The report names the box, the text of its children and the moment the text was
there. A `<probe>.json` next to a probe is the report of the launcher.

## The answers

| The probe | The answer of the v1.1.37.02 |
|---|---|
| `noaction-then-directive-continuation.ahk` (`FileAppend`, `#NoSuchDirective`, `, x`) | `Error at line 2.` / `Line Text: #NoSuchDirective, x` |
| `noaction-then-directive-then-continuation.ahk` (`zzz`, `#NoSuchDirective`, `  , x`) | `Error at line 1.` / `Line Text: zzz` |
| `noaction-then-directive-then-include.ahk` | `Error at line 2.` / `Line Text: #NoSuchDirective` |
| `directive-then-include.ahk` | `Error at line 1.` / `Line Text: #NoSuchDirective` |
| `include-then-directive.ahk` | `Error at line 1.` / `#Include file ""a-file-that-is-not-there.ahk"" cannot be opened.` |
| `paren-then-directive.ahk` (`)`, `#NoSuchDirective`) | `Error at line 1.` / `Line Text: )` |
| `quote-then-directive.ahk` (`x := "abc`, `#NoSuchDirective`) | `Error at line 1.` / `Line Text: "abc` / `Missing close-quote` |
| `noenv-section-then-directive.ahk` | `Error at line 1.` / `Line Text: #NoEnvbody` |
| `marker-then-directive.ahk` (a `FileAppend` of a file, then the directive) | `Error at line 2.` -- and the file of the `FileAppend` is **not** written |
| `directive-then-reading-after-continuation.ahk` | `Error at line 1.` / `Line Text: #NoSuchDirective` |

The two items, in one line each:

* **A refusal of the reading on a line that comes after an unknown directive
  is not the one that is reported.** The directive is the first refusal in the
  order of the lines, whatever follows it -- a line that holds no action, an
  action, an unclosed quote, a stray `)`, a continuation -- and the whole
  script is refused at the load, so a line before the directive that writes a
  file writes nothing.
* **`#NoSuchDirective` before an `#Include` of a file that is not there.** The
  directive of the line 1 is the refusal, and not the include of the line 2.
  The other way round, the include is the refusal and the v1 names it with the
  quotes of the name inside its own pair.

Every one of these is the answer of the tree as well: the two items were
carried before this round, and what this round adds is the measurement of the
shapes that no test pinned (a directive that follows a *code* line, the
continuation of a directive that comes after a code line, and the text of the
include that cannot be opened).
