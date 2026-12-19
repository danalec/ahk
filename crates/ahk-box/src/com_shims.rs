//! Native Linux shims for the most common Windows `ComObject` ProgIDs.
//!
//! When a script running on Linux calls `ComObject(...)` with a standard
//! Windows ProgID (`Scripting.Dictionary`, `WScript.Shell`,
//! `Scripting.FileSystemObject`, `WinHttp.WinHttpRequest`, `MSXML2.XMLHTTP`,
//! `ADODB.Stream`), `LabDesktop` instantiates one of these native Rust shims
//! instead of trying to resolve the ProgID on D-Bus. Any D-Bus name
//! (`org.freedesktop.*`, etc.) continues to route to `busctl` unchanged.

use ahk::desktop::{ComAnswer, ComValue, MemberWhat};
use std::path::Path;
use std::process::Command;

/// Result of dispatching a member on a [`ComShim`]: either an immediate
/// [`ComAnswer`], or a newly spawned child [`ComShim`] that the caller stores
/// in its COM object table and returns as `ComAnswer::Object`.
pub enum ShimOutcome {
    Answer(ComAnswer),
    Spawn(ComShim),
}

/// A native COM shim instance.
#[derive(Clone, Debug)]
pub enum ComShim {
    Dictionary(DictionaryShim),
    WScriptShell,
    ExecResult(ExecResultShim),
    FileSystemObject,
    TextStream(TextStreamShim),
    HttpRequest(HttpRequestShim),
    AdoStream(AdoStreamShim),
}

impl ComShim {
    /// Construct a shim if `prog_id` matches one of the supported Windows ProgIDs.
    pub fn from_prog_id(prog_id: &str) -> Option<Self> {
        let lower = prog_id.trim().to_ascii_lowercase();
        match lower.as_str() {
            "scripting.dictionary" => Some(Self::Dictionary(DictionaryShim::default())),
            "wscript.shell" => Some(Self::WScriptShell),
            "scripting.filesystemobject" => Some(Self::FileSystemObject),
            "winhttp.winhttprequest.5.1"
            | "winhttp.winhttprequest"
            | "msxml2.xmlhttp"
            | "msxml2.xmlhttp.6.0"
            | "msxml2.xmlhttp.3.0"
            | "msxml2.serverxmlhttp"
            | "msxml2.serverxmlhttp.6.0" => Some(Self::HttpRequest(HttpRequestShim::default())),
            "adodb.stream" => Some(Self::AdoStream(AdoStreamShim::default())),
            _ => None,
        }
    }

    /// The ProgID / type name reported by `ComObjType(obj, "Name")`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Dictionary(_) => "IDictionary",
            Self::WScriptShell => "IWshShell3",
            Self::ExecResult(_) => "IWshExec",
            Self::FileSystemObject => "IFileSystem3",
            Self::TextStream(_) => "ITextStream",
            Self::HttpRequest(_) => "IWinHttpRequest",
            Self::AdoStream(_) => "_Stream",
        }
    }

    /// Dispatch a property get/set or method call on this shim.
    pub fn invoke(
        &mut self,
        what: MemberWhat,
        name: &str,
        args: &[ComValue],
    ) -> Result<ShimOutcome, String> {
        match self {
            Self::Dictionary(d) => d.invoke(what, name, args).map(ShimOutcome::Answer),
            Self::WScriptShell => invoke_wscript_shell(what, name, args),
            Self::ExecResult(e) => e.invoke(what, name, args),
            Self::FileSystemObject => invoke_fso(what, name, args),
            Self::TextStream(s) => s.invoke(what, name, args).map(ShimOutcome::Answer),
            Self::HttpRequest(h) => h.invoke(what, name, args).map(ShimOutcome::Answer),
            Self::AdoStream(s) => s.invoke(what, name, args).map(ShimOutcome::Answer),
        }
    }

    /// Snapshot iterable `(value, variant_kind)` pairs for `for ... in obj` (`IEnumVARIANT`).
    pub fn enum_items(&self) -> Option<Vec<(ComAnswer, i64)>> {
        match self {
            Self::Dictionary(d) => Some(
                d.entries
                    .iter()
                    .map(|(k, _)| (ComAnswer::Text(k.clone()), 8i64))
                    .collect(),
            ),
            _ => None,
        }
    }
}

fn arg_text(args: &[ComValue], idx: usize) -> String {
    match args.get(idx) {
        Some(ComValue::Text(s)) => s.clone(),
        Some(ComValue::Number(n)) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                format!("{n}")
            }
        }
        Some(ComValue::Pointer(p)) => p.to_string(),
        None => String::new(),
    }
}

fn arg_num(args: &[ComValue], idx: usize) -> f64 {
    match args.get(idx) {
        Some(ComValue::Number(n)) => *n,
        Some(ComValue::Text(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        Some(ComValue::Pointer(p)) => *p as f64,
        None => 0.0,
    }
}

fn val_to_answer(val: &ComValue) -> ComAnswer {
    match val {
        ComValue::Number(n) => ComAnswer::Number(*n),
        ComValue::Text(s) => ComAnswer::Text(s.clone()),
        ComValue::Pointer(p) => ComAnswer::Number(*p as f64),
    }
}

// -- 1. Scripting.Dictionary --------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct DictionaryShim {
    entries: Vec<(String, ComValue)>,
    /// 0 = BinaryCompare (case-sensitive), 1 = TextCompare (case-insensitive).
    compare_mode: i64,
}

impl DictionaryShim {
    fn find_index(&self, key: &str) -> Option<usize> {
        if self.compare_mode == 1 {
            self.entries
                .iter()
                .position(|(k, _)| k.eq_ignore_ascii_case(key))
        } else {
            self.entries.iter().position(|(k, _)| k == key)
        }
    }

    fn invoke(
        &mut self,
        what: MemberWhat,
        name: &str,
        args: &[ComValue],
    ) -> Result<ComAnswer, String> {
        match name.to_ascii_lowercase().as_str() {
            "count" => Ok(ComAnswer::Number(self.entries.len() as f64)),
            "comparemode" => match what {
                MemberWhat::Set => {
                    self.compare_mode = arg_num(args, 0) as i64;
                    Ok(ComAnswer::Empty)
                }
                _ => Ok(ComAnswer::Number(self.compare_mode as f64)),
            },
            "add" => {
                let key = arg_text(args, 0);
                if self.find_index(&key).is_some() {
                    return Err(format!("Key {key:?} already exists in Scripting.Dictionary."));
                }
                let val = args
                    .get(1)
                    .cloned()
                    .unwrap_or_else(|| ComValue::Text(String::new()));
                self.entries.push((key, val));
                Ok(ComAnswer::Empty)
            }
            "exists" => {
                let key = arg_text(args, 0);
                // The v2 answers 1 for a true and 0 for a false: measured
                // on the binary of v2.0.33, `dict.Exists("one")` is `1`.
                Ok(ComAnswer::Number(if self.find_index(&key).is_some() {
                    1.0
                } else {
                    0.0
                }))
            }
            "item" | "" => match what {
                MemberWhat::Set => {
                    let key = arg_text(args, 0);
                    let val = args
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| ComValue::Text(String::new()));
                    if let Some(pos) = self.find_index(&key) {
                        self.entries[pos].1 = val;
                    } else {
                        self.entries.push((key, val));
                    }
                    Ok(ComAnswer::Empty)
                }
                _ => {
                    let key = arg_text(args, 0);
                    if let Some(pos) = self.find_index(&key) {
                        Ok(val_to_answer(&self.entries[pos].1))
                    } else {
                        Ok(ComAnswer::Text(String::new()))
                    }
                }
            },
            "key" => {
                let old = arg_text(args, 0);
                let new = arg_text(args, 1);
                let Some(pos) = self.find_index(&old) else {
                    return Err(format!("Key {old:?} not found in Scripting.Dictionary."));
                };
                self.entries[pos].0 = new;
                Ok(ComAnswer::Empty)
            }
            "remove" => {
                let key = arg_text(args, 0);
                let Some(pos) = self.find_index(&key) else {
                    return Err(format!("Key {key:?} not found in Scripting.Dictionary."));
                };
                self.entries.remove(pos);
                Ok(ComAnswer::Empty)
            }
            "removeall" => {
                self.entries.clear();
                Ok(ComAnswer::Empty)
            }
            "keys" => {
                let items: Vec<ComAnswer> = self
                    .entries
                    .iter()
                    .map(|(k, _)| ComAnswer::Text(k.clone()))
                    .collect();
                let count = items.len();
                Ok(ComAnswer::Array {
                    kind: 0x200C, // VT_ARRAY | VT_VARIANT
                    pointer: 0,
                    dims: vec![(0, count)],
                    items,
                })
            }
            "items" => {
                let items: Vec<ComAnswer> = self
                    .entries
                    .iter()
                    .map(|(_, v)| val_to_answer(v))
                    .collect();
                let count = items.len();
                Ok(ComAnswer::Array {
                    kind: 0x200C, // VT_ARRAY | VT_VARIANT
                    pointer: 0,
                    dims: vec![(0, count)],
                    items,
                })
            }
            other => Err(format!("Scripting.Dictionary has no member {other:?}.")),
        }
    }
}

// -- 2. WScript.Shell & ExecResult --------------------------------------------

#[derive(Clone, Debug)]
pub struct ExecResultShim {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl ExecResultShim {
    fn invoke(
        &mut self,
        _what: MemberWhat,
        name: &str,
        _args: &[ComValue],
    ) -> Result<ShimOutcome, String> {
        match name.to_ascii_lowercase().as_str() {
            "exitcode" => Ok(ShimOutcome::Answer(ComAnswer::Number(self.exit_code as f64))),
            "status" => Ok(ShimOutcome::Answer(ComAnswer::Number(1.0))),
            "stdout" => Ok(ShimOutcome::Spawn(ComShim::TextStream(
                TextStreamShim::from_string(self.stdout.clone()),
            ))),
            "stderr" => Ok(ShimOutcome::Spawn(ComShim::TextStream(
                TextStreamShim::from_string(self.stderr.clone()),
            ))),
            "terminate" => Ok(ShimOutcome::Answer(ComAnswer::Empty)),
            other => Err(format!("WshExec has no member {other:?}.")),
        }
    }
}

fn expand_env_percent(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%'
            && let Some(rel) = chars[i + 1..].iter().position(|&c| c == '%') {
                let var: String = chars[i + 1..i + 1 + rel].iter().collect();
                if !var.is_empty()
                    && let Ok(val) = std::env::var(&var) {
                        out.push_str(&val);
                        i = i + 2 + rel;
                        continue;
                    }
            }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn invoke_wscript_shell(
    what: MemberWhat,
    name: &str,
    args: &[ComValue],
) -> Result<ShimOutcome, String> {
    match name.to_ascii_lowercase().as_str() {
        "run" => {
            let cmd = arg_text(args, 0);
            let wait = args.get(2).is_some_and(|v| match v {
                ComValue::Number(n) => *n != 0.0,
                ComValue::Text(s) => !s.is_empty() && s != "0",
                ComValue::Pointer(p) => *p != 0,
            });
            if wait {
                let status = Command::new("sh")
                    .args(["-c", &cmd])
                    .status()
                    .map_err(|e| format!("WScript.Shell.Run failed: {e}"))?;
                Ok(ShimOutcome::Answer(ComAnswer::Number(
                    status.code().unwrap_or(0) as f64,
                )))
            } else {
                let _ = Command::new("sh")
                    .args(["-c", &cmd])
                    .spawn()
                    .map_err(|e| format!("WScript.Shell.Run failed: {e}"))?;
                Ok(ShimOutcome::Answer(ComAnswer::Number(0.0)))
            }
        }
        "exec" => {
            let cmd = arg_text(args, 0);
            let output = Command::new("sh")
                .args(["-c", &cmd])
                .output()
                .map_err(|e| format!("WScript.Shell.Exec failed: {e}"))?;
            Ok(ShimOutcome::Spawn(ComShim::ExecResult(ExecResultShim {
                exit_code: output.status.code().unwrap_or(0),
                stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            })))
        }
        "expandenvironmentstrings" => {
            let raw = arg_text(args, 0);
            Ok(ShimOutcome::Answer(ComAnswer::Text(expand_env_percent(
                &raw,
            ))))
        }
        "currentdirectory" => match what {
            MemberWhat::Set => {
                let dir = arg_text(args, 0);
                std::env::set_current_dir(&dir)
                    .map_err(|e| format!("WScript.Shell.CurrentDirectory: {e}"))?;
                Ok(ShimOutcome::Answer(ComAnswer::Empty))
            }
            _ => {
                let dir = std::env::current_dir()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                Ok(ShimOutcome::Answer(ComAnswer::Text(dir)))
            }
        },
        "regread" => {
            let full = arg_text(args, 0);
            let (key, value_name) = split_reg_path(&full);
            let (_kind, val) = crate::registry::value_of(&key, &value_name)?
                .ok_or_else(|| crate::registry::NOT_THERE.to_string())?;
            Ok(ShimOutcome::Answer(ComAnswer::Text(val)))
        }
        "regwrite" => {
            let full = arg_text(args, 0);
            let val = arg_text(args, 1);
            let kind = {
                let k = arg_text(args, 2);
                if k.is_empty() {
                    "REG_SZ".to_string()
                } else {
                    k
                }
            };
            let (key, value_name) = split_reg_path(&full);
            crate::registry::write(&key, &value_name, &kind, &val)?;
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "regdelete" => {
            let full = arg_text(args, 0);
            if full.ends_with('\\') {
                crate::registry::delete_key(full.trim_end_matches('\\'))?;
            } else {
                let (key, value_name) = split_reg_path(&full);
                crate::registry::delete(&key, &value_name)?;
            }
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "specialfolders" => {
            let folder = arg_text(args, 0).to_ascii_lowercase();
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let resolved = match folder.as_str() {
                "desktop" => format!("{home}/Desktop"),
                "mydocuments" | "documents" => format!("{home}/Documents"),
                "temp" => std::env::temp_dir().to_string_lossy().to_string(),
                _ => home,
            };
            Ok(ShimOutcome::Answer(ComAnswer::Text(resolved)))
        }
        other => Err(format!("WScript.Shell has no member {other:?}.")),
    }
}

fn split_reg_path(full: &str) -> (String, String) {
    if let Some((key, val)) = full.rsplit_once('\\') {
        (key.to_string(), val.to_string())
    } else {
        (full.to_string(), String::new())
    }
}

// -- 3. Scripting.FileSystemObject & TextStream -------------------------------

#[derive(Clone, Debug)]
pub struct TextStreamShim {
    path: Option<String>,
    mode: i64, // 1 = read, 2 = write, 8 = append
    content: String,
    cursor: usize,
    closed: bool,
}

impl TextStreamShim {
    pub fn from_string(content: String) -> Self {
        Self {
            path: None,
            mode: 1,
            content,
            cursor: 0,
            closed: false,
        }
    }

    pub fn open_file(path: &str, mode: i64, create: bool) -> Result<Self, String> {
        match mode {
            1 => {
                let content = std::fs::read_to_string(path)
                    .map_err(|e| format!("FileSystemObject.OpenTextFile: {e}"))?;
                Ok(Self {
                    path: Some(path.to_string()),
                    mode: 1,
                    content,
                    cursor: 0,
                    closed: false,
                })
            }
            2 => {
                if !create && !Path::new(path).exists() {
                    return Err(format!("File {path:?} does not exist."));
                }
                std::fs::write(path, "")
                    .map_err(|e| format!("FileSystemObject.OpenTextFile: {e}"))?;
                Ok(Self {
                    path: Some(path.to_string()),
                    mode: 2,
                    content: String::new(),
                    cursor: 0,
                    closed: false,
                })
            }
            8 => {
                let existing = if Path::new(path).exists() {
                    std::fs::read_to_string(path).unwrap_or_default()
                } else if create {
                    String::new()
                } else {
                    return Err(format!("File {path:?} does not exist."));
                };
                Ok(Self {
                    path: Some(path.to_string()),
                    mode: 8,
                    content: existing,
                    cursor: 0,
                    closed: false,
                })
            }
            _ => Err(format!("Invalid IOMode {mode} for OpenTextFile.")),
        }
    }

    fn flush(&self) -> Result<(), String> {
        if (self.mode == 2 || self.mode == 8)
            && let Some(path) = &self.path {
                std::fs::write(path, &self.content)
                    .map_err(|e| format!("TextStream write failed: {e}"))?;
            }
        Ok(())
    }

    fn invoke(
        &mut self,
        _what: MemberWhat,
        name: &str,
        args: &[ComValue],
    ) -> Result<ComAnswer, String> {
        match name.to_ascii_lowercase().as_str() {
            "readall" => {
                let rest = self.content[self.cursor..].to_string();
                self.cursor = self.content.len();
                Ok(ComAnswer::Text(rest))
            }
            "readline" => {
                if self.cursor >= self.content.len() {
                    return Ok(ComAnswer::Text(String::new()));
                }
                let slice = &self.content[self.cursor..];
                if let Some(pos) = slice.find('\n') {
                    let line = slice[..pos].trim_end_matches('\r').to_string();
                    self.cursor += pos + 1;
                    Ok(ComAnswer::Text(line))
                } else {
                    let line = slice.trim_end_matches('\r').to_string();
                    self.cursor = self.content.len();
                    Ok(ComAnswer::Text(line))
                }
            }
            "write" => {
                let text = arg_text(args, 0);
                self.content.push_str(&text);
                self.flush()?;
                Ok(ComAnswer::Empty)
            }
            "writeline" => {
                let text = arg_text(args, 0);
                self.content.push_str(&text);
                self.content.push('\n');
                self.flush()?;
                Ok(ComAnswer::Empty)
            }
            "atendofstream" => Ok(ComAnswer::Number(if self.cursor >= self.content.len() {
                -1.0
            } else {
                0.0
            })),
            "close" => {
                self.flush()?;
                self.closed = true;
                Ok(ComAnswer::Empty)
            }
            other => Err(format!("TextStream has no member {other:?}.")),
        }
    }
}

fn invoke_fso(
    _what: MemberWhat,
    name: &str,
    args: &[ComValue],
) -> Result<ShimOutcome, String> {
    match name.to_ascii_lowercase().as_str() {
        "fileexists" => {
            let p = arg_text(args, 0);
            Ok(ShimOutcome::Answer(ComAnswer::Number(
                if Path::new(&p).is_file() { -1.0 } else { 0.0 },
            )))
        }
        "folderexists" => {
            let p = arg_text(args, 0);
            Ok(ShimOutcome::Answer(ComAnswer::Number(
                if Path::new(&p).is_dir() { -1.0 } else { 0.0 },
            )))
        }
        "driveexists" => {
            let p = arg_text(args, 0);
            Ok(ShimOutcome::Answer(ComAnswer::Number(
                if p == "/" || Path::new(&p).exists() {
                    -1.0
                } else {
                    0.0
                },
            )))
        }
        "createfolder" => {
            let p = arg_text(args, 0);
            std::fs::create_dir_all(&p)
                .map_err(|e| format!("FileSystemObject.CreateFolder: {e}"))?;
            Ok(ShimOutcome::Answer(ComAnswer::Text(p)))
        }
        "deletefile" => {
            let p = arg_text(args, 0);
            std::fs::remove_file(&p)
                .map_err(|e| format!("FileSystemObject.DeleteFile: {e}"))?;
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "deletefolder" => {
            let p = arg_text(args, 0);
            std::fs::remove_dir_all(&p)
                .map_err(|e| format!("FileSystemObject.DeleteFolder: {e}"))?;
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "copyfile" => {
            let src = arg_text(args, 0);
            let dst = arg_text(args, 1);
            std::fs::copy(&src, &dst)
                .map_err(|e| format!("FileSystemObject.CopyFile: {e}"))?;
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "movefile" => {
            let src = arg_text(args, 0);
            let dst = arg_text(args, 1);
            std::fs::rename(&src, &dst)
                .map_err(|e| format!("FileSystemObject.MoveFile: {e}"))?;
            Ok(ShimOutcome::Answer(ComAnswer::Empty))
        }
        "createtextfile" => {
            let path = arg_text(args, 0);
            let overwrite = args.len() <= 1 || arg_num(args, 1) != 0.0;
            if !overwrite && Path::new(&path).exists() {
                return Err(format!(
                    "FileSystemObject.CreateTextFile: {path:?} already exists."
                ));
            }
            let stream = TextStreamShim::open_file(&path, 2, true)?;
            stream.flush()?;
            Ok(ShimOutcome::Spawn(ComShim::TextStream(stream)))
        }
        "opentextfile" => {
            let path = arg_text(args, 0);
            let mode = if args.len() > 1 {
                arg_num(args, 1) as i64
            } else {
                1
            };
            let create = args.len() > 2 && arg_num(args, 2) != 0.0;
            let stream = TextStreamShim::open_file(&path, mode, create)?;
            Ok(ShimOutcome::Spawn(ComShim::TextStream(stream)))
        }
        "buildpath" => {
            let base = arg_text(args, 0);
            let tail = arg_text(args, 1);
            let joined = Path::new(&base).join(&tail);
            Ok(ShimOutcome::Answer(ComAnswer::Text(
                joined.to_string_lossy().to_string(),
            )))
        }
        "getparentfoldername" => {
            let p = arg_text(args, 0);
            let parent = Path::new(&p)
                .parent()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(ShimOutcome::Answer(ComAnswer::Text(parent)))
        }
        "getfilename" => {
            let p = arg_text(args, 0);
            let n = Path::new(&p)
                .file_name()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(ShimOutcome::Answer(ComAnswer::Text(n)))
        }
        "getbasename" => {
            let p = arg_text(args, 0);
            let n = Path::new(&p)
                .file_stem()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(ShimOutcome::Answer(ComAnswer::Text(n)))
        }
        "getextensionname" => {
            let p = arg_text(args, 0);
            let n = Path::new(&p)
                .extension()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            Ok(ShimOutcome::Answer(ComAnswer::Text(n)))
        }
        "getabsolutepathname" => {
            let p = arg_text(args, 0);
            let abs = std::fs::canonicalize(&p)
                .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(&p));
            Ok(ShimOutcome::Answer(ComAnswer::Text(
                abs.to_string_lossy().to_string(),
            )))
        }
        "gettempname" => {
            let name = format!("ahk_{}.tmp", std::process::id());
            Ok(ShimOutcome::Answer(ComAnswer::Text(name)))
        }
        other => Err(format!("Scripting.FileSystemObject has no member {other:?}.")),
    }
}

// -- 4. WinHttp.WinHttpRequest / MSXML2.XMLHTTP -------------------------------

#[derive(Clone, Debug, Default)]
pub struct HttpRequestShim {
    method: String,
    url: String,
    request_headers: Vec<(String, String)>,
    status: i64,
    status_text: String,
    response_headers: Vec<(String, String)>,
    response_text: String,
    ready_state: i64,
}

impl HttpRequestShim {
    fn invoke(
        &mut self,
        _what: MemberWhat,
        name: &str,
        args: &[ComValue],
    ) -> Result<ComAnswer, String> {
        match name.to_ascii_lowercase().as_str() {
            "open" => {
                self.method = arg_text(args, 0).to_ascii_uppercase();
                self.url = arg_text(args, 1);
                self.request_headers.clear();
                self.ready_state = 1;
                Ok(ComAnswer::Empty)
            }
            "setrequestheader" => {
                let k = arg_text(args, 0);
                let v = arg_text(args, 1);
                self.request_headers.push((k, v));
                Ok(ComAnswer::Empty)
            }
            "settimeouts" => Ok(ComAnswer::Empty),
            "send" => {
                let body = arg_text(args, 0);
                let mut cmd = Command::new("curl");
                cmd.args(["-sS", "-i", "-X", &self.method]);
                for (k, v) in &self.request_headers {
                    cmd.args(["-H", &format!("{k}: {v}")]);
                }
                if !body.is_empty() {
                    cmd.args(["--data-binary", &body]);
                }
                cmd.arg(&self.url);
                let output = cmd
                    .output()
                    .map_err(|e| format!("WinHttpRequest.Send (curl) failed: {e}"))?;
                if !output.status.success() {
                    return Err(format!(
                        "WinHttpRequest.Send failed: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                let raw = String::from_utf8_lossy(&output.stdout).to_string();
                self.parse_http_response(&raw);
                self.ready_state = 4;
                Ok(ComAnswer::Empty)
            }
            "status" => Ok(ComAnswer::Number(self.status as f64)),
            "statustext" => Ok(ComAnswer::Text(self.status_text.clone())),
            "responsetext" => Ok(ComAnswer::Text(self.response_text.clone())),
            "readystate" => Ok(ComAnswer::Number(self.ready_state as f64)),
            "getresponseheader" => {
                let wanted = arg_text(args, 0);
                let found = self
                    .response_headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&wanted))
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default();
                Ok(ComAnswer::Text(found))
            }
            "getallresponseheaders" => {
                let all = self
                    .response_headers
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}\r\n"))
                    .collect::<String>();
                Ok(ComAnswer::Text(all))
            }
            other => Err(format!("WinHttpRequest has no member {other:?}.")),
        }
    }

    fn parse_http_response(&mut self, raw: &str) {
        self.response_headers.clear();
        let (head, body) = if let Some((h, b)) = raw.split_once("\r\n\r\n") {
            (h, b)
        } else if let Some((h, b)) = raw.split_once("\n\n") {
            (h, b)
        } else {
            ("", raw)
        };
        let mut lines = head.lines();
        if let Some(status_line) = lines.next() {
            let mut parts = status_line.splitn(3, ' ');
            let _proto = parts.next();
            self.status = parts
                .next()
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(200);
            self.status_text = parts.next().unwrap_or("OK").trim().to_string();
        }
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                self.response_headers
                    .push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        self.response_text = body.to_string();
    }
}

// -- 5. ADODB.Stream ----------------------------------------------------------

#[derive(Clone, Debug)]
pub struct AdoStreamShim {
    stream_type: i64, // 1 = binary, 2 = text
    charset: String,
    data: Vec<u8>,
    position: usize,
    open: bool,
}

impl Default for AdoStreamShim {
    fn default() -> Self {
        Self {
            stream_type: 2,
            charset: "UTF-8".to_string(),
            data: Vec::new(),
            position: 0,
            open: false,
        }
    }
}

impl AdoStreamShim {
    fn invoke(
        &mut self,
        what: MemberWhat,
        name: &str,
        args: &[ComValue],
    ) -> Result<ComAnswer, String> {
        match name.to_ascii_lowercase().as_str() {
            "type" => match what {
                MemberWhat::Set => {
                    self.stream_type = arg_num(args, 0) as i64;
                    Ok(ComAnswer::Empty)
                }
                _ => Ok(ComAnswer::Number(self.stream_type as f64)),
            },
            "charset" => match what {
                MemberWhat::Set => {
                    self.charset = arg_text(args, 0);
                    Ok(ComAnswer::Empty)
                }
                _ => Ok(ComAnswer::Text(self.charset.clone())),
            },
            "position" => match what {
                MemberWhat::Set => {
                    self.position = (arg_num(args, 0).max(0.0) as usize).min(self.data.len());
                    Ok(ComAnswer::Empty)
                }
                _ => Ok(ComAnswer::Number(self.position as f64)),
            },
            "size" => Ok(ComAnswer::Number(self.data.len() as f64)),
            "eos" => Ok(ComAnswer::Number(if self.position >= self.data.len() {
                -1.0
            } else {
                0.0
            })),
            "open" => {
                self.open = true;
                Ok(ComAnswer::Empty)
            }
            "close" => {
                self.open = false;
                self.data.clear();
                self.position = 0;
                Ok(ComAnswer::Empty)
            }
            "writetext" => {
                let text = arg_text(args, 0);
                let bytes = text.as_bytes();
                let end = self.position + bytes.len();
                if end > self.data.len() {
                    self.data.resize(end, 0);
                }
                self.data[self.position..end].copy_from_slice(bytes);
                self.position = end;
                Ok(ComAnswer::Empty)
            }
            "readtext" => {
                let slice = &self.data[self.position..];
                let text = String::from_utf8_lossy(slice).to_string();
                let count = if args.is_empty() {
                    -1
                } else {
                    arg_num(args, 0) as i64
                };
                if count < 0 {
                    self.position = self.data.len();
                    Ok(ComAnswer::Text(text))
                } else {
                    let taken: String = text.chars().take(count as usize).collect();
                    self.position = (self.position + taken.len()).min(self.data.len());
                    Ok(ComAnswer::Text(taken))
                }
            }
            "loadfromfile" => {
                let path = arg_text(args, 0);
                self.data = std::fs::read(&path)
                    .map_err(|e| format!("ADODB.Stream.LoadFromFile: {e}"))?;
                self.position = 0;
                Ok(ComAnswer::Empty)
            }
            "savetofile" => {
                let path = arg_text(args, 0);
                std::fs::write(&path, &self.data)
                    .map_err(|e| format!("ADODB.Stream.SaveToFile: {e}"))?;
                Ok(ComAnswer::Empty)
            }
            other => Err(format!("ADODB.Stream has no member {other:?}.")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_shim_supports_crud_and_case_modes() {
        let mut dict = ComShim::from_prog_id("Scripting.Dictionary").unwrap();
        dict.invoke(
            MemberWhat::Call,
            "Add",
            &[ComValue::Text("Foo".into()), ComValue::Number(42.0)],
        )
        .unwrap();
        assert!(matches!(
            dict.invoke(MemberWhat::Call, "Exists", &[ComValue::Text("Foo".into())])
                .unwrap(),
            ShimOutcome::Answer(ComAnswer::Number(n)) if n != 0.0
        ));
        assert!(matches!(
            dict.invoke(MemberWhat::Get, "Count", &[]).unwrap(),
            ShimOutcome::Answer(ComAnswer::Number(n)) if n == 1.0
        ));
        assert!(matches!(
            dict.invoke(MemberWhat::Get, "Item", &[ComValue::Text("Foo".into())])
                .unwrap(),
            ShimOutcome::Answer(ComAnswer::Number(n)) if n == 42.0
        ));
        dict.invoke(MemberWhat::Set, "CompareMode", &[ComValue::Number(1.0)])
            .unwrap();
        assert!(matches!(
            dict.invoke(MemberWhat::Call, "Exists", &[ComValue::Text("foo".into())])
                .unwrap(),
            ShimOutcome::Answer(ComAnswer::Number(n)) if n != 0.0
        ));
        dict.invoke(MemberWhat::Call, "Remove", &[ComValue::Text("foo".into())])
            .unwrap();
        assert!(matches!(
            dict.invoke(MemberWhat::Get, "Count", &[]).unwrap(),
            ShimOutcome::Answer(ComAnswer::Number(n)) if n == 0.0
        ));
    }

    #[test]
    fn wscript_shell_and_fso_and_adodb_stream_shims_work_natively_on_linux() {
        let mut shell = ComShim::from_prog_id("WScript.Shell").unwrap();
        let ShimOutcome::Spawn(mut exec) = shell
            .invoke(
                MemberWhat::Call,
                "Exec",
                &[ComValue::Text("echo hello-from-shim".into())],
            )
            .unwrap()
        else {
            panic!("expected ExecResult shim");
        };
        let ShimOutcome::Spawn(mut stdout) = exec.invoke(MemberWhat::Get, "StdOut", &[]).unwrap()
        else {
            panic!("expected TextStream shim");
        };
        let ShimOutcome::Answer(ComAnswer::Text(out)) =
            stdout.invoke(MemberWhat::Call, "ReadAll", &[]).unwrap()
        else {
            panic!("expected stdout text");
        };
        assert_eq!(out.trim(), "hello-from-shim");

        let mut fso = ComShim::from_prog_id("Scripting.FileSystemObject").unwrap();
        let tmp = std::env::temp_dir().join(format!("ahk-fso-test-{}.txt", std::process::id()));
        let tmp_str = tmp.to_string_lossy().to_string();
        let ShimOutcome::Spawn(mut writer) = fso
            .invoke(
                MemberWhat::Call,
                "OpenTextFile",
                &[
                    ComValue::Text(tmp_str.clone()),
                    ComValue::Number(2.0),
                    ComValue::Number(1.0),
                ],
            )
            .unwrap()
        else {
            panic!("expected TextStream writer");
        };
        writer
            .invoke(MemberWhat::Call, "WriteLine", &[ComValue::Text("line1".into())])
            .unwrap();
        writer.invoke(MemberWhat::Call, "Close", &[]).unwrap();

        let mut ado = ComShim::from_prog_id("ADODB.Stream").unwrap();
        ado.invoke(MemberWhat::Call, "Open", &[]).unwrap();
        ado.invoke(
            MemberWhat::Call,
            "LoadFromFile",
            &[ComValue::Text(tmp_str.clone())],
        )
        .unwrap();
        let ShimOutcome::Answer(ComAnswer::Text(read)) =
            ado.invoke(MemberWhat::Call, "ReadText", &[]).unwrap()
        else {
            panic!("expected ADODB text");
        };
        assert_eq!(read.trim(), "line1");
        let _ = std::fs::remove_file(&tmp);
    }
}
