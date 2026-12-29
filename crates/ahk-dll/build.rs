//! Generates ordinal-pinned `.def` export files for Windows `cdylib` builds
//! of `ahk-dll`, matching the measured fork ordinals in `src/contract.rs`.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let is_v2 = env::var("CARGO_FEATURE_V2_SHAPE").is_ok();
    let is_mini = env::var("CARGO_FEATURE_MINI").is_ok();
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set"));
    let def_path = out_dir.join("ahk_dll.def");

    let mut lines = vec!["LIBRARY ahk_dll".to_string(), "EXPORTS".to_string()];

    if is_v2 {
        // Exact measured ordinals of v2-H (ordinals 3..17; 1, 2, 7, 8 are
        // MinHook / raw C++ pointer exports excluded by design).
        let exports: &[(&str, u16, bool)] = &[
            ("NewThread", 3, false),
            ("addScript", 4, false),
            ("ahkExec", 5, false),
            ("ahkExecuteLine", 6, false),
            ("ahkFunction", 9, false),
            ("ahkLabel", 10, false),
            ("ahkPause", 11, false),
            ("ahkPostFunction", 12, false),
            ("ahkReady", 13, false),
            ("ahkassign", 14, false),
            ("ahkgetvar", 15, false),
            ("g_FirstThreadID", 16, true),
            ("g_ThreadExitApp", 17, true),
        ];
        for (name, ordinal, is_data) in exports {
            if *is_data {
                lines.push(format!("    {name} @{ordinal} DATA"));
            } else {
                lines.push(format!("    {name} @{ordinal}"));
            }
        }
        if !is_mini {
            lines.push("    DllCanUnloadNow".to_string());
            lines.push("    DllGetClassObject".to_string());
            lines.push("    DllRegisterServer".to_string());
            lines.push("    DllUnregisterServer".to_string());
        }
        lines.push("    ahkIsUnicode".to_string());
        lines.push("    ahkLastReason".to_string());
    } else {
        // Exact measured DLL ordinals of v1-H (ahkdll-v1-release/x64w/AutoHotkey.dll).
        let exports: &[(&str, u16)] = &[
            ("ADDFILE", 1),
            ("ADDSCRIPT", 2),
            ("AHKASSIGN", 3),
            ("AHKDLL", 4),
            ("AHKEXEC", 5),
            ("AHKEXECUTELINE", 6),
            ("AHKFUNCTION", 9),
            ("AHKGETVAR", 10),
            ("AHKISUNICODE", 11),
            ("AHKLABEL", 12),
            ("AHKPAUSE", 13),
            ("AHKPOSTFUNCTION", 14),
            ("AHKREADY", 15),
            ("AHKRELOAD", 16),
            ("AHKTERMINATE", 17),
            ("AHKTEXTDLL", 18),
            ("AddFile", 19),
            ("AddScript", 20),
            ("Addfile", 21),
            ("Addscript", 22),
            ("AhkAssign", 23),
            ("AhkDll", 24),
            ("AhkExec", 25),
            ("AhkExecuteLine", 26),
            ("AhkExecuteline", 27),
            ("AhkFunction", 32),
            ("AhkGetVar", 33),
            ("AhkGetvar", 34),
            ("AhkIsUnicode", 35),
            ("AhkIsunicode", 36),
            ("AhkLabel", 37),
            ("AhkPause", 38),
            ("AhkPostFunction", 39),
            ("AhkPostfunction", 40),
            ("AhkReady", 41),
            ("AhkReload", 42),
            ("AhkTerminate", 43),
            ("AhkTextDll", 44),
            ("AhkTextdll", 45),
            ("Ahkassign", 46),
            ("Ahkdll", 47),
            ("Ahkexec", 48),
            ("AhkexecuteLine", 49),
            ("Ahkexecuteline", 50),
            ("Ahkfunction", 55),
            ("AhkgetVar", 56),
            ("Ahkgetvar", 57),
            ("AhkisUnicode", 58),
            ("Ahkisunicode", 59),
            ("Ahklabel", 60),
            ("Ahkpause", 61),
            ("AhkpostFunction", 62),
            ("Ahkpostfunction", 63),
            ("Ahkready", 64),
            ("Ahkreload", 65),
            ("Ahkterminate", 66),
            ("AhktextDll", 67),
            ("Ahktextdll", 68),
            ("addFile", 75),
            ("addScript", 76),
            ("addfile", 77),
            ("addscript", 78),
            ("ahkAssign", 79),
            ("ahkDll", 80),
            ("ahkExec", 81),
            ("ahkExecuteLine", 82),
            ("ahkExecuteline", 83),
            ("ahkFunction", 88),
            ("ahkGetVar", 89),
            ("ahkGetvar", 90),
            ("ahkIsUnicode", 91),
            ("ahkIsunicode", 92),
            ("ahkLabel", 93),
            ("ahkPause", 94),
            ("ahkPostFunction", 95),
            ("ahkPostfunction", 96),
            ("ahkReady", 97),
            ("ahkReload", 98),
            ("ahkTerminate", 99),
            ("ahkTextDll", 100),
            ("ahkTextdll", 101),
            ("ahkassign", 102),
            ("ahkdll", 103),
            ("ahkexec", 104),
            ("ahkexecuteLine", 105),
            ("ahkexecuteline", 106),
            ("ahkfunction", 111),
            ("ahkgetVar", 112),
            ("ahkgetvar", 113),
            ("ahkisUnicode", 114),
            ("ahkisunicode", 115),
            ("ahklabel", 116),
            ("ahkpause", 117),
            ("ahkpostFunction", 118),
            ("ahkpostfunction", 119),
            ("ahkready", 120),
            ("ahkreload", 121),
            ("ahkterminate", 122),
            ("ahktextDll", 123),
            ("ahktextdll", 124),
        ];
        for (name, ordinal) in exports {
            lines.push(format!("    {name} @{ordinal}"));
        }
        if !is_mini {
            lines.push("    DllCanUnloadNow @69".to_string());
            lines.push("    DllGetClassObject @70".to_string());
            lines.push("    DllRegisterServer @71".to_string());
            lines.push("    DllUnregisterServer @72".to_string());
            lines.push("    com_ahkReady @125".to_string());
            lines.push("    com_ahkTerminate @126".to_string());
        }
        lines.push("    ahkLastReason".to_string());
    }

    fs::write(&def_path, lines.join("\n") + "\n").expect("write ahk_dll.def");
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
    } else if target_env == "gnu" {
        println!("cargo:rustc-cdylib-link-arg={}", def_path.display());
    }
}
