# Architecture

How `ahk` turns an AutoHotkey script into tokens, an abstract syntax tree (AST), and live desktop actions — across every supported dialect (`v2`, `v1`, `v2.1`, `ks`, `ks20`, `h1`, `h2`) and host platform.

- [1. Overview & Workspace Map](#1-overview--workspace-map)
- [2. End-to-End Script Lifecycle](#2-end-to-end-script-lifecycle)
- [3. The Lexer (`crates/ahk/src/lexer.rs`)](#3-the-lexer-cratesahksrclexerrs)
- [4. The Parser (`crates/ahk/src/parser.rs`)](#4-the-parser-cratesahksrcparserrs)
- [5. The AST (`crates/ahk/src/ast.rs`)](#5-the-ast-cratesahksrcastrs)
- [6. The Dialect Layer (`crates/ahk/src/dialect.rs`)](#6-the-dialect-layer-cratesahksrcdialectrs)
- [7. The Runtime & Execution Model (`crates/ahk/src/runtime.rs`)](#7-the-runtime--execution-model-cratesahksrcruntimers)
- [8. The `Desktop` Trait & Platform Backends](#8-the-desktop-trait--platform-backends)
- [9. Quick Codebase Map](#9-quick-codebase-map)

---

## 1. Overview & Workspace Map

The workspace is split into **four crates** with a strict separation between **language semantics** and **machine I/O**:

```mermaid
flowchart TB
    CLI["crates/ahk-cli (ahk binary: CLI, loader, --compile, --spy, --mcp, --serve)"]
    DLL["crates/ahk-dll (cdylib: AHK_H C ABI exports, thread instances, COM)"]
    BOX["crates/ahk-box (native Desktop backends: Windows, Linux, macOS, FreeBSD)"]
    CORE["crates/ahk (#![no_std] language core: lexer, parser, AST, dialects, runtime)"]

    CLI --> CORE
    CLI --> BOX
    BOX --> CORE
    DLL --> CORE
```

| Crate | Role | Key Constraint |
|---|---|---|
| [`ahk`](../crates/ahk/src/lib.rs) | Lexer, parser, AST, dialect rules, tree-walking runtime, built-in functions/classes, regex engine, and the `Desktop` + `Clock` traits | `#![cfg_attr(not(feature = "std"), no_std)]` — performs **zero direct OS I/O** (`std` feature adds `SystemClock`, callbacks, debugger hooks, and thread-safe sharing) |
| [`ahk-box`](../crates/ahk-box/src/lib.rs) | Real OS implementations of `Desktop`: Windows (Win32/UIA/COM), Linux Wayland (`LabDesktop` + `uinput`/`grim`/D-Bus/GTK), Linux/FreeBSD X11, and macOS (CoreGraphics/Accessibility/PyObjC) | No language logic; translates trait calls into host OS operations or returns an explicit failure reason |
| [`ahk-cli`](../crates/ahk-cli/src/main.rs) | The `ahk` executable: CLI flags, `#Include` / `import` / v1 `Lib` pre-loading, runner, `--compile`, DBGp `--debug`, `--spy`, and `--mcp` / `--serve` JSON-RPC server | Shares one loader ([`load::the_load`](../crates/ahk-cli/src/load.rs)) between CLI execution and MCP tools so both accept and refuse identical scripts |
| [`ahk-dll`](../crates/ahk-dll/src/lib.rs) | Embeddable `cdylib` exposing the AutoHotkey_H C ABI (`v2-shape` or v1 shape, plus `mini` profile) | Depends only on `ahk`; manages per-thread script instances and PE metadata |

### Why separate `ahk` from `ahk-box`?

Because `crates/ahk` never touches files, windows, or the keyboard directly:
- **Deterministic testing:** Unit and integration tests pass an in-memory `Fake` desktop that records calls without opening real windows or moving the cursor.
- **Bare-metal portability:** Disabling default features (`--no-default-features`) compiles the full lexer, parser, and interpreter for `#![no_std]` targets as long as the embedder supplies a `Desktop` and a `Clock`.
- **Single semantics across OSes:** Lexing, parsing, scoping, expressions, classes, and built-in behavior behave identically on Windows, Linux, macOS, and FreeBSD; only the `Desktop` implementation changes.

---

## 2. End-to-End Script Lifecycle

When you run `ahk script.ahk` (or pipe code over `stdin`, or call the MCP `check` / `run` tools), the source travels through five stages in memory — nothing is transpiled to Rust or written to disk at runtime:

```mermaid
flowchart LR
    IN["Input (file or stdin)"]
    LOAD["1. Load & Preprocess (ahk-cli/src/load.rs)"]
    LEX["2. Lexer (ahk/src/lexer.rs)"]
    PARSE["3. Parser (ahk/src/parser/)"]
    RUN["4. Runtime (ahk/src/runtime/)"]
    OUT["5. Output (Report JSON / Exit Code)"]

    IN --> LOAD
    LOAD -->|"flat source + Dialect"| LEX
    LEX -->|"(Vec Token, MergedLines)"| PARSE
    PARSE -->|"Vec Node (AST)"| RUN
    RUN -->|"&mut dyn Desktop + &mut dyn Clock"| OUT
```

Inside [`load::the_load`](../crates/ahk-cli/src/load.rs), preprocessing runs in a fixed order before `Runtime` starts:

```mermaid
flowchart TD
    S0["Raw script source"] --> S1["1. Sniff early dialect (--dialect flag, else #Requires, else v2)"]
    S1 --> S2["2. Expand #Include recursively (resolve_includes_with_origins)"]
    S2 --> S3["Track line_files (A_LineFile) and line_origins (DBGp)"]
    S3 --> S4["3. Re-check #Requires if #Include changed the source"]
    S4 --> S5["4. Resolve v2.1 import modules (resolve_modules) & register names"]
    S5 --> S6{"Is dialect v1?"}
    S6 -->|"Yes"| S7["5a. Single-pass library discovery (PreparedV1Parse) & inline Lib/*.ahk"]
    S6 -->|"No"| S8["5b. Tokenize & parse full script (ahk::parse_with)"]
    S7 --> S9["TheLoad { source, dialect, modules, line_files, line_origins, statements }"]
    S8 --> S9
```

- **Exit codes:** `0` when the run succeeds, `1` on runtime error, and `2` when loading, lexing, or parsing fails. Every CLI run emits a structured JSON `Report` on `stdout` (see [runner-and-report.md](runner-and-report.md)).

---

## 3. The Lexer (`crates/ahk/src/lexer.rs`)

> *"The lexer: source text in, tokens out."*

AutoHotkey is sensitive to **whitespace, line boundaries, continuation sections, and dialect directives**, so [`crates/ahk/src/lexer.rs`](../crates/ahk/src/lexer.rs) does more than split words and symbols.

### How `tokenize_the_source` works

```mermaid
flowchart TD
    START["Source &str"] --> BOM["Strip at most one leading UTF-8 BOM"]
    BOM --> PRESCAN["Pre-scan v1 per-line #CommentFlag & #EscapeChar"]
    PRESCAN --> LOOP{"More chars?"}
    LOOP -->|"No"| EOF["Emit TokenKind::Eof"]
    LOOP -->|"Yes"| KIND{"Current char"}

    KIND -->|"Space / Tab / CR"| WS["Set spaced = true for next token"]
    KIND -->|"Comment (; or /* */)"| CMT["Skip comment text"]
    KIND -->|"Newline"| NL{"Continuation section follows?"}
    NL -->|"No"| EMIT_NL["Emit TokenKind::Newline (if line had tokens)"]
    NL -->|"Yes"| MERGE["Rewind to last code line, merge section, re-tokenize with newlines as spaces, save in MergedLines"]

    KIND -->|"# at line start"| DIR["Scan Directive (#Requires, #HotIf, #Hotstring, etc.)"]
    KIND -->|"Quotes"| STR["Scan String (with escape char) or v1 UnclosedText"]
    KIND -->|"Digits / 0x"| NUM["Scan Number"]
    KIND -->|"Letters / _ (or v1 # $ @)"| IDENT["Scan Name or Keyword"]
    KIND -->|"Operators / Punctuation"| OP["Scan Op (also handles hotkeys & hotstrings)"]

    WS --> LOOP
    CMT --> LOOP
    EMIT_NL --> LOOP
    MERGE --> LOOP
    DIR --> LOOP
    STR --> LOOP
    NUM --> LOOP
    IDENT --> LOOP
    OP --> LOOP
```

### `Token` and `TokenKind`

Every emitted `Token` carries six fields:
- `kind: TokenKind`
- `value: String`
- `line: u32` (1-based)
- `column: u32` (1-based)
- `spaced: bool` — **`true` if whitespace preceded this token**
- `quote: Option<char>` — remembers `"` vs `'` for string tokens (needed because e.g. `Goto 'done'` looks for a label named `'done'` with quotes)

| `TokenKind` | Meaning | Example |
|---|---|---|
| `Name` | Identifiers, variable/function/class names (plus `elseif`, `default`, `extends`, which are contextual names rather than keywords) | `MsgBox`, `myVar`, `extends` |
| `Keyword` | Reserved language words (`KEYWORDS`) | `if`, `else`, `return`, `and`, `or`, `not`, `is`, `class`, `static`, `global`, `local`, `super` |
| `Number` | Integer, hex (`0x...`), or float literal | `42`, `0x1F`, `3.5` |
| `String` | Quoted string literal with escapes expanded | `"hello"`, `'world'` |
| `UnclosedText` | String with missing closing quote; preserved in v1 legacy commands like `FileAppend, "abc, *` and refused in expressions | `"abc` |
| `Op` | Operators and punctuation | `:=`, `.`, `(`, `)`, `{`, `}`, `??=`, `!~=` |
| `Directive` | `#`-prefixed directive recognized by the dialect | `#Requires`, `#HotIf`, `#Warn` |
| `Newline` | End of a logical line / statement separator | `\n` |
| `Eof` | End of source | — |

### Why `spaced: bool` matters

In AutoHotkey, a single character can mean two completely different things depending on whether whitespace precedes it:

```ahk
x := a.b . "hi"
```

| Token | `kind` | `value` | `spaced` | Parser interpretation |
|---|---|---|---|---|
| `x` | `Name` | `"x"` | `false` | Variable `x` |
| `:=` | `Op` | `":="` | `true` | Assignment operator |
| `a` | `Name` | `"a"` | `true` | Variable `a` |
| `.` | `Op` | `"."` | **`false`** | **Member access** (`a.b`) |
| `b` | `Name` | `"b"` | `false` | Property `b` |
| `.` | `Op` | `"."` | **`true`** | **String concatenation** (`a.b . "hi"`) |
| `"hi"` | `String` | `"hi"` | `true` | String literal `"hi"` |

The same mechanism distinguishes a function call `f(x)` (`spaced: false` on `(`) from a call/command followed by a parenthesized argument `f (x)` (`spaced: true` on `(`), and detects space-separated implicit concatenation in expressions.

### Continuation sections & `MergedLines`

When the lexer sees a newline followed by a `(` continuation section (`the_section_after_the_line`), it rewinds to `the_line_with_code`, merges the continuation body into that line, recursively runs `tokenize_the_source` with `the_newlines_join_the_line = true`, and stores `(line_number, merged_text)` in `MergedLines`. Returning `MergedLines` alongside `Vec<Token>` lets the parser slice verbatim v1 command parameters across the merged logical line.

---

## 4. The Parser (`crates/ahk/src/parser/`)

[`crates/ahk/src/parser/mod.rs`](../crates/ahk/src/parser/mod.rs) converts `(Vec<Token>, MergedLines)` into `Vec<Node>`. It combines two classical techniques:
1. **Recursive descent** for top-level statements, blocks, control flow, declarations, functions, classes, hotkeys, and v1 legacy commands.
2. **Precedence climbing** (`parse_binary(min)` / `parse_binary_after`) for expressions, guarded by `with_recursion_depth` to fail cleanly instead of overflowing the stack on deeply nested input.

### Parser pipeline

```mermaid
flowchart TD
    ENTRY["parse_script()"] --> BODY["parse_script_body()"]
    BODY --> LOOP{"Peek != Eof"}
    LOOP -->|"Yes"| STMT["parse_statement() -> parse_the_statements_of_a_line()"]

    STMT --> DISPATCH{"Statement kind"}
    DISPATCH -->|"Directive"| D1["#Requires, #HotIf, #Warn, #Hotstring..."]
    DISPATCH -->|"Definition"| D2["class, struct (v2.1), FunctionDef, Hotkey, Label"]
    DISPATCH -->|"Control flow"| D3["if/else, switch/case, while, loop, for, try/catch/finally, return, goto"]
    DISPATCH -->|"Declarations"| D4["global, local, static (hoisted into Declarations)"]
    DISPATCH -->|"v1 Legacy"| D5["LegacyAssign (=), LegacyCall (Cmd, args), LegacyIf, comma-line collapse"]
    DISPATCH -->|"Expression / Command"| D6["MsgBox 'hi' -> Call, or parse_expression()"]

    D1 --> LOOP
    D2 --> LOOP
    D3 --> LOOP
    D4 --> LOOP
    D5 --> LOOP
    D6 --> LOOP

    LOOP -->|"No (Eof)"| CHECKS["Post-parse script checks & finish_script_checks()"]
    CHECKS --> AST["Ok(Vec Node)"]
```

### Expression precedence climbing (`parser::precedence`)

Expression parsing descends through three layers — `parse_expression` → `parse_binary(min)` → `parse_unary` → `parse_primary` (plus postfix `.prop`, `.method()`, `[index]`, `(args)`, `?`, `*`) — comparing against public numeric precedence levels in [`parser::precedence`](../crates/ahk/src/parser/mod.rs#L2494-L2537):

| Level | Constant | Operators | Notes |
|---|---|---|---|
| `1` | `COMMA` | `,` | Multi-expression / legacy tail separator |
| `2` | `ASSIGN` | `:=`, `+=`, `-=`, `.=`, `??=`, ... | Right-associative |
| `3` | `TERNARY` | `cond ? a : b` | Right-associative |
| `4` | `COALESCE` | `??` | v2.1 / KeySharp null-coalescing |
| `5` | `OR` | `or`, `\|\|` | Logical OR |
| `6` | `AND` | `and`, `&&` | Logical AND |
| `7` | `NOT` | `not` (word) | Binds looser than comparisons (`not x = 3` is `not (x = 3)`) |
| `8` | `MEMBERSHIP` | `is` | Class instance check |
| `9` | `EQUAL` | `=`, `==`, `!=`, `!==` | Case-insensitive (`=`) vs strict (`==`) |
| `10` | `COMPARE` | `<`, `>`, `<=`, `>=` | Relational comparisons |
| `11` | `REGEX` | `~=`, `!~=` | Regex match shorthand |
| `12` | `CONCAT` | `.` (spaced) or implicit space | String concatenation |
| `13`–`15` | `BIT_OR` / `BIT_XOR` / `BIT_AND` | `\|`, `^`, `&` | Bitwise operators |
| `16` | `SHIFT` | `<<`, `>>`, `>>>` | Bit shifts |
| `17` | `ADDITIVE` | `+`, `-` | Addition / subtraction |
| `18` | `MULTIPLICATIVE` | `*`, `/`, `//` | True divide `/` vs integer divide `//` |
| `19` | `UNARY` | `-`, `+`, `!`, `~`, `&`, `*` (v1) | Looser than `POWER`, so `-2 ** 2` parses as `-(2 ** 2)` |
| `20` | `POWER` | `**` | Right-associative |
| `21` | `INCREMENT` | `++`, `--` | Prefix and postfix |

### Load-phase error ordering & deferred checks

AutoHotkey's load-time validator reports **structural load errors before expression errors, and expression errors before call-arity errors**. To match upstream behavior:
1. During `parse_script_body()`, if an expression error occurs while `dialect.the_load_is_a_phase_of_its_own()` is true (v2), the parser records the first `the_refusal_of_an_expression`, restores parser state, skips to the end of the statement, and keeps scanning the rest of the file for structural errors (unclosed quotes, duplicate labels/hotkeys, invalid class bases, invalid writes to class/function names, invalid `catch` classes).
2. After the statement loop finishes, [`finish_script_checks`](../crates/ahk/src/parser/load_checks.rs#L158-L196) validates deferred cross-file/whole-script invariants in order:
   - Unmatched `else` (`the_else_without_an_if`)
   - Function call arities (`the_calls_of_the_v2_are_checked`, using `scope_locals` and `arities_of_the_nested` because functions can be defined after their call sites or shadowed by local variables)
   - v1 command label targets (`the_labels_of_the_script_are_checked`), orphan `until` clauses, stray `}`, and trailing `.` without operand.

### Single-pass v1 library discovery (`PreparedV1Parse`)

In v1, calling an undefined function `Foo()` automatically includes `Lib\Foo.ahk` if present. Rather than parsing the script twice when nothing extra is found, [`prepare_v1_with_lines`](../crates/ahk/src/parser/mod.rs#L2615-L2629) parses once with `collect_missing = true`, returns `(missing_calls, PreparedV1Parse)`, and if no `Lib\*.ahk` files are appended, `ahk-cli` simply calls `PreparedV1Parse::finish()` to run final checks on the already-built AST.

---

## 5. The AST (`crates/ahk/src/ast.rs`)

Every parsed statement and expression is a [`Node`](../crates/ahk/src/ast.rs#L486-L1007). Large payloads (`FunctionDefNode`, `ClassDefNode`, `LoopNode`, `WhileNode`, `ForNode`, `TryNode`, `LegacyIfNode`) are boxed so `Node` itself stays compact (`<= 72` bytes on 64-bit targets, enforced by a compile-time `assert!`).

### Main `Node` groups

| Group | Key `Node` Variants |
|---|---|
| **Literals & Variables** | `Literal(LiteralValue)`, `Var`, `VarRef`, `DynamicName` (`%expr%`), `Unset` (v1 missing operand) |
| **Operators & Writes** | `Unary`, `Binary`, `Ternary`, `Assign`, `AssignDynamic`, `AssignProperty`, `AssignIndex`, `AssignCall`, `Maybe` (`expr?`), `Spread` (`expr*`) |
| **Calls & Access** | `Call`, `CallValue`, `MethodCall`, `Property`, `Index`, `New` (v1), `CallDynamic` (v1), `MethodCallByKey` (v1), `ConcatCall` (v1) |
| **Collections & Lambdas** | `ArrayLiteral`, `ObjectLiteral`, `Group`, `Lambda` (`(a, b) => a + b`) |
| **Control Flow** | `Block`, `If`, `Switch`, `While`, `Loop` (`Count`/`Files`/`Reg`/`Read`/`Parse`), `For`, `Try`, `Throw`, `Break`, `Continue`, `Return`, `ExitApp`, `Label`, `Goto`, `GotoComputed`, `Gosub` |
| **Definitions & Scopes** | `FunctionDef`, `ClassDef` (including `is_struct` & `FieldDef` for v2.1), `Declare` (`global`/`local`/`static`), `Directive`, `HotkeyDefinition`, `Super` |
| **v1 Legacy Nodes** | `LegacyAssign`, `LegacyCall`, `LegacyIf`, `LegacyComparison`, `LegacyMatch` (`between`/`in`/`contains`/`is`), `LegacyControl`, `LegacyExpression`, `Legacy` |

Inside every function, method, and property accessor, [`Declarations`](../crates/ahk/src/ast.rs#L184-L200) stores hoisted scope metadata (`globals`, `locals`, `statics`, `implicit_locals`, `assume_global`) computed at parse time.

### Concrete mini-AST example

```ahk
add(a, b) {
    return a + b
}
MsgBox add(1, 2)
```

```mermaid
flowchart TD
    ROOT["Vec Node (top-level statements)"]
    FN["Node::FunctionDef (name: 'add', params: a, b)"]
    CALL_MSG["Node::Call (name: 'MsgBox')"]

    ROOT --> FN
    ROOT --> CALL_MSG

    RET["Node::Return"]
    BIN["Node::Binary (op: BinaryOp::Add)"]
    VA["Node::Var ('a')"]
    VB["Node::Var ('b')"]

    FN -->|"body"| RET
    RET -->|"value"| BIN
    BIN -->|"left"| VA
    BIN -->|"right"| VB

    CALL_ADD["Node::Call (name: 'add')"]
    L1["Node::Literal (Integer 1)"]
    L2["Node::Literal (Integer 2)"]

    CALL_MSG -->|"arguments"| CALL_ADD
    CALL_ADD -->|"arguments"| L1
    CALL_ADD -->|"arguments"| L2
```

---

## 6. The Dialect Layer (`crates/ahk/src/dialect.rs` & `dialect_policy.rs`)

Instead of maintaining separate lexers, parsers, and interpreters per AutoHotkey version, `ahk` routes every version-specific rule through [`pub trait Dialect: Sync`](../crates/ahk/src/dialect.rs) backed by exhaustive compile-time [`DialectPolicy`](../crates/ahk/src/dialect_policy.rs) tables (`LexerPolicy`, `ParserPolicy`, `RuntimePolicy`) across all seven dialects (`V1_POLICY`, `H1_POLICY`, `V2_0_POLICY`, `V2_1_POLICY`, `H2_POLICY`, `KS_POLICY`, `KS20_POLICY` — no `Default` impl).

```mermaid
flowchart LR
    TRAIT["pub trait Dialect: Sync"]

    V2["struct V2 { extended, keysharp, h }"]
    V1["struct V1 { h }"]

    TRAIT --> V2
    TRAIT --> V1

    V2 --> D_V2["THE_V2 (--dialect=v2, default v2.0.34)"]
    V2 --> D_V21["THE_V2_1 (--dialect=v2.1, v2.1-alpha.40)"]
    V2 --> D_KS["THE_KS (--dialect=ks, v2.1 + KeySharp)"]
    V2 --> D_KS20["THE_KS_20 (--dialect=ks20, v2.0 + KeySharp)"]
    V2 --> D_H2["THE_H2 (--dialect=h2, v2.0 + AHK_H)"]

    V1 --> D_V1["THE_V1 (--dialect=v1, v1.1.37.02)"]
    V1 --> D_H1["THE_H1 (--dialect=h1, v1.1 + AHK_H)"]
```

Every stage of the pipeline holds `&'static dyn Dialect` and queries it directly:
- **Lexer:** `#CommentFlag` / `#EscapeChar` support, whether `#`, `$`, `@` are valid in variable names (`accepts_a_hash_a_dollar_and_an_at_in_a_name`), and dialect-specific directives.
- **Parser:** Whether unclosed quotes produce `UnclosedText`, whether brackets continue across newlines, whether v1 command syntax (`Cmd, a, b`) and legacy `if`/`=` are active, whether `struct` / `import` / `??=` are recognized, and whether load-time error deferral is enabled (`the_load_is_a_phase_of_its_own`).
- **Runtime:** Which built-in tables are exposed (`builtins/` for v2, `v1/` for v1, `core_ops/` for dialect-neutral kernels with zero dialect branching, `extensions.rs` for KeySharp, `h.rs` + `h/` for AHK_H), default settings (`StringCaseSense`, `TitleMatchMode`, etc.), hotkey registration rules, and whether `static` initializers run at load time (v1) or on first call (v2). Automated ratchets in [`scripts/check-dialect-boundaries.py`](../scripts/check-dialect-boundaries.py) enforce `0` `v1 <-> v2` calls, `0` shared table pointers, `0` dialect checks in `core_ops/`, and `0` `is_the_v1()` branches in `builtins/` and `classes/`.

For dialect matrices and porting rules, see [dialects/dialects.md](dialects/dialects.md).

---

## 7. The Runtime & Execution Model (`crates/ahk/src/runtime/`)

[`Runtime`](../crates/ahk/src/runtime/mod.rs) is an in-memory **tree-walking interpreter**. It walks `Vec<Node>` directly through `execute()` in [`runtime/exec_stmt.rs`](../crates/ahk/src/runtime/exec_stmt.rs) (statements) and `evaluate()` in [`runtime/eval_expr.rs`](../crates/ahk/src/runtime/eval_expr.rs) (expressions), building a `Report` (`ok`, `steps`, `output`, `warnings`, `error`, `error_line`, `dialogs`, `variables`) as it runs.

### Startup hoisting, execution, and event loop

```mermaid
flowchart TD
    START["Runtime::run / run_and_stay_owned"] --> TURN["Acquire settings turn & apply dialect defaults"]
    TURN --> MODS["1. Partition inline modules (v2.1) & declare modules"]
    MODS --> HOIST["2. Hoist functions/classes (collect_functions) & super-globals"]
    HOIST --> WARN["3. Compute load-time warnings (#Warn)"]
    WARN --> HK["4. Register v2 or v1 hotkeys"]
    HK --> STATICS["5. Init v1 static variables at load time (if v1)"]
    STATICS --> LABELS["6. Collect script-scope labels (the_labels_of)"]
    LABELS --> AUTO["7. Execute auto-execute section (run_block)"]

    AUTO --> STAY{"resident or persistent (and ok)?"}
    STAY -->|"No"| DONE["finish_the_run -> Report"]
    STAY -->|"Yes"| TRAY["Show tray icon & enter the_run_stays_alive()"]

    subgraph EV["Event Loop (also pumped in slices during Sleep)"]
        E1["Exit / Reload / tray exit / timeout?"]
        E2["Run due timers (if not Critical)"]
        E3["Poll DBGp debugger (std)"]
        E4["Run posted callbacks & GUI / OnMessage events"]
        E5["Run COM events & fired hotkeys (if not Critical)"]
        E6["Wait for next machine event or clock slice"]
        E1 --> E2 --> E3 --> E4 --> E5 --> E6 --> E1
    end

    TRAY --> EV
    EV -->|"Exit requested or error"| RM_TRAY["Remove tray icon"] --> DONE
```

Notice that **`Sleep` does not block events**: `the_run_waits_for` slices the wait into small intervals and pumps timers, debugger polls, GUI messages, COM events, and hotkeys (respecting `Critical` pseudo-threads) while waiting.

### Key runtime structures

- **`Value` (`<= 32` bytes):** `Int(i64)`, `Float(f64)`, `Text(Text)`, `List(Vec<Value>)`, `Bytes(SharedCell<Vec<u8>>)`, `MapData`, `Object(SharedCell<Object>)`, `Reference(Box<Reference>)` (`VarRef`), `Skipped` (v2.1 `?.` short-circuit), and `Unset`.
- **`SharedCell<T>`:** Compiles to `Arc<ReentrantInner<T>>` when `std` is enabled (supporting AHK_H multi-threading) and `Rc<RefCell<T>>` under `no_std`.
- **Subsystems inside `crates/ahk`:**
  - Built-in functions: [`builtins/mod.rs`](../crates/ahk/src/builtins/mod.rs) (v2), [`v1/mod.rs`](../crates/ahk/src/v1/mod.rs), [`core_ops/mod.rs`](../crates/ahk/src/core_ops/mod.rs) (dialect-neutral kernels), [`extensions.rs`](../crates/ahk/src/extensions.rs) (KeySharp), [`h.rs`](../crates/ahk/src/h.rs) (AHK_H)
  - Built-in classes (`Object`, `Array`, `Map`, `Buffer`, `File`, `Gui`, `Menu`, `Func`, `Error`, `InputHook`, etc.): [`classes/mod.rs`](../crates/ahk/src/classes/mod.rs)
  - Built-in PCRE-compatible regex engine: [`regex.rs`](../crates/ahk/src/regex.rs) (pure Rust, `#![no_std]`-safe)

---

## 8. The `Desktop` Trait & Platform Backends

Whenever a script touches the outside world, `Runtime` calls a method on `&mut dyn Desktop` (defined in [`crates/ahk/src/desktop/mod.rs`](../crates/ahk/src/desktop/mod.rs)) or `&mut dyn Clock`.

`Desktop` has no methods of its own — it is the composition of **16 supertraits** (`Windows` itself combines `WindowsRead` and `WindowsChange`, making **17 leaf capability traits**):

```mermaid
flowchart LR
    RT["ahk::Runtime"] -->|"calls"| TRAIT["pub trait Desktop + pub trait Clock"]

    subgraph CAPS["17 Leaf Capability Traits"]
        direction TB
        C1["Input & Screen: Keyboard, Pointer, Screen, Hotkeys, Pictures"]
        C2["Windowing & UI: WindowsRead, WindowsChange, Dialogs, Clipboard"]
        C3["System & IPC: Processes, Files, Machine, Sound, Network, Timers, Native, Com"]
    end

    TRAIT --> CAPS

    CAPS --> WIN["Windows (ahk_box::windows: Win32, UIA, COM, SendInput, WASAPI)"]
    CAPS --> WAY["Linux Wayland (ahk_box::LabDesktop: uinput, grim, Wayland protocols, GTK3, D-Bus)"]
    CAPS --> X11["Linux X11 & FreeBSD (ahk_box::x11 / freebsd: Xlib, XTEST, XInput2, EWMH, GTK3)"]
    CAPS --> MAC["macOS (ahk_box::macos: CoreGraphics, Accessibility, CGEventTap, PyObjC)"]
    CAPS --> FAKE["Tests / no_std (in-memory Fake desktop + custom Clock)"]
```

A core rule across all backends is **honest refusal**: if a host cannot perform an action or answer a query (for example, `WinExist` on a Wayland compositor without toplevel enumeration), the backend returns an explicit error explaining why instead of silently returning `false` or `0`.

For per-trait and per-OS details, see [design/desktop-backend.md](design/desktop-backend.md) and [platforms.md](platforms.md).

---

## 9. Quick Codebase Map

| Question | Where to look |
|---|---|
| How does the CLI parse flags, run scripts, and emit JSON? | [`crates/ahk-cli/src/main.rs`](../crates/ahk-cli/src/main.rs) |
| How are `#Include`, `import`, and v1 `Lib\*.ahk` resolved? | [`crates/ahk-cli/src/load.rs`](../crates/ahk-cli/src/load.rs), [`includes.rs`](../crates/ahk-cli/src/includes.rs), [`modules.rs`](../crates/ahk-cli/src/modules.rs) |
| How are characters turned into `Token`s and `MergedLines`? | [`crates/ahk/src/lexer.rs`](../crates/ahk/src/lexer.rs) (`tokenize_with_lines`, `SourceTokenizer`) |
| Where are statement parsing, precedence climbing, and load checks? | [`crates/ahk/src/parser/mod.rs`](../crates/ahk/src/parser/mod.rs) (`Parser`, `expr.rs`, `statements.rs`, `load_checks.rs`) |
| What AST nodes exist? | [`crates/ahk/src/ast.rs`](../crates/ahk/src/ast.rs) (`Node`, `LiteralValue`, `Declarations`) |
| How do `v1`, `v2`, `v2.1`, `ks`, and `h1`/`h2` differ? | [`crates/ahk/src/dialect.rs`](../crates/ahk/src/dialect.rs) & [`crates/ahk/src/dialect_policy.rs`](../crates/ahk/src/dialect_policy.rs) (`trait Dialect`, `DialectPolicy`) |
| How are hoisted functions, variables, loops, and timers executed? | [`crates/ahk/src/runtime/mod.rs`](../crates/ahk/src/runtime/mod.rs) (`eval_expr.rs`, `exec_stmt.rs`, `call.rs`, `methods.rs`, `properties.rs`, `scheduler.rs`) |
| Where are built-in functions and classes implemented? | [`crates/ahk/src/builtins/mod.rs`](../crates/ahk/src/builtins/mod.rs), [`crates/ahk/src/classes/mod.rs`](../crates/ahk/src/classes/mod.rs), [`crates/ahk/src/v1/mod.rs`](../crates/ahk/src/v1/mod.rs), [`crates/ahk/src/core_ops/mod.rs`](../crates/ahk/src/core_ops/mod.rs) |
| Where are the 17 `Desktop` capability traits defined and implemented? | [`crates/ahk/src/desktop/mod.rs`](../crates/ahk/src/desktop/mod.rs) and [`crates/ahk-box/src/lib.rs`](../crates/ahk-box/src/lib.rs) |
| How do `--mcp` / `--serve` and `--compile` work? | [`crates/ahk-cli/src/mcp.rs`](../crates/ahk-cli/src/mcp.rs) ([mcp.md](mcp.md)) and [`crates/ahk-cli/src/compile.rs`](../crates/ahk-cli/src/compile.rs) |
| How does the AutoHotkey_H DLL embedding work? | [`crates/ahk-dll/src/lib.rs`](../crates/ahk-dll/src/lib.rs) |
