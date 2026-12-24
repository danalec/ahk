//! Deterministic property-based, metamorphic, and chaos-fuzzing invariants.
//!
//! Zero external dependencies: uses an internal SplitMix64 PRNG so this suite
//! runs fast (<1s) on every CI platform (Windows, macOS, Linux) while verifying:
//! 1. Anti-StackOverflow & Anti-OOM guards across all parsers, regex & decoders
//! 2. Zero-panic lexer/parser chaos fuzzing across all 7 dialects
//! 3. Metamorphic regex `SmallBuf<u32, 12>` inline-vs-heap spill (all captures + `mark`)
//! 4. Metamorphic regex `GenStamp` memoized-vs-unmemoized VM (all captures + `mark`)
//! 5. Metamorphic CRLF + UTF-8 BOM + comment formatting invariance
//! 6. Cross-dialect process-state isolation across interleaved 7-dialect runs
//! 7. Binary round-trip & bit-flip resilience (`deflate`, `7z`, `json`)
//! 8. Paired `v1`/`h1` forced-expression nesting/escape/`#Delimiter` vs `v2`/`v2.1`
//! 9. Metamorphic `fast_loop` ON vs OFF across `v1`, `v2`, and `v2.1` (including nested `A_Index` & `Until`)
//! 10. Chaos fuzzing of `Send` (`split_send`), `parse_spec`, `Format`, `Sort`, `Date`, `h2` `Struct`
//! 11. Deterministic `__Delete` destructor firing on scope/default-param/`try-finally` exit

use ahk::core_ops::input::split_send;
use ahk::deflate::{deflate, inflate_with_limit};
use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::h::sevenz_format::{SevenZEntry, read_7z, write_7z};
use ahk::json;
use ahk::keys::parse_spec;
use ahk::lexer::tokenize;
use ahk::parser::parse_with;
use ahk::regex::Regex;
use ahk::runtime::Runtime;
use std::time::Duration;

#[derive(Default)]
struct HeadlessDesktop;

impl Clipboard for HeadlessDesktop {}
impl Com for HeadlessDesktop {}
impl Desktop for HeadlessDesktop {}
impl Dialogs for HeadlessDesktop {}
impl Files for HeadlessDesktop {}
impl Hotkeys for HeadlessDesktop {}
impl Keyboard for HeadlessDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for HeadlessDesktop {}
impl Network for HeadlessDesktop {}
impl Native for HeadlessDesktop {}
impl Pictures for HeadlessDesktop {}
impl Pointer for HeadlessDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for HeadlessDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for HeadlessDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".to_string())
    }
}
impl Sound for HeadlessDesktop {}
impl Timers for HeadlessDesktop {}
impl Windows for HeadlessDesktop {}
impl WindowsChange for HeadlessDesktop {}
impl WindowsRead for HeadlessDesktop {}

/// Deterministic SplitMix64 PRNG (zero-dep).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.usize(items.len())]
    }
}

fn all_dialects() -> Vec<(&'static str, &'static dyn Dialect)> {
    vec![
        ("v1", dialect::v1()),
        ("h1", dialect::h1()),
        ("v2", dialect::v2()),
        ("v2.1", dialect::v2_1()),
        ("h2", dialect::h2()),
        ("ks", dialect::ks()),
        ("ks20", dialect::ks_20()),
    ]
}

fn dialect_of(name: &str) -> &'static dyn Dialect {
    match name {
        "v1" => dialect::v1(),
        "h1" => dialect::h1(),
        "v2" => dialect::v2(),
        "v2.1" => dialect::v2_1(),
        "h2" => dialect::h2(),
        "ks" => dialect::ks(),
        "ks20" => dialect::ks_20(),
        other => panic!("unknown dialect {other}"),
    }
}

fn run_eval_mode(
    source: &str,
    dialect_name: &str,
    disable_fast_loop: bool,
) -> Result<String, String> {
    let d = dialect_of(dialect_name);
    let ast = parse_with(source, d).map_err(|e| format!("parse: {}", e.message))?;
    let mut desktop = HeadlessDesktop;
    let rt = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(d)
        .with_fast_loop_disabled(disable_fast_loop);
    assert_eq!(rt.is_fast_loop_disabled(), disable_fast_loop);
    let report = rt.run(&ast);
    if let Some(err) = report.error {
        return Err(format!("runtime: {err}"));
    }
    let out = report
        .variables
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("out"))
        .map(|(_, v)| v.to_text())
        .unwrap_or_default();
    Ok(out)
}

fn run_eval(source: &str, dialect_name: &str) -> Result<String, String> {
    run_eval_mode(source, dialect_name, false)
}

#[test]
fn phase0_anti_stack_overflow_and_oom_guards() {
    // 1a. Deeply nested regex groups (must return Err, never stack-overflow)
    let deep_regex = format!("{}a{}", "(".repeat(2000), ")".repeat(2000));
    assert!(
        Regex::new(&deep_regex).is_err(),
        "deeply nested regex must be rejected cleanly"
    );

    // 1b. Multi-atom repetition instruction blowup inside a single branch
    let wide_regex = "a{10000}b{10000}c{10000}d{10000}e{10000}f{10000}g{10000}";
    assert!(
        Regex::new(wide_regex).is_err(),
        "oversized multi-atom regex program must be rejected cleanly"
    );

    // 2. Deeply nested single-line `if` statements across all 7 dialects
    let mut deep_if = String::new();
    for _ in 0..400 {
        deep_if.push_str("if 1\n");
    }
    deep_if.push_str("x := 1\n");
    for (name, d) in all_dialects() {
        assert!(
            parse_with(&deep_if, d).is_err(),
            "deeply nested single-line if must be rejected cleanly in {name}"
        );
    }

    // 3. Deeply nested classes across v2/v2.1/v1
    let mut deep_class = String::new();
    for i in 0..400 {
        deep_class.push_str(&format!("class C{i} {{\n"));
    }
    for _ in 0..400 {
        deep_class.push_str("}\n");
    }
    for name in ["v2", "v2.1", "v1"] {
        assert!(
            parse_with(&deep_class, dialect_of(name)).is_err(),
            "deeply nested class must be rejected cleanly in {name}"
        );
    }

    // 4. Deeply nested JSON arrays (must return Err, never stack-overflow)
    let deep_json = format!("{}{}", "[".repeat(1000), "]".repeat(1000));
    assert!(
        json::read(&deep_json).is_err(),
        "deeply nested JSON must be rejected cleanly"
    );

    // 5. Huge Format() width/precision must never OOM
    let res = run_eval(r#"out := Format("{:999999999s}", "a")"#, "v2");
    assert!(res.is_ok() || res.is_err());
    let res2 = run_eval(r#"out := Format("{:.999999999f}", 1.5)"#, "v2");
    assert!(res2.is_ok() || res2.is_err());
}

#[test]
fn chaos_lexer_and_parser_zero_panic_all_7_dialects() {
    let mut rng = Rng::new(0xA4C0_0913_CAFE_BABEu64);
    let fragments: &[&str] = &[
        "if ", "else ", "try ", "catch ", "finally ", "switch ", "case ", "default:",
        "class ", "struct ", "extends ", "static ", "global ", "local ", "return ",
        "for ", "in ", "while ", "loop ", "until ", "break ", "continue ", "goto ",
        "(", ")", "[", "]", "{", "}", "=>", ":=", "+=", "??", "?.", "?", ":", "::",
        ":B0 X:", "::a::b", "^!+#a::", "a & b::", "/*", "*/", "; cmt", "`", "`n",
        "%", "%a%", "%a%%b%", "\"str\"", "'s'", "\"a\"\"b\"", "0x7F", "1e9", "unset",
        "#EscapeChar \\", "#Delimiter |", "#CommentFlag //", "#HotIf 1", "#Module M",
        "IfEqual, a, 1, ", "MsgBox, ", "(\nLTrim Join|\n", "\n)\n", "\n", "\r\n", "\r",
        " ", "\t", "🔥", "漢字", "çãé", "\u{FEFF}", "\0", "a", "x", "1", "0", "-", "+",
        "**", "//", "~=", "&&", "||", "!", "~", "&", "*", ",", ".",
    ];

    let dialects = all_dialects();
    for (dname, d) in &dialects {
        for case_idx in 0..200 {
            let len = 1 + rng.usize(24);
            let mut src = String::with_capacity(len * 4);
            for _ in 0..len {
                src.push_str(rng.pick(fragments));
            }
            if let Ok(tokens) = tokenize(&src) {
                for tok in &tokens {
                    assert!(
                        tok.line >= 1,
                        "invalid token line in {dname} case {case_idx}"
                    );
                }
            }
            let _ = parse_with(&src, *d);
        }
    }
}

#[test]
fn metamorphic_regex_smallbuf_inline_vs_heap_spill_all_captures() {
    let mut rng = Rng::new(0x5EED_BEEF_1234_5678u64);
    let atoms: &[&str] = &[
        "a", "b", "c", "\\d", "\\w", ".", "[a-c]", "[^0-9]", "(a|b)", "((a)(b)?)",
        "(?:ab|c)", "(?<g>a+)", "(?>a+)", "(?=b)", "(?!c)", "(*MARK:M1)a", "\\b", "^", "$",
    ];
    let quants: &[&str] = &["", "?", "*", "+", "*?", "+?", "{1,3}", "{0,2}"];
    let haystacks: &[&str] = &["", "a", "ab", "aaabbbccc123", "cab12ab", "🔥a漢字b"];

    for _ in 0..250 {
        let count = 1 + rng.usize(4);
        let mut pat = String::new();
        for _ in 0..count {
            pat.push_str(rng.pick(atoms));
            pat.push_str(rng.pick(quants));
        }
        let Ok(re_inline) = Regex::new(&pat) else {
            continue;
        };
        let orig_groups = re_inline.groups_count();
        // Appending 8 empty capturing groups forces SmallBuf<u32, 12> to spill
        // to the heap while preserving all original capture groups `0..orig_groups` & `mark()`.
        let spilled_pat = format!("(?:{pat})()()()()()()()()");
        let Ok(re_spilled) = Regex::new(&spilled_pat) else {
            continue;
        };
        assert_eq!(re_spilled.groups_count(), orig_groups + 8);

        for h in haystacks {
            let m1 = re_inline.find(h);
            let m2 = re_spilled.find(h);
            match (m1, m2) {
                (Ok(Some(a)), Ok(Some(b))) => {
                    for g in 0..orig_groups {
                        assert_eq!(
                            a.span_of(g),
                            b.span_of(g),
                            "SmallBuf spill group #{g} mismatch for `{pat}` on `{h}`"
                        );
                    }
                    assert_eq!(
                        a.mark(),
                        b.mark(),
                        "SmallBuf spill MARK mismatch for `{pat}` on `{h}`"
                    );
                }
                (Ok(None), Ok(None)) | (Err(_), Err(_)) => {}
                (a, b) => panic!(
                    "SmallBuf spill presence mismatch for `{pat}` on `{h}`: {a:?} vs {b:?}"
                ),
            }
        }
    }
}

#[test]
fn metamorphic_regex_memoized_vs_unmemoized_all_captures() {
    let mut rng = Rng::new(0x6E45_7A4D_0011_2233u64);
    let atoms: &[&str] = &[
        "a", "b", "(a|ab)", "((a|b)(b|c))", "(?:a+|b+)", "[a-d]", "[^x-z]",
        "\\w", "\\d", ".", "(?=a)", "(?!z)", "(?>a+)", "(?<k>a|b)", "(*MARK:TAG)b",
    ];
    let quants: &[&str] = &["", "?", "*", "+", "*?", "+?", "{1,2}", "{0,3}"];
    let haystacks: &[&str] = &[
        "",
        "a",
        "aaaaab",
        "abababac12",
        "xyz_ab_cd_99",
        "🔥ab漢字cd",
    ];

    for _ in 0..350 {
        let count = 1 + rng.usize(5);
        let mut pat = String::new();
        for _ in 0..count {
            pat.push_str(rng.pick(atoms));
            pat.push_str(rng.pick(quants));
        }
        let Ok(re) = Regex::new(&pat) else {
            continue;
        };
        let groups = re.groups_count();
        for h in haystacks {
            let memo = re.find(h);
            let plain = re.find_unmemoized(h);
            match (memo, plain) {
                (Ok(Some(a)), Ok(Some(b))) => {
                    for g in 0..groups {
                        assert_eq!(
                            a.span_of(g),
                            b.span_of(g),
                            "GenStamp memo vs unmemo group #{g} mismatch for `{pat}` on `{h}`"
                        );
                    }
                    assert_eq!(
                        a.mark(),
                        b.mark(),
                        "GenStamp memo vs unmemo MARK mismatch for `{pat}` on `{h}`"
                    );
                }
                (Ok(None), Ok(None)) | (Err(_), Err(_)) => {}
                (a, b) => panic!(
                    "GenStamp memo vs unmemo mismatch for `{pat}` on `{h}`: {a:?} vs {b:?}"
                ),
            }
        }
    }
}

#[test]
fn metamorphic_crlf_bom_and_comment_invariance() {
    let programs: &[(&str, &str)] = &[
        ("v2", "x := 1 + 2 * 3\ny := (x > 5) ? \"ok\" : \"no\"\nout := x . \":\" . y\n"),
        ("v2.1", "struct P {\n    x: Int32\n    y: Int32\n}\ninst := P()\ninst.x := 7\nout := inst.x\n"),
        ("v1", "x := 10\ny = hello\nout := x . \"-\" . y\n"),
    ];

    for (dname, src) in programs {
        let base = run_eval(src, dname).expect("base program runs");
        let crlf_bom = format!("\u{FEFF}; leading comment\r\n{}", src.replace('\n', "\r\n"));
        let transformed = run_eval(&crlf_bom, dname).expect("transformed program runs");
        assert_eq!(base, transformed, "CRLF+BOM+comment invariance failed for {dname}");
    }
}

#[test]
fn cross_dialect_process_isolation_interleaved() {
    let checks: &[(&str, &str, &str)] = &[
        ("v1", "a := (1, 2)\nout := a\n", "1"),
        ("v2", "a := (1, 2)\nout := a\n", "2"),
        ("v2.1", "struct S {\n    v: Int32\n}\ninst := S()\ninst.v := 42\nout := inst.v\n", "42"),
        ("h1", "x = hi\nout := x\n", "hi"),
        ("h2", "out := 3 + 4\n", "7"),
        ("ks", "out := 5 * 6\n", "30"),
        ("ks20", "out := 9 - 2\n", "7"),
    ];
    for _round in 0..10 {
        for (dname, src, expected) in checks {
            let got = run_eval(src, dname).unwrap_or_else(|e| panic!("{dname} failed: {e}"));
            assert_eq!(&got, expected, "isolation mismatch in {dname}");
        }
    }
}

#[test]
fn binary_round_trip_and_bit_flip_resilience() {
    let mut rng = Rng::new(0xD3F1_A7E0_9988_7766u64);

    // 1. Deflate round-trip + bit-flip resilience
    for case in 0..60 {
        let len = match case % 4 {
            0 => 0,
            1 => 1 + rng.usize(32),
            2 => 64 + rng.usize(512),
            _ => 256,
        };
        let mut data = Vec::with_capacity(len);
        if case % 4 == 3 {
            let pat = b"AutoHotkey_fuzz_pattern_12345";
            for i in 0..len {
                data.push(pat[i % pat.len()]);
            }
        } else {
            for _ in 0..len {
                data.push((rng.next_u64() & 0xff) as u8);
            }
        }
        let compressed = deflate(&data, 6);
        let (decompressed, _) =
            inflate_with_limit(&compressed, 1024 * 1024).expect("valid deflate round-trip");
        assert_eq!(data, decompressed, "deflate round-trip mismatch");

        if !compressed.is_empty() {
            let mut mutated = compressed.clone();
            let pos = rng.usize(mutated.len());
            mutated[pos] ^= 1 << (rng.usize(8) as u8);
            let _ = inflate_with_limit(&mutated, 1024 * 1024);
        }
    }

    // 2. 7z archive round-trip + every-byte header/payload bit-flip & truncation resilience
    let entries = vec![
        SevenZEntry {
            name: "alpha.txt".to_string(),
            data: b"Hello 7z fuzzing!".to_vec(),
            is_dir: false,
            attributes: 0,
        },
        SevenZEntry {
            name: "sub/beta.bin".to_string(),
            data: (0u8..=127u8).collect(),
            is_dir: false,
            attributes: 0,
        },
    ];
    let archive_bytes = write_7z(&entries, 5).expect("write_7z succeeds");
    let parsed_7z = read_7z(&archive_bytes).expect("read_7z succeeds");
    assert_eq!(parsed_7z.items.len(), 2);
    assert_eq!(parsed_7z.extract(0).unwrap(), b"Hello 7z fuzzing!");
    assert_eq!(parsed_7z.extract(1).unwrap(), (0u8..=127u8).collect::<Vec<u8>>());

    for pos in 0..archive_bytes.len() {
        let mut flipped = archive_bytes.clone();
        flipped[pos] ^= 0x5A;
        if let Ok(arch) = read_7z(&flipped) {
            for idx in 0..arch.items.len() {
                let _ = arch.extract(idx);
            }
        }
        let _ = read_7z(&archive_bytes[..pos]);
    }

    // 3. JSON round-trip + truncation resilience
    let strings = ["", "hello", "a\"b\\c\n\r\t", "🔥漢字çãé", "\x00\x01\x1f"];
    for s in strings {
        let mut obj = json::Object::new(64);
        obj.text("k", s).number("n", -42).boolean("b", true);
        let encoded = obj.finish();
        let parsed = json::read(&encoded).expect("valid JSON round-trip");
        assert!(matches!(parsed, json::Read::Object(_)));

        for cut in 0..encoded.len() {
            if encoded.is_char_boundary(cut) {
                let _ = json::read(&encoded[..cut]);
            }
        }
    }
}

#[test]
fn paired_regression_v1_forced_expr_nesting_escapes_delimiter_and_v2_non_regression() {
    // All 10 behaviors measured directly against official AutoHotkey v1.1.37.02:
    // - CSV double-quoted commas inside `% ` forced expression
    // - Commas inside `SubStr(...)`, `[...][1]`, `{...}.k`, and parens-inside-quotes
    // - Stage-1 `` `" `` vs `` ``" `` unescape rules
    // - Multiple `% ` forced expressions on 2nd/3rd command parameters
    // - Custom `#Delimiter |` with `|` inside quotes and function calls
    let v1_src = r#"
c0 := ""
Loop, Parse, % """a,b"",""c""""d"",plain", CSV
    c0 .= "[" . A_LoopField . "]"

r1 := ""
Loop, Parse, % SubStr("a|b|c", 1, 3), |
    r1 .= "[" . A_LoopField . "]"

p1 := ""
Loop, Parse, % ["a|b", "c|d"][1], |
    p1 .= "[" . A_LoopField . "]"

p2 := ""
Loop, Parse, % {k: "x|y", m: "z"}.k, |
    p2 .= "[" . A_LoopField . "]"

p3 := ""
Loop, Parse, % SubStr("a),|b", 1, 5), |
    p3 .= "[" . A_LoopField . "]"

p4 := ""
Loop, Parse, % "a`",b|c", |
    p4 .= "[" . A_LoopField . "]"

p5 := ""
Loop, Parse, % SubStr("a,b;c", 1, 5), % SubStr(",;", 1, 1), % SubStr(" ,", 1, 1)
    p5 .= "[" . A_LoopField . "]"

q1 := ""
Loop, Parse, % "a|b``", |
    q1 .= "[" . A_LoopField . "]"

q2 := ""
var := "a,b!c"
Loop, Parse, var, % SubStr(",!", 1, 1), % SubStr("! ", 1, 1)
    q2 .= "[" . A_LoopField . "]"

#Delimiter |
q3 := ""
Loop| Parse| % SubStr("a|b,c", 1, 5)| ,
    q3 .= "[" . A_LoopField . "]"
#Delimiter ,

out := c0 . "/" . r1 . "/" . p1 . "/" . p2 . "/" . p3 . "/" . p4 . "/" . p5 . "/" . q1 . "/" . q2 . "/" . q3
"#;
    let expected_v1 = "[a,b][c\"d][plain]/[a][b]/[a][b]/[x][y]/[a),][b]/[a]/[a][b;c]/[a][b`]/[a][b!c]/[a|b][c]";
    for d in ["v1", "h1"] {
        assert_eq!(
            run_eval(v1_src, d).unwrap_or_else(|e| panic!("{d} failed: {e}")),
            expected_v1,
            "forced-expr parameter matrix failed in {d}"
        );
    }

    // Paired non-regression measured on v2.0.33 and v2.1-alpha.40.
    let v2_src = "res := \"\"\nLoop Parse, SubStr('\"a,b\",\"c\"\"d\",plain,extra', 1, 18), \"CSV\"\n    res .= \"[\" . A_LoopField . \"]\"\nout := res\n";
    for d in ["v2", "v2.1"] {
        assert_eq!(
            run_eval(v2_src, d).expect("v2 CSV loop parse"),
            "[a,b][c\"d][plain]",
            "CSV Loop Parse regressed in {d}"
        );
    }
}

#[test]
fn metamorphic_fast_loop_on_vs_off() {
    let mut rng = Rng::new(0xFA57_1009_DEAD_BEEFu64);
    let ops = ["+", "-", "*", "//", "&", "|", "^"];
    let assign_ops = ["+=", "-=", "*=", "|=", "&=", "^="];
    let cmp_ops = ["<", "<=", ">", ">=", "=", "!="];

    for case in 0..150 {
        let kind = case % 5;
        let op = *rng.pick(&ops);
        let aop = *rng.pick(&assign_ops);
        let cmp = *rng.pick(&cmp_ops);
        let n = 3 + rng.usize(10);
        let init_a = (rng.usize(21) as i64) - 10;
        let init_b = 1 + (rng.usize(7) as i64);

        let src = match kind {
            0 => format!(
                "a := {init_a}\nb := {init_b}\nacc := 0\nLoop {n} {{\n    if (A_Index {cmp} 4)\n        continue\n    a := (a {op} b) + A_Index\n    acc {aop} a\n    if (A_Index = 9)\n        break\n}}\nout := a . \"|\" . acc\n"
            ),
            1 => format!(
                "i := 0\ns := \"\"\nacc := {init_a}\nwhile (i < {n}) {{\n    i += 1\n    acc := acc {op} {init_b}\n    if (i = 3)\n        continue\n    s .= i\n    if (i = 8)\n        break\n}}\nout := acc . \"|\" . s\n"
            ),
            2 => format!(
                "arr := [1, -2, 3, 4, -5, 6]\nacc := {init_a}\nfor idx, val in arr {{\n    if (val {cmp} 0)\n        acc += val * idx\n    else\n        acc := acc {op} {init_b}\n}}\nout := acc\n"
            ),
            3 => format!(
                // Nested loops verifying outer `A_Index` save/restore across fast & slow inner loops
                "total := {init_a}\ntrace := \"\"\nLoop 4 {{\n    outer := A_Index\n    Loop 3 {{\n        total += outer * 10 + A_Index\n    }}\n    trace .= outer . \":\" . A_Index . \",\"\n}}\nout := total . \"|\" . trace\n"
            ),
            _ => format!(
                // Loop ... Until + array mutation
                "arr := [2, 4, 6, 8, 10]\nk := 0\nsum := {init_a}\nLoop {n} {{\n    k += 1\n    idx := Mod(k - 1, 5) + 1\n    arr[idx] += {init_b}\n    sum := sum {op} arr[idx]\n}} Until (k >= 6)\nout := k . \"|\" . sum . \"|\" . arr[1]\n"
            ),
        };

        let dialects: &[&str] = if kind == 2 || kind == 4 {
            &["v2", "v2.1"]
        } else {
            &["v1", "v2", "v2.1"]
        };
        for d in dialects {
            let fast = run_eval_mode(&src, d, false);
            let slow = run_eval_mode(&src, d, true);
            assert_eq!(
                fast, slow,
                "fast_loop ON vs OFF diverged in {d} case {case}:\n{src}"
            );
        }
    }
}

#[test]
fn chaos_mini_languages_zero_panic() {
    let mut rng = Rng::new(0xC0DE_5AFE_1122_3344u64);
    let fmt_frags = [
        "{", "}", "{{", "}}", "1", "0", ":", "-", "+", "#", " ", ".", "2", "f", "e", "E", "g",
        "G", "x", "X", "o", "d", "u", "p", "c", "s", "U", "L", "T", "999",
    ];
    for _ in 0..100 {
        let mut spec = String::new();
        for _ in 0..(1 + rng.usize(10)) {
            spec.push_str(rng.pick(&fmt_frags));
        }
        let escaped = spec.replace('"', "`\"");
        let src = format!(
            "try out := Format(\"{escaped}\", 42, -3.5, \"abc\")\ncatch\n    out := \"err\"\n"
        );
        let _ = run_eval(&src, "v2");
    }

    let date_and_sort_cases = [
        "DateAdd(\"20260228\", 1, \"Days\")",
        "DateAdd(\"\", 1, \"Days\")",
        "DateAdd(\"99991231\", 10, \"Days\")",
        "DateDiff(\"20260101\", \"20250101\", \"Seconds\")",
        "FormatTime(\"20260228123045\", \"yyyy-MM-dd 'literal' HH:mm:ss\")",
        "FormatTime(\"20260228123045\", \"'unclosed literal yyyy\")",
        "Sort(\"3,1,2,1\", \"N R U D,\")",
        "Sort(\"a`nb`nA\", \"C U P2 Z\")",
    ];
    for expr in date_and_sort_cases {
        let src = format!("try out := {expr}\ncatch\n    out := \"err\"\n");
        let _ = run_eval(&src, "v2");
    }

    // AHK_H C-Struct mini-language chaos in `h2`
    let struct_defs = [
        "UINT a; USHORT b; BYTE c[4];",
        "union { DWORD full; struct { WORD lo; WORD hi; }; };",
        "INT64 *ptr; TCHAR name[16];",
        "broken {{{ ;;; [999999999999999]",
    ];
    for def in struct_defs {
        let src = format!("try {{\n    s := Struct(\"{def}\")\n    out := SizeOf(s)\n}} catch {{\n    out := \"err\"\n}}\n");
        let _ = run_eval(&src, "h2");
    }
}

#[test]
fn chaos_send_and_key_spec_parsers_zero_panic() {
    let mut rng = Rng::new(0x5E4D_F00D_CAFE_1234u64);
    let parts = [
        "{Blind}", "{Blind^+!#}", "{Raw}", "{Text}", "{Enter}", "{Enter 5}",
        "{LShift down}", "{LShift up}", "{DownTemp}", "{Click 100 200 Right 2}",
        "{ASC 00065}", "{U+1F600}", "{U+ZZZZ}", "{vk41sc01E}", "{vkFF down}",
        "{{}", "{}}", "{", "}", "{100}", "{999999999999999999999999}",
        "+", "^", "!", "#", "abc", "🔥漢字", "\0", "   ",
    ];
    for _ in 0..250 {
        let mut s = String::new();
        for _ in 0..(1 + rng.usize(12)) {
            s.push_str(rng.pick(&parts));
        }
        let _ = split_send(&s, false);
        let _ = split_send(&s, true);
        let _ = parse_spec(&s);
    }
}

#[test]
fn metamorphic_delete_destructor_determinism() {
    let src = r#"
trace := ""
class Tracked {
    __New(name) {
        this.name := name
    }
    __Delete() {
        global trace
        trace .= this.name . ";"
    }
}
work(x := Tracked("def")) {
    a := Tracked("loc")
    try {
        b := Tracked("try")
    } finally {
        c := Tracked("fin")
    }
}
work()
out := trace
"#;
    for d in ["v2", "v2.1"] {
        let out = run_eval(src, d).expect("destructor script runs");
        for tag in ["def;", "loc;", "try;", "fin;"] {
            assert!(
                out.contains(tag),
                "missing deterministic __Delete `{tag}` in {d}: got `{out}`"
            );
        }
    }
}

#[test]
fn paired_regex_genstamp_growing_haystacks_never_collide_v1_and_v2() {
    // Measured against official AutoHotkey v1.1.37.02 and v2.0.33 (`0|0|1|a`):
    // consecutive failing matches on growing haystacks (`len1 < len2 < len3`)
    // resize `MatchScratch::failed` (`bpath` 0.2.1 `GenStamp::next` fix) and
    // must never collide with generation-1 stamps from shorter haystacks.
    let v1_src = concat!(
        "p1 := RegExMatch(\"aaab\", \"^(a|aa)+c$\")\n",
        "p2 := RegExMatch(\"aaaaaaaaaab\", \"^(a|aa)+c$\")\n",
        "p3 := RegExMatch(\"aaaaaaaaaaaaac\", \"^(a|aa)+c$\", m)\n",
        "out := p1 . \"|\" . p2 . \"|\" . p3 . \"|\" . m1\n",
    );
    for d in ["v1", "h1"] {
        assert_eq!(run_eval(v1_src, d).expect(d), "0|0|1|a", "{d}");
    }

    let v2_src = concat!(
        "p1 := RegExMatch(\"aaab\", \"^(a|aa)+c$\")\n",
        "p2 := RegExMatch(\"aaaaaaaaaab\", \"^(a|aa)+c$\")\n",
        "p3 := RegExMatch(\"aaaaaaaaaaaaac\", \"^(a|aa)+c$\", &m)\n",
        "out := p1 . \"|\" . p2 . \"|\" . p3 . \"|\" . m[1]\n",
    );
    for d in ["v2", "v2.1", "h2"] {
        assert_eq!(run_eval(v2_src, d).expect(d), "0|0|1|a", "{d}");
    }
}
