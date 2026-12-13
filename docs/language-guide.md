# The language

This is the guide to the language the `ahk` binary runs. It is written for
someone who wants to learn the language, or to look up how a construct
behaves before writing a script.

One binary speaks **five dialects**: AutoHotkey v2.0.33, which is the
default; AutoHotkey v1.1.37.02, behind `--dialect=v1`; the v2 with the
mechanisms of the v2.1, behind `--dialect=v2.1`; and the two KeySharp
modes -- `--dialect=ks` (the v2.1 mechanisms and the extensions of
KeySharp) and `--dialect=ks20` (the extensions on the v2 as it is). The
same lexer, the same parser and the same runtime serve all five, and every
rule that differs between them is a question the parser and the runtime
ask the dialect before they act. Where a construct behaves differently,
this guide says so with a line of its own:

**v2:** how it works in the default dialect.
**v1:** how it works behind the flag.
**v2.1:** how it works behind the v2.1 gate; the `ks` mode carries the
same mechanisms.

A script that says which interpreter it needs is spoken in that dialect
and needs no flag: the `#Requires AutoHotkey v1.1` is the v1, the
`#Requires AutoHotkey v2.0` is the v2 and the `#Requires AutoHotkey
v2.1-alpha.16` is the v2.1. The flag overrules the script, and the gate
between the dialects is [dialects.md](dialects/dialects.md).

The v2.1 mechanisms and the KeySharp extensions have documents of their
own -- [ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md) and
[ahk-ks-dialect.md](dialects/ahk-ks-dialect.md). This guide covers the language the
five share, and marks the places where they part.

Every example in this guide was run through the runner, in the dialect the
example belongs to, and the answer beside it is the answer the runner gave.
Where an example is refused, the refusal is the real text of the refusal,
word for word. The two other places to look are the name tables:
`docs/ahk-v2-reference.md` and `docs/ahk-v1-reference.md` list every name of
a dialect with an arity and a state, and this guide links to them instead of
repeating their rows.

The rules were read out of `crates/ahk/src/lexer.rs`, `parser.rs`,
`runtime.rs` and `dialect.rs`, and the behaviours were then checked against
the runner rather than trusted from the reading. Where the two disagreed,
the runner won, and the reading was corrected. The places where this
runtime does not do what the reference dialect of the same version does are
collected at the end, under [Known gaps](guide/errors-directives-hotkeys.md#known-gaps).

## Chapters

The guide is split into four focused chapters:

| Chapter | Sections |
|---|---|
| [1. Basics, lexical structure, types and variables](guide/basics.md) | [The dialects](guide/basics.md#the-dialects), [Lexical structure](guide/basics.md#lexical-structure), [Values and types](guide/basics.md#values-and-types), [Variables](guide/basics.md#variables) |
| [2. Operators, statements, control flow and loops](guide/expressions-and-control.md) | [Operators](guide/expressions-and-control.md#operators), [Statements](guide/expressions-and-control.md#statements), [Control flow](guide/expressions-and-control.md#control-flow), [Loops](guide/expressions-and-control.md#loops) |
| [3. Functions, classes, objects and references](guide/functions-and-classes.md) | [Functions](guide/functions-and-classes.md#functions), [Classes and objects](guide/functions-and-classes.md#classes-and-objects), [The class types of the runtime](guide/functions-and-classes.md#the-class-types-of-the-runtime), [References](guide/functions-and-classes.md#references) |
| [4. Errors, directives, hotkeys, cheat sheets and gaps](guide/errors-directives-hotkeys.md) | [Errors](guide/errors-directives-hotkeys.md#errors), [Directives](guide/errors-directives-hotkeys.md#directives), [Hotkeys and hotstrings](guide/errors-directives-hotkeys.md#hotkeys-and-hotstrings), [Cheat sheets](guide/errors-directives-hotkeys.md#cheat-sheets), [Known gaps](guide/errors-directives-hotkeys.md#known-gaps) |

### Companion documents

- [dialects.md](dialects/dialects.md) — gate between v2 and v1, side-by-side reference and porting guide
- [ahk-v2-reference.md](ahk-v2-reference.md) and [ahk-v1-reference.md](ahk-v1-reference.md) — full built-in name tables
- [ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md), [ahk-ks-dialect.md](dialects/ahk-ks-dialect.md), [ahk-h-dialect.md](dialects/ahk-h-dialect.md) — dialect extensions
- [errors.md](errors.md) — deep dive into the error hierarchy, `try`/`catch` and `OnError`
