# The pendencies of the tree, mapped

> **Measured.** The state of the tree is release **0.9.6** on `master`,
> with the runner built by `cargo build --release -p ahk-cli`. The numbers
> come from the tree itself: `ahk --surface`, `scripts/dump-desktop-gaps.py`,
> `scripts/differential.py` (119 cases against the official v2.0.34) and
> the corpus of the reference scripts
> (`scripts/run-the-reference-scripts.py`, 51 scripts of
> [the `ahk-scripts-v2` of jNizM](https://github.com/jNizM/ahk-scripts-v2))
> run on Windows and on the CachyOS box.

This page is the **map of what is still open**: what is missing, where it
lives, how big it is, and what the next step is. It does not explain each
feature in full — the record of each area does that — it points at them and
states the measured status. The areas that are closed are one line each, in
[§2](#2-the-state-of-the-areas), and what is deferred is in
[§3](#3-what-is-deferred), with the reason of each.

## The summary

| The bucket | What it is | The size | The state |
|---|---|---|---|
| **the dialects** | the names and behaviour of v1, v2, and KeySharp | 843 + 474 + 979 surface entries (713 + 472 + 841 distinct names), **0 refused, 0 pending** | closed — [§2.1](#21-the-dialects) |
| **the platforms** | the `Desktop` trait methods (`WindowsRead` + `WindowsChange` + 15 other capabilities) across backends | windows **0**, lab **0**, x11 **0** (0 blanket refusals, 0 silent-only methods); native macOS + FreeBSD X11 carried | closed — [§2.2](#22-the-platforms) |
| **the product** | `--compile`, Window Spy (`--spy`), `--check` | all three carried; the interactive REPL is out of scope | closed — [§2.3](#23-the-product) |
| **the divergences (v2.0.34)** | places where the tree differs from official v2.0.34 | **0 open** | closed — [§2.4](#24-the-divergences) |
| **the threads of the v2** | cooperative interruption, priority, criticality, frame stack | P1–P5 all carried and measured | closed — [§2.6](#26-the-threads-of-the-v2) |
| **the divergences (v1)** | places where the tree differs from official v1.1.37.02 | **0 open**: load-refusal order (all 10 probes in `scripts/v1-refusal-order-probes/`, `v1_order.rs`, `includes_order.rs`), list-hole poison / dynamic calls `g.(1)` & `H.(1)` / variadic spread `g.Call(a*)` (**19/19** `scripts/v1-poison-probes/results.json`), variable-name numeric parameters, `MsgBox` options & `` `0 ``, window-title quotes ([§3.3](reports/pending-deferred.md#33-the-quotes-of-a-title-of-the-v1)), and `RegExMatch` PCRE (`\p{...}`/`\P{...}`/`\pL`, `(*UCP)`, non-ASCII caseless `i)`, UTF-16 non-BMP `ov`/`P)` offsets, newline/BSR verbs, lookbehind, conditionals) are all carried | closed — [§3.3](reports/pending-deferred.md#33-the-quotes-of-a-title-of-the-v1) |
| **the extensions** | what v2.1 (`v2.1-alpha.40`), AHK_H, and KeySharp add beside the plain dialects | v2.1 aligned to **`v2.1-alpha.40`** (877 surface entries, 741 distinct names, 0 pending; earlier `2.1-alpha.39` baseline matrix in [docs/ahk-v2.1-reference-matrix.md](ahk-v2.1-reference-matrix.md)); KeySharp carried (exit code & exit time measured on Windows and Linux); AHK_H **H0–H8 closed** (0 pending across 231 contract rows of `h1`/`h2`: 197 values, 30 exported, 4 non-fork, 0 pending — incl. E0 `ResDllCreate`/`BinRun`/`DynaRun`, `#UseStdLib`, `#Include <lib:...>`, `Lib.lnk`, `/Execute`, GUI `Scroll`/`AX`..`AHR`, `ComValue` truthiness, `InputHook("A")`, `MCodeH(hex)`, and `ahk-dll` COM/ordinals/`mini`) | closed — [§3.1](reports/pending-deferred.md#31-the-ahk_h-dialect) |
| **the 6-dialect symbol audit** | symbol-by-symbol audit across `v1`, `v2`, `v2.1`, `h1`, `h2`, `ks` (`crates/ahk/reference/audit/`) | **2,480 / 2,480** symbols (**2,385** verified, **95** host-only, **0** bug, **0** stale, **0** unreviewed) | closed — [v2-v21-parity-tracking.md](reports/v2-v21-parity-tracking.md) |

The gates are green: `cargo check -p ahk --no-default-features`,
`scripts/dump-desktop-gaps.py` (`the sum of the
gaps: 0`), `scripts/gen-surface-docs.py --check`,
`scripts/check-surface-docs.py`, `scripts/check-the-helpers.py` (every
helper knows every op that the tree sends of it),
`scripts/take-the-today-out.py --check` (every line of the prose that
names the day is the one of the tree) and `scripts/gen-v1-reference.py
--check` (the catalogue of the v1 is the one the facts write).

`cargo test --workspace` is green on the branch of the matrix of the v2.1: the
assertions that pinned the v2.1 semantics of the alphas before the 2.1-alpha.39
were updated to the answers of the official binary, and the 29 tests of
`crates/ahk/tests/v21_matrix.rs` pass.

**The floor of the toolchain is `rustc` 1.100** (`rust-version` of the
root `Cargo.toml`): the edition of 2024 asks for 1.85, and the options of
the window of the `Run` (`Min`, `Max`, `Hide`) ask for
`Command::show_window`, which is stable since 1.100. The floors of the old
Windows do not read that line: they are built on the pinned nightly
`nightly-2026-11-13` with `-Z build-std`
([`docs/windows-legacy.md`](windows-legacy.md)).

The same workspace is built on the other targets of the CI, and the tree
of this round is green on the ones a machine of the lab can build:
`windows-32` (`i686-pc-windows-msvc`, build and clippy), `no-std`
(`thumbv7em-none-eabihf` and `x86_64-unknown-none`, on Linux and on
Windows), `simd` (`x86_64-pc-windows-msvc` at v3 with the tests,
`i686-pc-windows-msvc` at pentium4, and on Linux `x86_64-unknown-linux-gnu`
at v2 and v3 with the tests and at v4 without them) and `windows-xp` (the
two floors, `i686-win7-windows-gnu` and `x86_64-win7-windows-gnu`, whose
gate passes: the table of each asks for nothing the measured floors lack).
The `simd` of `aarch64-unknown-linux-gnu` wants a cross linker the box does
not have, and the rows of macOS and the two steps of macOS of the main job
want a Mac.

## 1. How to read this page

Each pendency has a **where** (the file or document that owns it), a
**size** (what it would take), and a **state**. A pendency is **closed**
when the tree answers the way the official binary answers, measured against
the binary rather than against the tree itself.

## 2. The state of the areas

One line each, and the record of the area carries the detail.

### 2.1 The dialects

**Closed.** The v2, the v1 and the KeySharp surface answer with a value:
**843 + 474 + 979** surface entries (**713 + 472 + 841** distinct names),
**0 refused, 0 pending**. The v2.1 dialect targets **`v2.1-alpha.40`** behind
`--dialect=v2.1` (**877** surface entries, **741** distinct names, 0
pending), and the full 6-dialect symbol-by-symbol audit registry (`v1`, `v2`,
`v2.1`, `h1`, `h2`, `ks`) stands at **2,480 / 2,480** symbols audited
(**2,385 verified, 95 host-only, 0 bug, 0 stale, 0 unreviewed**). The record is in
[`docs/ahk-gaps-report.md`](ahk-gaps-report.md),
[`docs/dialects/ahk-v2.1-dialect.md`](dialects/ahk-v2.1-dialect.md), and
[`docs/reports/v2-v21-parity-tracking.md`](reports/v2-v21-parity-tracking.md).

### 2.2 The platforms

**Closed.** The `Desktop` is the sum of seventeen capability traits
(`crates/ahk/src/desktop/mod.rs`): 408 methods, of which 402 have a default
body and 349 refuse by default -- those are the methods that a backend can
refuse. The three backends that `scripts/dump-desktop-gaps.py` counts --
windows, lab and x11 -- leave **0** of the 349 open, and the macOS and the
FreeBSD hosts are native. The three methods of the handle of a process that
§3.2 adds (`open_process`, `the_state_of_a_process_handle` and
`close_process`) are three of the 349, and the three backends write them.
**The merge of the phases H1, H2 and H4 of the AHK_H brings eight methods
more into the same count** (`env_all`, `the_message_of_the_system`,
`process_command_line`, `process_working_dir`, `windows_including_hidden`,
`set_the_class_of_the_windows`, `the_code_is_placed` and
`com_object_of_the_dll`): they refuse by default as the rest do, and the
backends of the box write them where the machine can -- the lab refuses
`the_code_is_placed` and `set_the_class_of_the_windows`, which it has no
code and no windows for. The totals of this paragraph are the ones measured
before that merge, and `dump-desktop-gaps.py` answers `the sum of the gaps:
0` on the merged tree.
The numbers are counted on `crates/ahk/src/desktop/mod.rs`: every `fn` of
the seventeen traits, a default body when the signature is followed by `{`,
and a refusal when the first line of the body is `Err(`; the page carried
397 / 391 / 346 before, where the count of the refusals was the one of the
tree and the count of the methods was eight short in four traits (the
breakdown is in [`docs/ahk-x11-comparison.md`](ahk-x11-comparison.md)).
The matrix of what each host carries is in
[`docs/design/desktop-backend.md`](design/desktop-backend.md) and in
[`docs/platforms.md`](platforms.md).

### 2.3 The product

**Closed.** `ahk --compile script.ahk` (a standalone executable with the
script and the includes in it), the Window Spy (`ahk --spy`) and the parse
check (`ahk --check`) are carried; the interactive REPL is out of scope. The
command and its report are in
[`docs/runner-and-report.md`](runner-and-report.md), and the spy in
[`docs/repl-and-window-spy.md`](guide/repl-and-window-spy.md).

### 2.4 The divergences

**Closed.** The places where the tree differs from official v2.0.34 are
**0 open**, and the load-time corpus agrees with the official v2.0.34 on
**1745 of 1745** scripts. The record is in
[`docs/ahk-gaps-report.md`](ahk-gaps-report.md) and in
[`docs/corpus/v2-corpus-gaps.md`](corpus/v2-corpus-gaps.md). The one
divergence of the v1 that was open is closed too:
[§3.3](reports/pending-deferred.md#33-the-quotes-of-a-title-of-the-v1).

The arity of the callback of a `Hotkey` and of a `HotIf` is carried: measured
on the binaries of v2.0.34, of v2.1-alpha.39 and of the fork of the v2-H, the
callback has to take the name of the hotkey, so a function that takes none
and one that takes two are refused with "Invalid callback function." and a
default and a variadic tail are taken, and the action of a `Hotstring` is not
asked to take a parameter.

The `Run` whose target names no program is carried as well: measured on the
same three binaries and on v1.1.37.02, the four answer "Failed attempt to
launch program or document:" with the action and the params between angle
brackets, and the tree fell back to `cmd /c`, which started a console and
answered its pid. The tree asks the shell only for a file that is there or
for an address, and fails otherwise.

The `IsSet` of a built-in variable is carried: measured on the binaries of
v2.0.34 and of v2.1-alpha.39, it is one when the read of the variable gives a
value and zero when the read of it fails -- `A_ScriptDir` is one, the
`A_HotIfTimeout` of a script that sets no timeout is zero, and `A_HotIf` is
zero in the v2.0.34 and one in the v2.1. A `Run` that failed leaves
`A_LastError` at the number of the failure of the machine, the text of the
machine alone in the `Extra`, and the variable of the pid without a value; a
`RunWait` that failed writes the empty text into the variable of the pid in
the v2.0.34 and leaves it as it was in the v2.1. The short names of the files
-- `A_LoopFileShortName` and `A_LoopFileShortPath` -- answer one for `IsSet`
in both binaries; the read of the two names is another matter and stays as it
was. Both `IsSet` of a global inside a function (`crates/ahk/src/runtime.rs`)
and the load-time refusal of an `IsSet` argument that is not a variable
(`crates/ahk/src/parser.rs`, `"IsSet requires a variable."` in v2 and
`"IsSet requires a variable or unset expression."` in v2.1) are carried.

### 2.5 The desktop and the Linux families

**Closed.** The Linux platform families are at **0 gaps** across both
`LabDesktop` (Wayland/GTK/AT-SPI/D-Bus/Wine fallback) and `X11Desktop`
(Xlib/EWMH/XFixes/SHAPE). The record is in
[`docs/design/desktop-backend.md`](design/desktop-backend.md), and the three notes that
follow are the contract of the machine and not the record of the work.

**The `InputHook` of the box captures the keys, and it says which ones.**
The window that has the focus does not see the captured keys, and the
script does. The Windows backend takes the key away (the low-level hook of
the machine), and so does the box: the `evdev` device is shared between the
hook of the input and the watcher of the hotkeys, and an `EVIOCGRAB` with a
`/dev/uinput` pass-through takes only the keys whose
`VisibleText`/`VisibleNonText`/`KeyOpt("S")` rules ask for it. The
environment variable `AHK_HOOK_GRAB` is an override -- `0`/`false`/`no`
disables the grab and `1`/`true`/`yes` forces it -- and not the opt-in.

**The filter of `DriveGetList` is a name of the dialect, and it works on
every host.** The type of the drives (`CDROM`, `REMOVABLE`, `FIXED`,
`NETWORK`, `RAMDISK` or `UNKNOWN`, in any case) keeps the ones of that type,
and any other text is refused with "Parameter #1 of DriveGetList is
invalid.". Only the separator differs: the letters of Windows run together
(`"CD"`), and the device names of the other hosts ride apart on newlines.

**Note on external Wayland windows:** Where a Wayland compositor genuinely
does not expose a protocol to mutate an external program's window (e.g.
changing another client's frame style or title when no compositor IPC
supports it), `LabDesktop` returns an honest runtime error explaining why
rather than faking `false`.

**The joystick of Windows is read two ways.** The state of it comes from
`winmm.dll` (`joyGetPosEx`), and the controller that `winmm` does not know
-- the error 165 of the modern ones -- is read through `XInputGetState`
(`xinput1_4.dll`, `xinput1_3.dll`, `xinput9_1_0.dll`). The one that is
neither of the two is the one the tree does not read.

### 2.6 The threads of the v2

**Closed.** The cooperative thread model of v2.0.34 is carried (P1–P5):
`Critical`, `A_IsCritical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`,
and the per-thread frame stack (`thread_frames`).

## 3. What is deferred

The full item-by-item deferred and closed-bucket breakdown lives in [reports/pending-deferred.md](reports/pending-deferred.md):

- [3.1 The AHK_H dialect](reports/pending-deferred.md#31-the-ahk_h-dialect)
- [3.2 The two OS-level gaps of the KeySharp](reports/pending-deferred.md#32-the-two-os-level-gaps-of-the-keysharp)
- [3.3 The quotes of a title of the v1](reports/pending-deferred.md#33-the-quotes-of-a-title-of-the-v1)
- [3.4 The live macOS validation](reports/pending-deferred.md#34-the-live-macos-validation)
- [3.5 The optional COM of the ProgIDs of Windows](reports/pending-deferred.md#35-the-optional-com-of-the-progids-of-windows)
- [3.6 The refusals of the corpus of the reference scripts](reports/pending-deferred.md#36-the-refusals-of-the-corpus-of-the-reference-scripts)
- [3.7 The successor dialect (the D)](reports/pending-deferred.md#37-the-successor-dialect-the-d)

## 4. The instruments

| The question | The instrument |
|---|---|
| what does the tree carry? | `ahk --surface`, `scripts/check-surface-docs.py`, `scripts/gen-surface-docs.py --check` |
| where does the tree differ from official? | `scripts/differential.py`, `scripts/pairs-check.py`, `scripts/v2-probes/probe.py`, `scripts/v1-probes.sh` |
| what does the tree answer on real user scripts? | `scripts/run-the-reference-scripts.py` (51 scripts of `ahk-scripts-v2`) |
| what does each desktop backend carry? | `scripts/dump-desktop-gaps.py` |
| what is the keyboard state on Linux? | `scripts/keyboard-probes/keyboard-probes.sh` |
| what does the `AHKv2_Finetune` corpus answer? | `scripts/corpus-check.py` (`docs/corpus/v2-corpus-gaps.md`) |
| does prose name a calendar day? | `scripts/take-the-today-out.py --check` |
| is the 6-dialect symbol audit up to date? | `scripts/bug-hunt/audit_registry.py check --fail-stale` and `scripts/bug-hunt/audit_registry.py summary` |
| is the catalogue of the v1 the one the facts write? | `scripts/gen-v1-reference.py --check` (needs the runner: `cargo build --release -p ahk-cli`) |
