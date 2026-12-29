//! Integration tests for native `no_std` `SevenZip` in both `h1` and `h2`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime, Value};

#[derive(Default)]
struct FsDesktop {
    root: PathBuf,
    files: Vec<Option<Vec<u8>>>,
    file_paths: Vec<Option<PathBuf>>,
}

impl FsDesktop {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            files: Vec::new(),
            file_paths: Vec::new(),
        }
    }
}

impl Clipboard for FsDesktop {}
impl Com for FsDesktop {}
impl Desktop for FsDesktop {}
impl Dialogs for FsDesktop {}
impl Hotkeys for FsDesktop {}
impl Keyboard for FsDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Machine for FsDesktop {}
impl Native for FsDesktop {}
impl Network for FsDesktop {}
impl Pictures for FsDesktop {}
impl Pointer for FsDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for FsDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for FsDesktop {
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
        Ok(String::new())
    }
}
impl Sound for FsDesktop {}
impl Timers for FsDesktop {}
impl Windows for FsDesktop {}
impl WindowsChange for FsDesktop {}
impl WindowsRead for FsDesktop {}

impl Files for FsDesktop {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok(self.root.to_string_lossy().into_owned())
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        Ok(self.root.to_string_lossy().into_owned())
    }

    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        fs::create_dir_all(path).map_err(|e| e.to_string())?;
        Ok(String::new())
    }

    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        let buf = if mode.contains('r') && !mode.contains('w') {
            fs::read(path).map_err(|e| e.to_string())?
        } else {
            Vec::new()
        };
        self.files.push(Some(buf));
        self.file_paths.push(Some(PathBuf::from(path)));
        Ok(self.files.len() as i64)
    }

    fn write_file_at(&mut self, handle: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
        let idx = (handle as usize).checked_sub(1).ok_or("bad handle")?;
        let slot = self
            .files
            .get_mut(idx)
            .and_then(|s| s.as_mut())
            .ok_or("closed handle")?;
        let offset = pos.max(0) as usize;
        if offset > slot.len() {
            slot.resize(offset, 0);
        }
        if offset + bytes.len() > slot.len() {
            slot.resize(offset + bytes.len(), 0);
        }
        slot[offset..offset + bytes.len()].copy_from_slice(bytes);
        Ok(bytes.len())
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        let idx = (handle as usize).checked_sub(1).ok_or("bad handle")?;
        let path = self.file_paths[idx].take();
        let bytes = self.files[idx].take();
        if let (Some(p), Some(data)) = (path, bytes) {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(p, data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        fs::read(path).map_err(|e| e.to_string())
    }

    fn list_files(
        &mut self,
        folder: &str,
        _pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        fn walk(dir: &std::path::Path, recurse: bool, out: &mut Vec<String>) -> std::io::Result<()> {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let p = entry.path();
                if p.is_dir() {
                    if recurse {
                        walk(&p, true, out)?;
                    }
                } else {
                    out.push(p.to_string_lossy().into_owned());
                }
            }
            Ok(())
        }
        let recurse = mode.contains('R');
        let mut out = Vec::new();
        walk(std::path::Path::new(folder), recurse, &mut out).map_err(|e| e.to_string())?;
        out.sort();
        Ok(out)
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ahk-sevenz-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_dialect(source: &str, dialect: &'static dyn Dialect, root: PathBuf) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("parse script");
    let warnings = ahk::warnings::the_warnings_of_the_script(&statements);
    assert!(warnings.is_empty(), "unexpected static warnings: {warnings:?}");
    let mut desktop = FsDesktop::new(root);
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "runtime error: {:?}", report.error);
    assert!(
        report.warnings.is_empty(),
        "unexpected runtime #Warn warnings: {:?}",
        report.warnings
    );
    report
}

#[test]
fn h2_class_identity_properties_and_zero_warnings() {
    let dir = TempDir::new("h2-class");
    let script = r#"
tClass := Type(SevenZip)
isClass := SevenZip is Class
sz := SevenZip(42)
tInst := Type(sz)
isInst := sz is SevenZip
ver := sz.GetVersion()
subver := sz.GetSubVersion()
hwnd0 := sz.hwnd
sz.hwnd := 99
hwnd1 := sz.hwnd
arrTxt := sz.ArrayToList(["a", "b", "c"], "|")
"#;
    let report = run_dialect(script, ahk::dialect::h2(), dir.0.clone());
    assert_eq!(report.variables.get("tclass"), Some(&Value::Text("Class".into())));
    assert_eq!(report.variables.get("isclass"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("tinst"), Some(&Value::Text("SevenZip".into())));
    assert_eq!(report.variables.get("isinst"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("ver"), Some(&Value::Int(2107)));
    assert_eq!(report.variables.get("subver"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("hwnd0"), Some(&Value::Int(42)));
    assert_eq!(report.variables.get("hwnd1"), Some(&Value::Int(99)));
    assert_eq!(report.variables.get("arrtxt"), Some(&Value::Text("a|b|c".into())));
}

#[test]
fn h1_function_identity_and_roundtrip() {
    let dir = TempDir::new("h1-func");
    let src = dir.0.join("sample.txt");
    let arc = dir.0.join("out.7z");
    let out = dir.0.join("extracted");
    fs::write(&src, b"Hello AHK_H v1 SevenZip!\nHello AHK_H v1 SevenZip!\n").unwrap();

    let script = format!(
        concat!(
            "isFn := IsFunc(\"SevenZip\")\n",
            "sz := SevenZip()\n",
            "isObj := IsObject(sz)\n",
            "ver := sz.GetVersion()\n",
            "addRes := sz.Add(\"{arc}\", \"{src}\")\n",
            "h := sz.Open(\"{arc}\", 0)\n",
            "ff := sz.FindFirst(h, \"*\")\n",
            "fname := sz.GetFileName(h)\n",
            "fn := sz.FindNext(h)\n",
            "fnameAfter := sz.GetFileName(h)\n",
            "sz.Close(h)\n",
            "extRes := sz.Extract(\"{arc}\", \"{out}\")\n",
        ),
        arc = arc.to_string_lossy(),
        src = src.to_string_lossy(),
        out = out.to_string_lossy(),
    );
    let report = run_dialect(&script, ahk::dialect::h1(), dir.0.clone());
    assert_eq!(report.variables.get("isfn"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("isobj"), Some(&Value::Text("1".into())));
    assert_eq!(report.variables.get("ver"), Some(&Value::Text("1900".into())));
    assert_eq!(report.variables.get("addres"), Some(&Value::Text("Everything is Ok".into())));
    assert!(matches!(
        report.variables.get("h"),
        Some(Value::Int(n)) if *n >= 1
    ) || matches!(
        report.variables.get("h"),
        Some(Value::Text(n)) if n.as_str().parse::<i64>().unwrap_or(0) >= 1
    ));
    assert_eq!(report.variables.get("ff"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("fname"), Some(&Value::Text("sample.txt".into())));
    assert_eq!(report.variables.get("fn"), Some(&Value::Text("-1".into())));
    assert_eq!(report.variables.get("fnameafter"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("extres"), Some(&Value::Text("Everything is Ok".into())));

    let extracted = fs::read(out.join("sample.txt")).expect("read extracted file");
    assert_eq!(
        extracted,
        b"Hello AHK_H v1 SevenZip!\nHello AHK_H v1 SevenZip!\n"
    );
}

#[test]
fn sevenz_full_lifecycle_and_methods() {
    let dir = TempDir::new("h2-lifecycle");
    let f1 = dir.0.join("hello.txt");
    let f2 = dir.0.join("empty.txt");
    let f3 = dir.0.join("bin.dat");
    let f4 = dir.0.join("extra.txt");
    let arc = dir.0.join("bundle.7z");
    let out = dir.0.join("out");
    let flat = dir.0.join("flat");
    let cmd_arc = dir.0.join("cmd.7z");
    let cmd_out = dir.0.join("cmd_out");

    let text_bytes = b"Compressible text line! Compressible text line! Compressible text line!\n".repeat(4);
    let bin_bytes: Vec<u8> = (0u8..=255u8).collect();
    fs::write(&f1, &text_bytes).unwrap();
    fs::write(&f2, b"").unwrap();
    fs::write(&f3, &bin_bytes).unwrap();
    fs::write(&f4, b"extra payload").unwrap();

    let script = format!(
        concat!(
            "sz := SevenZip()\n",
            "addRes := sz.Add(\"{arc}\", [\"{f1}\", \"{f2}\", \"{f3}\"])\n",
            "errAfterAdd := sz.GetLastError()\n",
            "arcType := sz.GetType(\"{arc}\")\n",
            "testRes := sz.Test(\"{arc}\")\n",
            "cnt0 := sz.GetFileCount(\"{arc}\")\n",
            "listTxt := sz.List(\"{arc}\")\n",
            "h := sz.Open(\"{arc}\")\n",
            "foundNames := \"\"\n",
            "sz.FindFirst(h, \"*\")\n",
            "while (sz.GetFileName(h) != \"\") {{\n",
            "    foundNames .= sz.GetFileName(h) . \"|\"\n",
            "    if (sz.GetFileName(h) = \"hello.txt\") {{\n",
            "        helloOrig := sz.GetOriginalSize(h)\n",
            "        helloComp := sz.GetCompressedSize(h)\n",
            "        helloCrc := sz.GetCRC(h)\n",
            "        helloMethod := sz.GetMethod(h)\n",
            "    }}\n",
            "    if (sz.FindNext(h) = -1)\n",
            "        break\n",
            "}}\n",
            "arcOrig := sz.GetArcOriginalSize(h)\n",
            "arcFileSz := sz.GetArcFileSize(h)\n",
            "sz.Close(h)\n",
            "extRes := sz.Extract(\"{arc}\", \"{out}\")\n",
            "flatRes := sz.ExtractRoot(\"{arc}\", \"{flat}\")\n",
            "buf := Buffer(0)\n",
            "memLen := sz.ExtractMem(\"{arc}\", \"hello.txt\", &buf)\n",
            "memText := StrGet(buf, \"UTF-8\")\n",
            "binBuf := sz.ExtractMem(\"{arc}\", \"bin.dat\")\n",
            "binBufSize := binBuf.Size\n",
            "updRes := sz.Update(\"{arc}\", \"{f4}\")\n",
            "cntUpd := sz.GetFileCount(\"{arc}\")\n",
            "renRes := sz.Rename(\"{arc}\", \"hello.txt\", \"renamed.txt\")\n",
            "delRes := sz.Delete(\"{arc}\", \"empty.txt\")\n",
            "cntFinal := sz.GetFileCount(\"{arc}\")\n",
            "finalList := sz.List(\"{arc}\")\n",
            "hCrc := sz.Hash(\"{f1}\")\n",
            "cmdAdd := sz.Cmd('a \"{cmd_arc}\" \"{f1}\"')\n",
            "cmdTest := sz.Cmd('t \"{cmd_arc}\"')\n",
            "cmdExt := sz.Cmd('x \"{cmd_arc}\" -o\"{cmd_out}\"')\n",
        ),
        arc = arc.to_string_lossy(),
        f1 = f1.to_string_lossy(),
        f2 = f2.to_string_lossy(),
        f3 = f3.to_string_lossy(),
        f4 = f4.to_string_lossy(),
        out = out.to_string_lossy(),
        flat = flat.to_string_lossy(),
        cmd_arc = cmd_arc.to_string_lossy(),
        cmd_out = cmd_out.to_string_lossy(),
    );

    let report = run_dialect(&script, ahk::dialect::h2(), dir.0.clone());
    assert_eq!(report.variables.get("addres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("errafteradd"), Some(&Value::Int(0)));
    assert_eq!(report.variables.get("arctype"), Some(&Value::Int(2)));
    assert_eq!(report.variables.get("testres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("cnt0"), Some(&Value::Int(3)));
    assert_eq!(
        report.variables.get("foundnames"),
        Some(&Value::Text("hello.txt|empty.txt|bin.dat|".into()))
    );
    assert_eq!(report.variables.get("helloorig"), Some(&Value::Int(text_bytes.len() as i64)));
    assert!(matches!(report.variables.get("hellocomp"), Some(Value::Int(c)) if *c > 0 && (*c as usize) < text_bytes.len()));
    assert_eq!(report.variables.get("hellomethod"), Some(&Value::Text("Deflate".into())));
    assert_eq!(
        report.variables.get("arcorig"),
        Some(&Value::Int((text_bytes.len() + bin_bytes.len()) as i64))
    );
    assert!(matches!(report.variables.get("arcfilesz"), Some(Value::Int(n)) if *n > 32));
    assert_eq!(report.variables.get("extres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("flatres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("memlen"), Some(&Value::Int(text_bytes.len() as i64)));
    assert_eq!(
        report.variables.get("memtext"),
        Some(&Value::Text(String::from_utf8_lossy(&text_bytes).into_owned().into()))
    );
    assert_eq!(report.variables.get("binbufsize"), Some(&Value::Int(256)));
    assert_eq!(report.variables.get("updres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("cntupd"), Some(&Value::Int(4)));
    assert_eq!(report.variables.get("renres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("delres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("cntfinal"), Some(&Value::Int(3)));
    assert_eq!(report.variables.get("cmdadd"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("cmdtest"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("cmdext"), Some(&Value::Text("Everything is Ok".into())));

    if let Some(Value::Text(list_txt)) = report.variables.get("listtxt") {
        assert!(list_txt.contains("hello.txt"));
        assert!(list_txt.contains("empty.txt"));
        assert!(list_txt.contains("bin.dat"));
    } else {
        panic!("expected List output");
    }
    if let Some(Value::Text(final_list)) = report.variables.get("finallist") {
        assert!(final_list.contains("renamed.txt"));
        assert!(!final_list.contains("empty.txt"));
        assert!(final_list.contains("extra.txt"));
    } else {
        panic!("expected final List output");
    }
    if let (Some(Value::Int(crc_num)), Some(Value::Text(crc_hex))) =
        (report.variables.get("hellocrc"), report.variables.get("hcrc"))
    {
        assert_eq!(format!("{:08X}", *crc_num as u32), &**crc_hex);
    } else {
        panic!("expected CRC comparison");
    }

    assert_eq!(fs::read(out.join("hello.txt")).unwrap(), text_bytes);
    assert_eq!(fs::read(out.join("empty.txt")).unwrap(), b"");
    assert_eq!(fs::read(out.join("bin.dat")).unwrap(), bin_bytes);
    assert_eq!(fs::read(flat.join("bin.dat")).unwrap(), bin_bytes);
    assert_eq!(fs::read(cmd_out.join("hello.txt")).unwrap(), text_bytes);
}

#[test]
fn zip_format_and_password_roundtrip() {
    let dir = TempDir::new("zip-pw");
    let src = dir.0.join("secret.txt");
    let zip_arc = dir.0.join("secret.zip");
    let out = dir.0.join("unzip");
    fs::write(&src, b"top secret payload for zip").unwrap();

    let script = format!(
        concat!(
            "sz := SevenZip()\n",
            "sz.SetDefaultPassword(\"secret123\")\n",
            "pw := sz.GetDefaultPassword()\n",
            "addRes := sz.Add(\"{arc}\", \"{src}\")\n",
            "arcType := sz.GetType(\"{arc}\")\n",
            "okTest := sz.Test(\"{arc}\")\n",
            "extRes := sz.Extract(\"{arc}\", \"{out}\")\n",
            "sz2 := SevenZip()\n",
            "badTest := sz2.Test(\"{arc}\", \"wrong\")\n",
            "badErr := sz2.GetLastError()\n",
        ),
        arc = zip_arc.to_string_lossy(),
        src = src.to_string_lossy(),
        out = out.to_string_lossy(),
    );

    let report = run_dialect(&script, ahk::dialect::h2(), dir.0.clone());
    assert_eq!(report.variables.get("pw"), Some(&Value::Text("secret123".into())));
    assert_eq!(report.variables.get("addres"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("arctype"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("oktest"), Some(&Value::Text("Everything is Ok".into())));
    assert_eq!(report.variables.get("extres"), Some(&Value::Text("Everything is Ok".into())));
    assert_ne!(report.variables.get("badtest"), Some(&Value::Text("Everything is Ok".into())));
    assert!(matches!(report.variables.get("baderr"), Some(Value::Int(n)) if *n != 0));
    assert_eq!(
        fs::read(out.join("secret.txt")).unwrap(),
        b"top secret payload for zip"
    );
}

#[test]
fn corrupt_7z_rejected() {
    let dir = TempDir::new("corrupt-7z");
    let bad = dir.0.join("bad.7z");
    fs::write(&bad, b"7z\xBC\xAF\x27\x1C\x00\x04\xFF\xFF\xFF\xFFbadpayload").unwrap();

    let script = format!(
        concat!(
            "sz := SevenZip()\n",
            "h := sz.Open(\"{bad}\")\n",
            "errOpen := sz.GetLastError()\n",
            "t := sz.Test(\"{bad}\")\n",
            "errTest := sz.GetLastError()\n",
        ),
        bad = bad.to_string_lossy(),
    );

    let report = run_dialect(&script, ahk::dialect::h2(), dir.0.clone());
    assert_eq!(report.variables.get("h"), Some(&Value::Int(0)));
    assert!(matches!(report.variables.get("erropen"), Some(Value::Int(n)) if *n != 0));
    assert!(matches!(report.variables.get("errtest"), Some(Value::Int(n)) if *n != 0));
    assert_ne!(report.variables.get("t"), Some(&Value::Text("Everything is Ok".into())));
}
