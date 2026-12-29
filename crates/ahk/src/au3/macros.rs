//! All 102 `@macro` definitions for AutoIt v3.3.18.0 (`#![no_std]` / `alloc` only).

use alloc::format;
use alloc::string::{String, ToString};

use crate::au3::runtime::Au3Engine;
use crate::au3::types::Au3Value;

/// All 102 canonical `@macro` names in AutoIt 3.3.18.0 (without leading `@`).
pub const MACROS: &[&str] = &[
    "AppDataCommonDir",
    "AppDataDir",
    "AutoItExe",
    "AutoItPID",
    "AutoItVersion",
    "AutoItX64",
    "COM_EventObj",
    "CommonFilesDir",
    "Compiled",
    "ComputerName",
    "ComSpec",
    "CPUArch",
    "CR",
    "CRLF",
    "DesktopCommonDir",
    "DesktopDepth",
    "DesktopDir",
    "DesktopHeight",
    "DesktopRefresh",
    "DesktopWidth",
    "DocumentsCommonDir",
    "error",
    "exitCode",
    "exitMethod",
    "extended",
    "FavoritesCommonDir",
    "FavoritesDir",
    "GUI_CtrlHandle",
    "GUI_CtrlId",
    "GUI_DragFile",
    "GUI_DragId",
    "GUI_DropId",
    "GUI_WinHandle",
    "HomeDrive",
    "HomePath",
    "HomeShare",
    "HotKeyPressed",
    "HOUR",
    "IPAddress1",
    "IPAddress2",
    "IPAddress3",
    "IPAddress4",
    "KBLayout",
    "LF",
    "LocalAppDataDir",
    "LogonDNSDomain",
    "LogonDomain",
    "LogonServer",
    "MDAY",
    "MIN",
    "MON",
    "MSEC",
    "MUILang",
    "MyDocumentsDir",
    "NumParams",
    "OSArch",
    "OSBuild",
    "OSLang",
    "OSServicePack",
    "OSType",
    "OSVersion",
    "ProgramFilesDir",
    "ProgramsCommonDir",
    "ProgramsDir",
    "ScriptDir",
    "ScriptFullPath",
    "ScriptLineNumber",
    "ScriptName",
    "SEC",
    "StartMenuCommonDir",
    "StartMenuDir",
    "StartupCommonDir",
    "StartupDir",
    "SW_DISABLE",
    "SW_ENABLE",
    "SW_HIDE",
    "SW_LOCK",
    "SW_MAXIMIZE",
    "SW_MINIMIZE",
    "SW_RESTORE",
    "SW_SHOW",
    "SW_SHOWDEFAULT",
    "SW_SHOWMAXIMIZED",
    "SW_SHOWMINIMIZED",
    "SW_SHOWMINNOACTIVE",
    "SW_SHOWNA",
    "SW_SHOWNOACTIVATE",
    "SW_SHOWNORMAL",
    "SW_UNLOCK",
    "SystemDir",
    "TAB",
    "TempDir",
    "TRAY_ID",
    "TrayIconFlashing",
    "TrayIconVisible",
    "UserName",
    "UserProfileDir",
    "WDAY",
    "WindowsDir",
    "WorkingDir",
    "YDAY",
    "YEAR",
];

pub fn is_known_macro(name: &str) -> bool {
    let bare = name.strip_prefix('@').unwrap_or(name);
    MACROS.iter().any(|m| m.eq_ignore_ascii_case(bare))
}

fn split_script_path(path: Option<&str>) -> (String, String, String) {
    let Some(full) = path else {
        return (String::new(), String::new(), String::new());
    };
    let sep = full.rfind(['\\', '/']);
    match sep {
        Some(idx) => (
            full[..idx].to_string(),
            full[idx + 1..].to_string(),
            full.to_string(),
        ),
        None => (String::new(), full.to_string(), full.to_string()),
    }
}

/// Evaluate any of the 102 AutoIt 3.3.18.0 macros.
pub fn eval_macro(name: &str, eng: &mut Au3Engine<'_, '_>, line: u32) -> Result<Au3Value, String> {
    let lower = name.strip_prefix('@').unwrap_or(name).to_ascii_lowercase();
    let val = match lower.as_str() {
        // String / character constants
        "cr" => Au3Value::String("\r".to_string()),
        "lf" => Au3Value::String("\n".to_string()),
        "crlf" => Au3Value::String("\r\n".to_string()),
        "tab" => Au3Value::String("\t".to_string()),

        // Error / call / exit state
        "error" => Au3Value::Int32(eng.error_code),
        "extended" => Au3Value::Int32(eng.extended_code),
        "numparams" => Au3Value::Int32(eng.current_num_params()),
        "exitcode" => Au3Value::Int32(eng.exit_code),
        "exitmethod" => Au3Value::Int32(eng.exit_method),
        "hotkeypressed" => Au3Value::String(eng.last_hotkey_pressed.clone()),
        "com_eventobj" => eng
            .com_event_obj
            .map(Au3Value::ComObj)
            .unwrap_or(Au3Value::String(String::new())),

        // ShowWindow constants (Win32 SW_*)
        "sw_hide" => Au3Value::Int32(0),
        "sw_shownormal" => Au3Value::Int32(1),
        "sw_showminimized" => Au3Value::Int32(2),
        "sw_showmaximized" | "sw_maximize" => Au3Value::Int32(3),
        "sw_shownoactivate" => Au3Value::Int32(4),
        "sw_show" => Au3Value::Int32(5),
        "sw_minimize" => Au3Value::Int32(6),
        "sw_showminnoactive" => Au3Value::Int32(7),
        "sw_showna" => Au3Value::Int32(8),
        "sw_restore" => Au3Value::Int32(9),
        "sw_showdefault" => Au3Value::Int32(10),
        "sw_disable" => Au3Value::Int32(65),
        "sw_enable" => Au3Value::Int32(64),
        "sw_lock" => Au3Value::Int32(66),
        "sw_unlock" => Au3Value::Int32(67),

        // Version / runtime identity
        "autoitversion" => Au3Value::String("3.3.18.0".to_string()),
        "autoitx64" => Au3Value::Int32(if core::mem::size_of::<usize>() == 8 { 1 } else { 0 }),
        "compiled" => Au3Value::Int32(if eng.rt.au3_is_compiled() { 1 } else { 0 }),
        "autoitpid" => Au3Value::Double(eng.rt.au3_pid() as f64),
        "autoitexe" => Au3Value::String(eng.rt.au3_exe_path()),
        "scriptlinenumber" => Au3Value::Int32(if eng.rt.au3_is_compiled() { -1 } else { line as i32 }),
        "scriptdir" => Au3Value::String(split_script_path(eng.rt.au3_script_path()).0),
        "scriptname" => Au3Value::String(split_script_path(eng.rt.au3_script_path()).1),
        "scriptfullpath" => Au3Value::String(split_script_path(eng.rt.au3_script_path()).2),
        "workingdir" => Au3Value::String(eng.rt.au3_working_dir()),

        // GUI & Tray state
        "gui_ctrlid" => Au3Value::Int32(eng.gui_ctrl_id),
        "gui_ctrlhandle" => Au3Value::HWnd(eng.gui_ctrl_handle),
        "gui_winhandle" => Au3Value::HWnd(eng.gui_win_handle),
        "gui_dragid" => Au3Value::Int32(eng.gui_drag_id),
        "gui_dragfile" => Au3Value::String(eng.gui_drag_file.clone()),
        "gui_dropid" => Au3Value::Int32(eng.gui_drop_id),
        "tray_id" => Au3Value::Int32(eng.tray_id),
        "trayiconflashing" => Au3Value::Int32(if eng.tray_flashing { 1 } else { 0 }),
        "trayiconvisible" => Au3Value::Int32(if eng.tray_visible { 1 } else { 0 }),

        // Time / Date macros (via Desktop::Machine::local_time)
        "year" | "mon" | "mday" | "hour" | "min" | "sec" | "msec" | "wday" | "yday" => {
            let t = eng.rt.au3_local_time();
            match lower.as_str() {
                "year" => Au3Value::String(format!("{:04}", t.year)),
                "mon" => Au3Value::String(format!("{:02}", t.month)),
                "mday" => Au3Value::String(format!("{:02}", t.day)),
                "hour" => Au3Value::String(format!("{:02}", t.hour)),
                "min" => Au3Value::String(format!("{:02}", t.minute)),
                "sec" => Au3Value::String(format!("{:02}", t.second)),
                "msec" => Au3Value::String(format!("{:03}", t.millisecond)),
                // AutoIt @WDAY: String "1" (Sunday) .. "7" (Saturday); @YDAY: 3-digit string.
                "wday" => Au3Value::String(t.weekday_sun1.to_string()),
                "yday" => Au3Value::String(format!("{:03}", t.yearday_1)),
                _ => unreachable!(),
            }
        }

        // System / OS / CPU / Network / Desktop
        "osarch" | "cpuarch" => Au3Value::String(if core::mem::size_of::<usize>() == 8 {
            "X64".to_string()
        } else {
            "X86".to_string()
        }),
        "ostype" => Au3Value::String("WIN32_NT".to_string()),
        "osversion" => Au3Value::String(eng.rt.au3_os_version()),
        "osbuild" => Au3Value::Int32(eng.rt.au3_os_build().parse::<i32>().unwrap_or(0)),
        "osservicepack" => Au3Value::String(String::new()),
        "oslang" | "muilang" | "kblayout" => Au3Value::String("0409".to_string()),
        "computername" => Au3Value::String(eng.rt.au3_computer_name()),
        "username" => Au3Value::String(eng.rt.au3_user_name()),
        "comspec" => Au3Value::String(eng.rt.au3_env_get("ComSpec").unwrap_or_else(|| {
            if cfg!(windows) {
                "C:\\Windows\\system32\\cmd.exe".to_string()
            } else {
                "/bin/sh".to_string()
            }
        })),
        "homedrive" => Au3Value::String(eng.rt.au3_env_get("HOMEDRIVE").unwrap_or_default()),
        "homepath" => Au3Value::String(eng.rt.au3_env_get("HOMEPATH").unwrap_or_default()),
        "homeshare" => Au3Value::String(eng.rt.au3_env_get("HOMESHARE").unwrap_or_default()),
        "logondomain" => Au3Value::String(eng.rt.au3_env_get("USERDOMAIN").unwrap_or_default()),
        "logondnsdomain" => Au3Value::String(eng.rt.au3_env_get("USERDNSDOMAIN").unwrap_or_default()),
        "logonserver" => Au3Value::String(eng.rt.au3_env_get("LOGONSERVER").unwrap_or_default()),
        "desktopwidth" => Au3Value::Int32(eng.rt.au3_screen_dims().0),
        "desktopheight" => Au3Value::Int32(eng.rt.au3_screen_dims().1),
        "desktopdepth" => Au3Value::Int32(32),
        "desktoprefresh" => Au3Value::Int32(60),
        "ipaddress1" => Au3Value::String(eng.rt.au3_ip_address(0)),
        "ipaddress2" => Au3Value::String(eng.rt.au3_ip_address(1)),
        "ipaddress3" => Au3Value::String(eng.rt.au3_ip_address(2)),
        "ipaddress4" => Au3Value::String(eng.rt.au3_ip_address(3)),

        // Standard directories (via Desktop::Machine::folders)
        "tempdir" => Au3Value::String(eng.rt.au3_folder("temp")),
        "windowsdir" => Au3Value::String(eng.rt.au3_folder("windows")),
        "systemdir" => Au3Value::String(eng.rt.au3_folder("system")),
        "programfilesdir" => Au3Value::String(eng.rt.au3_folder("programfiles")),
        "commonfilesdir" => Au3Value::String(eng.rt.au3_folder("commonfiles")),
        "appdatadir" => Au3Value::String(eng.rt.au3_folder("appdata")),
        "appdatacommondir" => Au3Value::String(eng.rt.au3_folder("appdatacommon")),
        "localappdatadir" => Au3Value::String(eng.rt.au3_folder("localappdata")),
        "desktopdir" => Au3Value::String(eng.rt.au3_folder("desktop")),
        "desktopcommondir" => Au3Value::String(eng.rt.au3_folder("desktopcommon")),
        "mydocumentsdir" => Au3Value::String(eng.rt.au3_folder("mydocuments")),
        "documentscommondir" => Au3Value::String(eng.rt.au3_folder("documentscommon")),
        "favoritesdir" => Au3Value::String(eng.rt.au3_folder("favorites")),
        "favoritescommondir" => Au3Value::String(eng.rt.au3_folder("favoritescommon")),
        "programsdir" => Au3Value::String(eng.rt.au3_folder("programs")),
        "programscommondir" => Au3Value::String(eng.rt.au3_folder("programscommon")),
        "startmenudir" => Au3Value::String(eng.rt.au3_folder("startmenu")),
        "startmenucommondir" => Au3Value::String(eng.rt.au3_folder("startmenucommon")),
        "startupdir" => Au3Value::String(eng.rt.au3_folder("startup")),
        "startupcommondir" => Au3Value::String(eng.rt.au3_folder("startupcommon")),
        "userprofiledir" => Au3Value::String(eng.rt.au3_folder("userprofile")),

        _ => return Err(format!("Unknown macro: @{name}")),
    };
    Ok(val)
}
