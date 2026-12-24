//! Round 4 vanilla parity regression tests (RegEx ANYCRLF/options/callouts,
//! FileOpen EOL translation / ReadLine / Write bytes / numeric flags / Length).

use std::collections::BTreeMap;
use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::{self, Dialect};
use ahk::runtime::{Report, Runtime};

#[derive(Default)]
struct MemFileDesktop {
    files: BTreeMap<String, Vec<u8>>,
    open: Vec<Option<String>>,
}

impl MemFileDesktop {
    fn key(path: &str) -> String {
        path.to_lowercase()
    }
}

impl Desktop for MemFileDesktop {}
impl Pictures for MemFileDesktop {}
impl Dialogs for MemFileDesktop {}
impl WindowsRead for MemFileDesktop {}
impl WindowsChange for MemFileDesktop {}
impl Windows for MemFileDesktop {}
impl Keyboard for MemFileDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for MemFileDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for MemFileDesktop {
    fn run(&mut self, _target: &str, _args: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for MemFileDesktop {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _p: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for MemFileDesktop {}
impl Files for MemFileDesktop {
    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        let key = Self::key(path);
        let access = mode.split('-').next().unwrap_or(mode).trim_end_matches(['\r', '\n']);
        match access {
            "r" => {
                if !self.files.contains_key(&key) {
                    return Err("(2) The system cannot find the file specified.".to_string());
                }
            }
            "w" => {
                self.files.insert(key.clone(), Vec::new());
            }
            "a" | "rw" => {
                self.files.entry(key.clone()).or_default();
            }
            _ => {}
        }
        self.open.push(Some(key));
        Ok((self.open.len() - 1) as i64)
    }

    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        let key = self
            .open
            .get(handle as usize)
            .and_then(|s| s.as_ref())
            .ok_or_else(|| "closed".to_string())?;
        let data = self.files.get(key).map(|v| v.as_slice()).unwrap_or(&[]);
        let start = (pos.max(0) as usize).min(data.len());
        let end = start.saturating_add(count.max(0) as usize).min(data.len());
        Ok(data[start..end].to_vec())
    }

    fn write_file_at(&mut self, handle: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
        let key = self
            .open
            .get(handle as usize)
            .and_then(|s| s.as_ref())
            .ok_or_else(|| "closed".to_string())?
            .clone();
        let data = self.files.entry(key).or_default();
        let start = pos.max(0) as usize;
        let end = start + bytes.len();
        if data.len() < end {
            data.resize(end, 0);
        }
        data[start..end].copy_from_slice(bytes);
        Ok(bytes.len())
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        let key = self
            .open
            .get(handle as usize)
            .and_then(|s| s.as_ref())
            .ok_or_else(|| "closed".to_string())?;
        Ok(self.files.get(key).map(|v| v.len() as i64).unwrap_or(0))
    }

    fn set_file_length(&mut self, handle: i64, size: i64) -> Result<(), String> {
        let key = self
            .open
            .get(handle as usize)
            .and_then(|s| s.as_ref())
            .ok_or_else(|| "closed".to_string())?
            .clone();
        let data = self.files.entry(key).or_default();
        data.resize(size.max(0) as usize, 0);
        Ok(())
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        if let Some(slot) = self.open.get_mut(handle as usize) {
            *slot = None;
        }
        Ok(())
    }
}
impl Clipboard for MemFileDesktop {}
impl Timers for MemFileDesktop {}
impl Hotkeys for MemFileDesktop {}
impl Sound for MemFileDesktop {}
impl Native for MemFileDesktop {}
impl Network for MemFileDesktop {}
impl Com for MemFileDesktop {}

fn run(dialect: &'static dyn Dialect, source: &str) -> Report {
    let mut desktop = MemFileDesktop::default();
    let parsed = ahk::parse_with(source, dialect).expect("parse");
    Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect)
        .run(&parsed)
}

#[test]
fn r4_1_v2_regex_default_newline_is_anycrlf_while_v1_is_crlf() {
    let report = run(
        dialect::v2(),
        r#"
out := ""
out .= RegExMatch("abc`r`n", "abc$") ","
out .= RegExMatch("abc`r`n", "D)abc$") ","
out .= RegExMatch("abc`n", "abc$") ","
out .= RegExMatch("abc`n", "D)abc$") ","
out .= RegExMatch("abc`r", "abc$") ","
out .= RegExMatch("abc" Chr(0x85), "abc$") ","
out .= RegExMatch("a`rb", "a.b") ","
out .= RegExMatch("a`r`nb", "\r.") ","
out .= RegExMatch("a`rb", "m)^b") ","
out .= RegExMatch("a`r`nb", "m)^b") ","
out .= RegExReplace("a`r`nb", "m)^", "|")
MsgBox out
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1,0,1,0,1,0,0,0,3,4,|a\r\n|b"]);

    // v1 remains CRLF by default (`abc\r\n` matches `abc$`, `abc\n` does not).
    let v1 = run(
        dialect::v1(),
        r#"
#NoEnv
out := RegExMatch("abc`r`n", "abc$") "," RegExMatch("abc`r`n", "D)abc$") "," RegExMatch("abc`n", "abc$")
MsgBox % out
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(v1.output, vec!["1,0,0"]);
}

#[test]
fn r4_2_v2_rejects_v1_only_o_and_p_regex_options() {
    let report = run(
        dialect::v2(),
        r#"
out := ""
for pat in ["P)abc", "O)abc"] {
    try {
        RegExMatch("abc", pat, &m)
        out .= "OK;"
    } catch Any as e {
        out .= Type(e) ":" e.Message ";"
    }
    try {
        RegExReplace("abc", pat, "X")
        out .= "OK;"
    } catch Any as e {
        out .= Type(e) ":" e.Message ";"
    }
}
MsgBox out
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Error:Compile error 22 at offset 1: unmatched parentheses;\
             Error:Compile error 22 at offset 1: unmatched parentheses;\
             Error:Compile error 22 at offset 1: unmatched parentheses;\
             Error:Compile error 22 at offset 1: unmatched parentheses;"
        ]
    );
}

#[test]
fn r4_3_regex_callouts_v2_and_v1_match_vanilla() {
    let report = run(
        dialect::v2(),
        r#"
clog := ""
MyCallout(m, cn, fp, hs, rx) {
    global clog
    clog .= "[" cn "@" fp ":" m[0] "|" m[1] "]"
    if (cn = 1 && fp < 4)
        return 1
    if (cn = 2)
        return -1
    return 0
}
p1 := RegExMatch("a1 a2 a3", "a(\d)(?C1:MyCallout)", &cm)
s1 := p1 ":" (cm ? cm[0] : "none") ":" clog

clog := ""
p2 := RegExMatch("a1 a2", "a(\d)(?C2:MyCallout)", &cm2)
s2 := p2 ":" (cm2 ? cm2[0] : "none") ":" clog

clog := ""
p3 := RegExMatch("a1", "a(\d)(?C:MyCallout)", &cm3)
s3 := p3 ":" (cm3 ? cm3[0] : "none") ":" clog

clog := ""
p3b := RegExMatch("a1", "a(\d)(?CMyCallout)", &cm3b)
s3b := p3b ":" clog

clog := ""
pcre_callout(m, cn, fp, hs, rx) {
    global clog
    clog .= "<" cn "@" fp ":" m[0] ">"
    return 0
}
p4 := RegExMatch("ab", "C)ab", &cm4)
s4 := p4 ":" clog

cnt := 0
RepCo(m, cn, fp, hs, rx) {
    global cnt
    cnt += 1
    return Mod(cnt, 2) = 1 ? 1 : 0
}
s5 := RegExReplace("a1 a2 a3 a4", "a(\d)(?C:RepCo)", "[$1]") ":" cnt

try {
    RegExMatch("ab", "a(?C1:NoSuchFn)b")
    s6 := "OK"
} catch Any as e {
    s6 := Type(e) ":" e.Message ":" e.Extra
}

MsgBox s1 "`n" s2 "`n" s3 "`n" s3b "`n" s4 "`n" s5 "`n" s6
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "4:a2:[1@1:a1|1][1@4:a2|2]\n\
             0:none:[2@1:a1|1]\n\
             1:a1:[0@1:a1|1]\n\
             1:[0@1:a1|1]\n\
             1:<255@1:><255@1:a><255@1:ab>\n\
             a1 [2] a3 [4]:4\n\
             ValueError:Invalid callout:NoSuchFn"
        ]
    );

    // v1 callout (existing function works; unknown function gives Compile error 39 in ErrorLevel)
    let v1 = run(
        dialect::v1(),
        r#"
#NoEnv
clog := ""
p1 := RegExMatch("a1 a2 a3", "a(\d)(?C1:V1Co)", m)
p2 := RegExMatch("a", "(?C1:UnknownFn)")
el2 := ErrorLevel
MsgBox % p1 ":" m ":" clog "|" p2 ":" el2
ExitApp

V1Co(m, cn, fp, hs, rx) {
    global clog
    clog .= "[" cn "@" fp ":" m "]"
    if (fp < 4)
        return 1
    return 0
}
"#,
    );
    assert!(v1.ok, "{:?}", v1.error);
    assert_eq!(
        v1.output,
        vec!["4:a2:[1@1:a1][1@4:a2]|:Compile error 39 at offset 14: closing ) for (?C expected"]
    );
}

#[test]
fn r4_4_to_r4_7_fileopen_v2_eol_readline_write_bytes_flags_and_truncate() {
    let report = run(
        dialect::v2(),
        r#"
esc(s) => StrReplace(StrReplace(s, "`r", "\r"), "`n", "\n")
out := ""

; 1. EOL translation on Read and Write in v2
f := FileOpen("eol.txt", "w", "UTF-8-RAW")
f.Write("A`r`nB`nC`rD")
f.Close()
for mode in ["r", "r`n", "r`r", "r`r`n"] {
    f := FileOpen("eol.txt", mode, "UTF-8-RAW")
    out .= "R(" esc(mode) ")=" esc(f.Read()) ";"
    f.Close()
}
f := FileOpen("wn.txt", "w`n", "UTF-8-RAW")
w1 := f.Write("a`nb")
w2 := f.WriteLine("cd")
f.Close()
f := FileOpen("wn.txt", "r", "UTF-8-RAW")
out .= "WN=" w1 "," w2 ":" esc(f.Read()) ";"
f.Close()

; 2. Write / WriteLine return byte count for multibyte UTF-8 and UTF-16
f := FileOpen("mb.txt", "w", "UTF-8-RAW")
out .= "U8=" f.Write("éà") ":" f.WriteLine("ü") ";"
f.Close()
f := FileOpen("u16.txt", "w", "UTF-16-RAW")
out .= "U16=" f.Write("ab") ":" f.WriteLine("cd") ";"
f.Close()

; 3. ReadLine splits on \r\n, \n, and standalone \r in v2 regardless of flags
f := FileOpen("rl.txt", "w", "UTF-8-RAW")
f.Write("A`r`nB`nC`rD`r`rE")
f.Close()
f := FileOpen("rl.txt", "r", "UTF-8-RAW")
s := ""
while !f.AtEOF
    s .= "[" esc(f.ReadLine()) "]"
f.Close()
out .= "RL=" s ";"

; 4. Numeric flags in v2 (1|4 = write + EOL_CRLF, 0|4 = read + EOL_CRLF)
f := FileOpen("nf.txt", 1 | 4, "UTF-8-RAW")
f.Write("x`ny")
f.Close()
f := FileOpen("nf.txt", 0, "UTF-8-RAW")
out .= "NF=" esc(f.Read()) ";"
f.Close()

; 5. File.Length := N clamps Pos when shrinking below Pos
f := FileOpen("tr.txt", "rw", "UTF-8-RAW")
f.Write("12345678")
f.Seek(2)
f.Length := 4
p_lt := f.Length ":" f.Pos
f.Seek(4)
f.Length := 2
p_gt := f.Length ":" f.Pos
f.Close()
out .= "TR=" p_lt "," p_gt

MsgBox out
"#,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "R(r)=A\\r\\nB\\nC\\rD;\
             R(r\\n)=A\\nB\\nC\\rD;\
             R(r\\r)=A\\r\\nB\\nC\\nD;\
             R(r\\r\\n)=A\\nB\\nC\\nD;\
             WN=4,4:a\\r\\nbcd\\r\\n;\
             U8=4:3;\
             U16=4:6;\
             RL=[A][B][C][D][][E];\
             NF=x\\r\\ny;\
             TR=4:2,2:2"
        ]
    );
}
