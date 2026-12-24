//! The machine, the session and the user.
//!
//! The runtime does no I/O of its own: the names of the machine -- the
//! user, the computer, the shell, the folders, the version of the
//! operating system, the language, the rights of the script and the idle
//! times -- are asked of the desktop, and the box is the desktop.
//!
//! The box is a Linux machine, and the answers are read where Linux keeps
//! them: the environment of the session, the files of the XDG base
//! directories and the release of the kernel. The values were measured on
//! the Linux box: the user is `<user>`, the computer is `<host>`, the shell
//! is `/usr/bin/zsh`, and the version of the operating system is the
//! release of the kernel.
//!
//! The two things that only Linux had at first -- the release of the kernel
//! and the effective user id -- are asked of every Unix of the tree now, and
//! a system that has neither answers with the reason it cannot.
//!
//! # macOS
//!
//! macOS is a Unix and it keeps its answers in other places. The name of the
//! machine is asked of the kernel there, as on Linux (`gethostname`): the
//! session of macOS does not carry `HOSTNAME`. The rights of an administrator
//! are the effective user id, as on Linux. The version of the system is the
//! one the product calls itself (`sw_vers`), and not the release of the
//! kernel of Darwin. The folders are the ones of `~/Library` and of
//! `/Library`, and not the ones of XDG: a variable of XDG that the user set
//! by hand still wins over the folder of the platform.

use std::path::Path;

use ahk::desktop::{Folders, Idle};

/// The name of the user that launched the session.
///
/// The session carries it in `USER`: the box has one session and one user,
/// and the shell of the session sets the name.
/// The path of the executable that is running the script.
///
/// It is what `A_AhkPath` answers. The path of the binary of the runner is
/// the path of the process, and the process reads it out of itself.
pub fn executable() -> Result<String, String> {
    std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| format!("the machine did not say the path of the interpreter: {error}"))
}

pub fn user_name() -> Result<String, String> {
    from_the_environment("USER", "name of the user")
}

/// The name of the computer, as the network sees it.
///
/// The kernel knows it, and the kernel is the one that answers even when
/// the session carries no `HOSTNAME`: measured on the Linux box, a run
/// that comes over SSH has no `HOSTNAME` in its environment, and the
/// computer is still named by the kernel.
pub fn computer_name() -> Result<String, String> {
    // The kernel of every Unix of the tree answers this, and it answers it
    // even where the session carries no `HOSTNAME` -- macOS carries none.
    #[cfg(unix)]
    if let Some(name) = the_name_of_the_machine() {
        return Ok(name);
    }
    from_the_environment("HOSTNAME", "name of the computer")
}

/// The name of the machine, as the kernel keeps it.
#[cfg(unix)]
fn the_name_of_the_machine() -> Option<String> {
    let mut buffer = [0u8; 256];
    let asked = crate::sys::gethostname(&mut buffer);
    if asked != 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(buffer.len());
    let name = String::from_utf8_lossy(&buffer[..end]).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

/// The program that runs a command of the session.
///
/// v2 calls it `A_ComSpec`, and on the machine of the box it is the shell
/// of the session: `/usr/bin/zsh`.
///
/// On macOS a process that launchd started -- one that the Finder opened, or
/// a LaunchAgent -- has no shell of a session in its environment. The system
/// gives an account made since macOS 10.15 the `zsh`, and `/bin/zsh` is the
/// answer when the session says nothing.
pub fn shell() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(shell) = from_the_environment("SHELL", "shell") {
            return Ok(shell);
        }
        if Path::new("/bin/zsh").is_file() {
            return Ok("/bin/zsh".to_string());
        }
    }
    from_the_environment("SHELL", "shell")
}

/// A value of the environment of the session.
///
/// A variable the session does not carry is the reason of the failure, and
/// the reason says which one it was.
fn from_the_environment(name: &str, what: &str) -> Result<String, String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Err(format!(
            "the session does not carry the {what}: the environment has no {name}."
        )),
    }
}

/// The version of the operating system.
///
/// On this machine the version of the operating system is the release of
/// the kernel, and the kernel keeps it in `/proc/sys/kernel/osrelease`.
pub fn os_version() -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        let release = std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map_err(|error| format!("the release of the kernel cannot be read: {error}"))?;
        Ok(release.trim().to_string())
    }
    #[cfg(target_os = "macos")]
    {
        // The version of macOS is the one the product calls itself, and it
        // is not the release of the kernel: `uname -r` answers the release
        // of Darwin there, which is a number a script cannot compare with
        // the name of the system. The tool of the machine says the product.
        let output = std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .map_err(|error| format!("the version of the system cannot be read: {error}"))?;
        if !output.status.success() {
            return Err("the machine did not say the version of the system".to_string());
        }
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if version.is_empty() {
            return Err("the machine said no version of the system".to_string());
        }
        Ok(version)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        // The other Unix (FreeBSD): the release of the kernel, the
        // same shape as the Linux branch, read with `uname -r`.
        let output = std::process::Command::new("uname")
            .arg("-r")
            .output()
            .map_err(|error| format!("the release of the kernel cannot be read: {error}"))?;
        if !output.status.success() {
            return Err("the machine did not say the release of the kernel".to_string());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

/// The language of the session.
///
/// The session carries it in `LC_ALL`, `LANG` or `LANGUAGE`, in that order
/// of preference, and the file of the system is the last word:
/// `/etc/locale.conf` has `LANG=<locale>` on the box.
pub fn language() -> Result<String, String> {
    for name in ["LC_ALL", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(name)
            && !value.is_empty() {
                return Ok(value);
            }
    }
    if let Some(locale) = the_locale_of_the_system() {
        return Ok(locale);
    }
    Err(
        "the session does not carry the language: the environment has no LC_ALL, LANG or \
         LANGUAGE, and /etc/locale.conf is not there."
            .to_string(),
    )
}

/// Map a POSIX / macOS locale tag (e.g. `en_US.UTF-8`, `pt-BR`) to its Windows
/// UI language identifier (`LCID`), used by v1 `A_Language`.
pub fn system_language_id() -> Result<u16, String> {
    let raw = language()?;
    // Strip encoding (`.UTF-8`) and modifier (`@euro`), take first entry of `LANGUAGE`.
    let head = raw.split(':').next().unwrap_or(&raw);
    let core = head.split(['.', '@']).next().unwrap_or(head).trim();
    let normalized = core.replace('-', "_").to_ascii_lowercase();
    let id = match normalized.as_str() {
        "c" | "posix" | "en_us" | "en" => 0x0409,
        "en_gb" => 0x0809,
        "en_au" => 0x0c09,
        "en_ca" => 0x1009,
        "pt_br" => 0x0416,
        "pt_pt" | "pt" => 0x0816,
        "es_es" | "es" => 0x0c0a,
        "es_mx" => 0x080a,
        "fr_fr" | "fr" => 0x040c,
        "fr_ca" => 0x0c0c,
        "de_de" | "de" => 0x0407,
        "de_at" => 0x0c07,
        "de_ch" => 0x0807,
        "it_it" | "it" => 0x0410,
        "ja_jp" | "ja" => 0x0411,
        "ko_kr" | "ko" => 0x0412,
        "zh_cn" | "zh_hans" | "zh" => 0x0804,
        "zh_tw" | "zh_hant" => 0x0404,
        "zh_hk" => 0x0c04,
        "ru_ru" | "ru" => 0x0419,
        "pl_pl" | "pl" => 0x0415,
        "tr_tr" | "tr" => 0x041f,
        "nl_nl" | "nl" => 0x0413,
        "sv_se" | "sv" => 0x041d,
        "uk_ua" | "uk" => 0x0422,
        _ => {
            return Err(format!(
                "the machine has no Windows language identifier for the locale `{raw}`."
            ));
        }
    };
    Ok(id)
}

/// The language of the system, from `/etc/locale.conf`, or from the
/// preferences of the user on macOS.
fn the_locale_of_the_system() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        // The preferences of the user name the locale, and a process that
        // launchd started carries no `LANG` for it.
        let output = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleLocale"])
            .output()
            .ok()?;
        if output.status.success() {
            let locale = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !locale.is_empty() {
                return Some(locale);
            }
        }
    }
    let text = std::fs::read_to_string("/etc/locale.conf").ok()?;
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != "LANG" {
            continue;
        }
        let value = value.trim().trim_matches('"');
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

/// Whether the script runs with the rights of an administrator.
///
/// On Linux the rights of an administrator are the effective user id: the
/// root is the one that is zero. Measured on the box, the
/// user of the session is the 1000, and a script of that session is not
/// elevated.
///
/// The rule is the one of every Unix of the tree: macOS and FreeBSD answer
/// the same question the same way.
pub fn is_admin() -> Result<bool, String> {
    #[cfg(unix)]
    {
        Ok(crate::sys::geteuid() == 0)
    }
    #[cfg(not(unix))]
    {
        Err(
            "the rights of an administrator are the effective user id, and this machine has no \
             user id."
                .to_string(),
        )
    }
}

/// The folders of the machine.
///
/// The folders of Linux are the ones of the XDG base directories, and the
/// ones of macOS are the ones of its Library. A folder the machine does not
/// have is not in the answer: the tree asks the machine, and the machine
/// does not have what is not there.
pub fn folders() -> Result<Folders, String> {
    let home = std::env::var("HOME").ok().filter(|value| !value.is_empty());
    let data = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|value| !value.is_empty());
    // The folder of the temporary files. On a Linux box it is `TMPDIR` and
    // then `/tmp`; on another platform the machine knows its own folder, and
    // the answer is the one of the platform: a Windows host that has a `/tmp`
    // of its own (the one of the shell) still wants `%TEMP%` here.
    let temp = the_folder_of_the_temporary_files();
    let is_on_the_disk = |path: &str| Path::new(path).exists();
    #[cfg(target_os = "macos")]
    {
        Ok(the_folders_of_a_mac(
            home.as_deref(),
            data.as_deref(),
            temp.as_deref(),
            is_on_the_disk,
        ))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let config = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|value| !value.is_empty());
        Ok(the_folders_of_the_xdg(
            home.as_deref(),
            data,
            config,
            temp,
            is_on_the_disk,
        ))
    }
}

/// The folders of the machine, the way macOS keeps them.
///
/// WHY a table of its own: the folders of macOS are the ones of `~/Library`
/// and of `/Library`, and the ones of XDG are not there at all -- a script
/// that writes its data in `A_AppData` must not make a `~/.local/share` on
/// a Mac. A variable of XDG that the user set by hand is kept, the way the
/// store of the registry keeps it: the user who set it meant it.
#[cfg(any(target_os = "macos", test))]
fn the_folders_of_a_mac(
    home: Option<&str>,
    data: Option<&str>,
    temp: Option<&str>,
    is_on_the_disk: impl Fn(&str) -> bool,
) -> Folders {
    let of_the_user = |leaf: &str| home.map(|home| format!("{home}/{leaf}"));
    let on = |path: Option<String>| path.filter(|path| is_on_the_disk(path));
    Folders {
        // `A_AppData`: the folder the applications of the user keep their
        // data in, and the one of XDG when the user named one.
        app_data: on(data
            .map(String::from)
            .or_else(|| of_the_user("Library/Application Support"))),
        // `A_AppDataCommon`: the same folder, for everybody.
        app_data_common: on(Some("/Library/Application Support".to_string())),
        desktop: on(of_the_user("Desktop")),
        // macOS has no desktop for everybody.
        desktop_common: None,
        // macOS has no start menu: the applications are the folder of them.
        start_menu: None,
        start_menu_common: None,
        programs: on(of_the_user("Applications")),
        programs_common: on(Some("/Applications".to_string())),
        // The things that start with the session of the user are the agents
        // of the user, and the ones that start for everybody are in `/Library`.
        startup: on(of_the_user("Library/LaunchAgents")),
        startup_common: on(Some("/Library/LaunchAgents".to_string())),
        my_documents: on(of_the_user("Documents")),
        temp: on(temp.map(String::from)),
    }
}

/// The folders of the machine, the way the XDG base directories keep them.
#[cfg(any(test, not(target_os = "macos")))]
fn the_folders_of_the_xdg(
    home: Option<&str>,
    data: Option<String>,
    config: Option<String>,
    temp: Option<String>,
    is_on_the_disk: impl Fn(&str) -> bool,
) -> Folders {
    let home = home.map(String::from);
    let data = data.or_else(|| home.as_ref().map(|home| format!("{home}/.local/share")));
    let config =
        config.or_else(|| home.as_ref().map(|home| format!("{home}/.config")));
    let on = |path: Option<String>| path.filter(|path| is_on_the_disk(path));
    Folders {
        app_data: on(data.clone()),
        app_data_common: on(Some("/usr/share".to_string())),
        desktop: on(desktop_of_the_user(config.as_deref(), home.as_deref())),
        // The machine has no desktop for everybody: the desktop of the
        // session is the one of the user.
        desktop_common: None,
        start_menu: on(data.as_ref().map(|data| format!("{data}/applications"))),
        start_menu_common: on(Some("/usr/share/applications".to_string())),
        // The machine has no programs folder: the start menu of the user
        // is the folder of the applications.
        programs: None,
        programs_common: None,
        startup: on(config.as_ref().map(|config| format!("{config}/autostart"))),
        startup_common: on(Some("/etc/xdg/autostart".to_string())),
        my_documents: on(documents_of_the_user(config.as_deref(), home.as_deref())),
        temp: on(temp),
    }
}

/// The desktop of the user, as `xdg-user-dir-update` wrote it.
#[cfg(any(test, not(target_os = "macos")))]
fn desktop_of_the_user(config: Option<&str>, home: Option<&str>) -> Option<String> {
    user_dir(config, home, "XDG_DESKTOP_DIR").or_else(|| home.map(|home| format!("{home}/Desktop")))
}

/// The documents of the user, as `xdg-user-dir-update` wrote them.
#[cfg(any(test, not(target_os = "macos")))]
fn documents_of_the_user(config: Option<&str>, home: Option<&str>) -> Option<String> {
    user_dir(config, home, "XDG_DOCUMENTS_DIR")
        .or_else(|| home.map(|home| format!("{home}/Documents")))
}

/// A folder of the user, as the file of the user directories writes it.
///
/// The file is `user-dirs.dirs`, and the tool that writes it is
/// `xdg-user-dir-update`.
#[cfg(any(test, not(target_os = "macos")))]
fn user_dir(config: Option<&str>, home: Option<&str>, key: &str) -> Option<String> {
    let config = config?;
    let text = std::fs::read_to_string(format!("{config}/user-dirs.dirs")).ok()?;
    the_user_dir(&text, home, key)
}

/// A folder of the user, as the text of the file of the user directories
/// writes it.
///
/// The file is written with the home of the user in it:
/// `XDG_DESKTOP_DIR="$HOME/Desktop"`.
#[cfg(any(test, not(target_os = "macos")))]
fn the_user_dir(text: &str, home: Option<&str>, key: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        let Some((name, value)) = trimmed.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        let value = value.trim().trim_matches('"');
        if !value.is_empty() {
            return Some(expand_the_home(value, home));
        }
    }
    None
}

/// A path with the home of the user put in it.
#[cfg(any(test, not(target_os = "macos")))]
fn expand_the_home(value: &str, home: Option<&str>) -> String {
    let Some(home) = home else {
        return value.to_string();
    };
    if let Some(rest) = value.strip_prefix("${HOME}") {
        return format!("{home}{rest}");
    }
    if let Some(rest) = value.strip_prefix("$HOME") {
        return format!("{home}{rest}");
    }
    value.to_string()
}

/// The folder of the temporary files of the machine.
///
/// `TMPDIR` is the one of the session on a Linux box, and `/tmp` is the
/// folder every one of them has. Another machine -- a Windows host -- knows
/// its own folder, and it is the answer there: a host that carries the
/// `/tmp` of a shell is still a host whose temporary files are `%TEMP%`.
fn normalize_temp_folder(path: String) -> String {
    if path.len() > 1 {
        path.trim_end_matches('/').to_string()
    } else {
        path
    }
}

fn the_folder_of_the_temporary_files() -> Option<String> {
    if let Some(value) = std::env::var("TMPDIR")
        .ok()
        .filter(|value| !value.is_empty())
    {
        return Some(normalize_temp_folder(value));
    }
    if cfg!(target_os = "linux") {
        return Some("/tmp".to_string());
    }
    let folder = std::env::temp_dir();
    let folder = folder.to_string_lossy().to_string();
    if folder.is_empty() {
        None
    } else {
        Some(normalize_temp_folder(folder))
    }
}

/// How long the session has been idle, in milliseconds.
///
/// The box has no idle monitor: measured, the XDG portal of
/// the box does not publish the `org.freedesktop.portal.Idle` interface,
/// and there is no idle time to read.
pub fn idle_times() -> Result<Idle, String> {
    Err(
        "the XDG portal of this box does not publish the Idle interface, and the session has no \
         idle monitor."
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::{the_folders_of_a_mac, the_folders_of_the_xdg, the_user_dir};

    /// The folders of a Mac are the ones of its Library, and a folder that is
    /// not on the disk is a folder the machine does not have.
    ///
    /// WHY the test runs on every host: the table is read against a disk that
    /// is named in the test, and not against the disk of the host -- so the
    /// shape of the answer is pinned on a Windows box too, where no Mac is.
    #[test]
    fn the_folders_of_a_mac_are_the_ones_of_its_library() {
        let on_the_disk = |path: &str| {
            path.starts_with("/Users/u/")
                || path == "/var/folders/t/T"
                || matches!(path, "/Applications" | "/Library/Application Support")
        };
        let folders = the_folders_of_a_mac(
            Some("/Users/u"),
            None,
            Some("/var/folders/t/T"),
            on_the_disk,
        );
        assert_eq!(
            folders.app_data.as_deref(),
            Some("/Users/u/Library/Application Support")
        );
        assert_eq!(folders.app_data_common.as_deref(), Some("/Library/Application Support"));
        assert_eq!(folders.desktop.as_deref(), Some("/Users/u/Desktop"));
        assert_eq!(folders.my_documents.as_deref(), Some("/Users/u/Documents"));
        assert_eq!(folders.startup.as_deref(), Some("/Users/u/Library/LaunchAgents"));
        assert_eq!(folders.programs.as_deref(), Some("/Users/u/Applications"));
        assert_eq!(folders.programs_common.as_deref(), Some("/Applications"));
        assert_eq!(folders.temp.as_deref(), Some("/var/folders/t/T"));
        // `/Library/LaunchAgents` is not on the disk of the test, and the
        // machine does not have it.
        assert_eq!(folders.startup_common, None);
        // A Mac has no start menu and no desktop for everybody.
        assert_eq!(folders.start_menu, None);
        assert_eq!(folders.start_menu_common, None);
        assert_eq!(folders.desktop_common, None);
        // Nothing of XDG is made on a Mac.
        assert!(
            folders.app_data.as_deref().is_none_or(|path| !path.contains(".local")),
            "{:?}",
            folders.app_data
        );
    }

    /// A variable of XDG that the user set by hand wins over the folder of
    /// the platform, and a Mac with no home has no folder of the user.
    #[test]
    fn the_variable_of_the_user_wins_and_a_mac_without_a_home_has_no_folder_of_the_user() {
        let on_the_disk = |path: &str| path.starts_with("/Users/u/");
        let folders = the_folders_of_a_mac(Some("/Users/u"), Some("/Users/u/.local/share"), None, on_the_disk);
        assert_eq!(folders.app_data.as_deref(), Some("/Users/u/.local/share"));
        assert_eq!(folders.temp, None);
        let folders = the_folders_of_a_mac(None, None, None, on_the_disk);
        assert_eq!(folders.app_data, None);
        assert_eq!(folders.desktop, None);
    }

    /// The folders of the XDG desktop keep the shape they had: the data and
    /// the configuration of the user, and the common ones of the machine.
    #[test]
    fn the_folders_of_the_xdg_desktop_are_the_ones_of_the_base_directories() {
        let on_the_disk = |path: &str| path.starts_with("/home/u/") || path == "/tmp";
        let folders = the_folders_of_the_xdg(
            Some("/home/u"),
            None,
            None,
            Some("/tmp".to_string()),
            on_the_disk,
        );
        assert_eq!(folders.app_data.as_deref(), Some("/home/u/.local/share"));
        assert_eq!(folders.start_menu.as_deref(), Some("/home/u/.local/share/applications"));
        assert_eq!(folders.startup.as_deref(), Some("/home/u/.config/autostart"));
        assert_eq!(folders.my_documents.as_deref(), Some("/home/u/Documents"));
        // `/usr/share` is not on the disk of the test.
        assert_eq!(folders.app_data_common, None);
        assert_eq!(folders.temp.as_deref(), Some("/tmp"));
    }

    /// The file of the user directories is written with the home of the
    /// user in it, and the home is put in it.
    #[test]
    fn a_folder_of_the_user_carries_the_home() {
        let text =
            "# This file is written by xdg-user-dir-update\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\n";
        assert_eq!(
            the_user_dir(text, Some("/home/<user>"), "XDG_DESKTOP_DIR").as_deref(),
            Some("/home/<user>/Desktop")
        );
    }

    /// A key that the file does not carry is not a folder.
    #[test]
    fn a_key_that_is_not_there_is_not_a_folder() {
        let text = "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n";
        assert_eq!(
            the_user_dir(text, Some("/home/<user>"), "XDG_DOCUMENTS_DIR"),
            None
        );
    }

    #[test]
    fn normalize_temp_folder_strips_trailing_slashes_except_root() {
        assert_eq!(super::normalize_temp_folder("/tmp/".to_string()), "/tmp");
        assert_eq!(
            super::normalize_temp_folder("/var/tmp///".to_string()),
            "/var/tmp"
        );
        assert_eq!(super::normalize_temp_folder("/".to_string()), "/");
    }
}
