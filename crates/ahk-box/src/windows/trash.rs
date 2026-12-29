//! The tray of the machine and the trash of it.
//!
//! The tray is the icon that the machine shows in the corner of the
//! screen: the shell of it draws it (`Shell_NotifyIconW`), and the
//! window of the script is the one that owns it.
//!
//! The trash of a Windows machine is the place where the files that are
//! removed go: the shell moves them there (`SHFileOperationW`), and the
//! empty of it is the shell too.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::SHFileOperationW as the_operation_of_the_shell;
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_MODIFY, NOTIFYICONDATAW,
    SHFILEOPSTRUCTW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

use super::sys::Wide;

/// The icon of the tray of the machine.
///
/// The icon is the one of the script: the machine has no icon of its
/// own for the tray of a script, and the one of the program of it is
/// the one that the tray shows.
///
/// The window is the window of the script: the shell keeps the icon
/// while the window that owns it lives, and the `NIM_DELETE` of the end
/// of the run points at the same window and at the same number. The
/// message of the mouse is the one that the procedure of the window of
/// the script knows, so that the right button opens the menu of it.
pub fn set_the_icon(window: HWND, name: &str, tip: &str) -> Result<(), String> {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = THE_TRAY_MESSAGE;
    data.hIcon = the_icon_of_the_program(name);
    the_tip_goes_into(&mut data, tip);
    let sent = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0
        || unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0;
    if !data.hIcon.is_null() {
        unsafe { DestroyIcon(data.hIcon) };
    }
    if !sent {
        return Err("the machine did not take the icon of the tray.".to_string());
    }
    Ok(())
}

/// The tip of the icon goes into the structure of the shell.
///
/// The field of the shell that carries the tip has room for a hundred
/// and twenty letters, and the text that is longer is cut.
fn the_tip_goes_into(data: &mut NOTIFYICONDATAW, tip: &str) {
    data.szTip = [0u16; 128];
    let tip = Wide::of(tip);
    for (index, letter) in tip.letters().iter().enumerate().take(127) {
        data.szTip[index] = *letter;
    }
}

/// The notification of the machine, in the balloon of the tray.
pub fn notify(window: HWND, title: &str, text: &str) -> Result<(), String> {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = 0x1; // NIIF_INFO
    let title = Wide::of(title);
    let text = Wide::of(text);
    // `NOTIFYICONDATAW` is `#[repr(C, packed(1))]` on 32-bit x86; keep the bound constant (`[u16; 64]`).
    for (index, letter) in title.letters().iter().enumerate().take(63) {
        data.szInfoTitle[index] = *letter;
    }
    for (index, letter) in text.letters().iter().enumerate().take(255) {
        data.szInfo[index] = *letter;
    }
    if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
        let _ = set_the_icon(window, "", "");
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
            return Err("the machine did not show the notification.".to_string());
        }
    }
    Ok(())
}

/// The icon of the program of the script, and nothing when the program
/// has none.
///
/// The icon of a program is taken out of it by the shell:
/// `ExtractIconExW` is the reader of the icons of a file.
fn the_icon_of_the_program(name: &str) -> HICON {
    let path = Wide::of(name);
    let mut large: HICON = std::ptr::null_mut();
    let mut small: HICON = std::ptr::null_mut();
    unsafe {
        ExtractIconExW(path.as_ptr(), 0, &mut large, &mut small, 1);
    }
    if large.is_null() {
        small
    } else {
        if !small.is_null() {
            unsafe { DestroyIcon(small) };
        }
        large
    }
}

/// The small icon and the big icon of a file of the machine, at a number.
///
/// The reader is `ExtractIconExW`, which reads both sizes of an icon of a
/// program or of a file of icons in one call. The `number` is the place of
/// the icon in the file: the first one is the number one, while the machine
/// counts the places from zero.
pub fn the_icons_of_a_file(path: &str, number: i64) -> (HICON, HICON) {
    let wide = Wide::of(path);
    let mut large: HICON = std::ptr::null_mut();
    let mut small: HICON = std::ptr::null_mut();
    let index = (number - 1).max(0) as i32;
    unsafe {
        ExtractIconExW(wide.as_ptr(), index, &mut large, &mut small, 1);
    }
    (small, large)
}

/// The path of the file of a module of the machine (`shell32.dll` and its
/// kind): the name the reader of the icons resolves through the search
/// order of the machine. The module is asked of the `LoadLibraryExW` with
/// the flags of a file of data, so nothing of it runs, and the path comes
/// from the `GetModuleFileNameW` of it -- the path the loader records,
/// which is the one `A_IconFile` carries after `Menu, Tray, Icon,
/// shell32.dll, 4` (measured on AutoHotkey v1.1.37.02: it answers
/// `C:\WINDOWS\System32\SHELL32.dll`).
pub fn the_path_of_a_module(name: &str) -> Result<String, String> {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    const LOAD_LIBRARY_AS_DATAFILE: u32 = 0x2;
    const LOAD_LIBRARY_AS_IMAGE_RESOURCE: u32 = 0x20;
    let wide = Wide::of(name);
    let mut buffer = [0u16; 32768];
    unsafe {
        let mut module = super::dyn_api::load_library_ex_w(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
        );
        if module.is_null() {
            module = super::dyn_api::load_library_ex_w(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_AS_DATAFILE,
            );
        }
        if module.is_null() {
            return Err(format!("the module of the machine is not there: {name}"));
        }
        let length = GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32);
        FreeLibrary(module);
        if length == 0 {
            return Err(format!("the machine did not name the file of the module: {name}"));
        }
        let end = buffer
            .iter()
            .position(|letter| *letter == 0)
            .unwrap_or(buffer.len());
        Ok(String::from_utf16_lossy(&buffer[..end]))
    }
}

/// The icon of a file of the machine is read, and the answer is whether
/// the file has one.
///
/// The reader is `ExtractIconExW`, which reads the icons of a program and
/// the ones of a file of icons. The `number` is the place of the icon in
/// the file: the first one is the number one.
pub fn the_icon_of_the_file_is_read(path: &str, number: i64) -> Result<(), String> {
    let (small, large) = the_icons_of_a_file(path, number);
    let has_icon = !large.is_null() || !small.is_null();
    if !small.is_null() {
        unsafe { DestroyIcon(small) };
    }
    if !large.is_null() {
        unsafe { DestroyIcon(large) };
    }
    if !has_icon {
        return Err(format!("the file has no icon: {path}"));
    }
    Ok(())
}

/// A file of the machine goes to the trash of it.
///
/// The shell of the machine moves the file: the flags ask it to let the
/// file be undone, and to not ask anything to the user.
pub fn recycle(path: &str) -> Result<(), String> {
    // `SHFileOperationW` requires an absolute path to honor `FOF_ALLOWUNDO`.
    let abs = if std::path::Path::new(path).is_absolute() {
        std::path::PathBuf::from(path)
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| std::path::PathBuf::from(path))
    };
    let abs_str = abs.to_string_lossy();
    let mut operation: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    operation.hwnd = std::ptr::null_mut();
    operation.wFunc = FO_DELETE;
    operation.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16;
    // Double-NUL terminated path list as required by `SHFileOperationW`.
    let name: Vec<u16> = abs_str.encode_utf16().chain([0, 0]).collect();
    operation.pFrom = name.as_ptr();
    let answer = unsafe { the_operation_of_the_shell(&mut operation) };
    if answer != 0 || operation.fAnyOperationsAborted != 0 {
        return Err(format!(
            "the machine did not move the file to the trash: {answer}."
        ));
    }
    Ok(())
}

/// The trash of the machine is emptied.
///
/// The shell of the machine empties it: `SHEmptyRecycleBinW` is the
/// reader of it, and it is of Windows 2000. Silent flags (`0x07`) prevent
/// confirmation dialogs and sound during headless/scripted execution.
pub fn empty_the_trash(drive: Option<&str>) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::SHEmptyRecycleBinW;
    const SHERB_NOCONFIRMATION: u32 = 0x0000_0001;
    const SHERB_NOPROGRESSUI: u32 = 0x0000_0002;
    const SHERB_NOSOUND: u32 = 0x0000_0004;

    let root_wide: Option<Wide> = drive.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let normalized = if trimmed.len() == 1 && trimmed.as_bytes()[0].is_ascii_alphabetic() {
            format!("{trimmed}:\\")
        } else if trimmed.len() == 2 && trimmed.ends_with(':') {
            format!("{trimmed}\\")
        } else {
            trimmed.to_string()
        };
        Some(Wide::of(&normalized))
    });
    let root_ptr = root_wide
        .as_ref()
        .map_or(std::ptr::null(), |wide| wide.as_ptr());
    let answer = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            root_ptr,
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    if answer != 0 {
        return Err(super::sys::the_message_of(answer as u32));
    }
    Ok(())
}

/// The message the tray sends to the window of the script when the mouse
/// touches the icon of it. It is apart from the messages of the hotkeys.
pub const THE_TRAY_MESSAGE: u32 = 0x0400 + 3;

/// The persistent icon of the script in the tray of the session.
///
/// The icon is the one of the program of the script, and the window of
/// the script is the one that receives the mouse of it. The `icon` is the
/// file that the script gave, and the icon of the program of the script
/// is the one of the tray when the script gave none.
pub(crate) fn show_the_tray(
    window: HWND,
    tip: &str,
    icon: Option<&str>,
) -> Result<(), String> {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = THE_TRAY_MESSAGE;
    let (owned_icon, handle) = match icon {
        Some(icon) => (true, the_icon_of_the_program(icon)),
        None => (false, the_icon_of_the_script()),
    };
    data.hIcon = handle;
    the_tip_goes_into(&mut data, tip);
    let sent = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0
        || unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } != 0;
    if owned_icon && !data.hIcon.is_null() {
        unsafe { DestroyIcon(data.hIcon) };
    }
    if !sent {
        return Err("the machine did not take the icon of the tray.".to_string());
    }
    Ok(())
}

/// Choice returned by the default right-click tray popup menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrayMenuChoice {
    None,
    Open,
    WindowSpy,
    Pause,
    Suspend,
    Reload,
    Edit,
    Exit,
}

/// The identifiers of the items of the default tray menu, the ones of the
/// reference (`ID_TRAY_*`).
const ID_TRAY_OPEN: usize = 65300;
const ID_TRAY_WINDOWSPY: usize = 65302;
const ID_TRAY_PAUSE: usize = 65303;
const ID_TRAY_SUSPEND: usize = 65304;
const ID_TRAY_RELOAD: usize = 65305;
const ID_TRAY_EDIT: usize = 65306;
const ID_TRAY_EXIT: usize = 65307;

/// The default tray menu of the script, the way the reference builds it:
/// Open, Window Spy, Pause, Suspend, Reload, Edit, Exit.
pub(crate) fn the_default_tray_menu_is_built() -> windows_sys::Win32::UI::WindowsAndMessaging::HMENU {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, MF_SEPARATOR, MF_STRING,
    };
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return menu;
        }
        let add = |id: usize, text: &str| {
            let wide = Wide::of(text);
            AppendMenuW(menu, MF_STRING, id, wide.as_ptr());
        };
        add(ID_TRAY_OPEN, "&Open");
        add(ID_TRAY_WINDOWSPY, "&Window Spy");
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        add(ID_TRAY_PAUSE, "&Pause Script");
        add(ID_TRAY_SUSPEND, "&Suspend Hotkeys");
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        add(ID_TRAY_RELOAD, "&Reload Script");
        add(ID_TRAY_EDIT, "&Edit Script");
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        add(ID_TRAY_EXIT, "E&xit");
        menu
    }
}

/// The menu of the tray of the script: right-click shows the default menu
/// of the reference and answers the item that was chosen.
pub(crate) fn the_tray_menu(window: HWND) -> TrayMenuChoice {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
    };
    unsafe {
        let menu = the_default_tray_menu_is_built();
        if menu.is_null() {
            return TrayMenuChoice::None;
        }
        let mut point = std::mem::zeroed();
        GetCursorPos(&mut point);
        // The menu of the tray needs the window in front, the way the
        // shell asks for it.
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            window,
            std::ptr::null_mut(),
        );
        // The shell asks for a message after the menu: without it the
        // thread keeps the menu half-open and the click on an item is slow
        // to arrive. A null message drains the queue and lets the menu
        // go, the way the tray of the original AutoHotkey does.
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        match chosen as usize {
            ID_TRAY_OPEN => TrayMenuChoice::Open,
            ID_TRAY_WINDOWSPY => TrayMenuChoice::WindowSpy,
            ID_TRAY_PAUSE => TrayMenuChoice::Pause,
            ID_TRAY_SUSPEND => TrayMenuChoice::Suspend,
            ID_TRAY_RELOAD => TrayMenuChoice::Reload,
            ID_TRAY_EDIT => TrayMenuChoice::Edit,
            ID_TRAY_EXIT => TrayMenuChoice::Exit,
            _ => TrayMenuChoice::None,
        }
    }
}

/// The icon of the tray of the script is taken away.
pub(crate) fn remove_the_tray(window: HWND) {
    use windows_sys::Win32::UI::Shell::NIM_DELETE;
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = 1;
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

/// The icon of the program of the script. The reader of the icons of a
/// file is `ExtractIconExW`, already asked of the floor of the XP; the
/// program without an icon carries none, and the item of the tray still
/// answers.
fn the_icon_of_the_script() -> HICON {
    let (_, large) = the_icons_of_the_program();
    large
}

/// The small icon and the big icon of the program of the script.
///
/// The v1: the window of the script carries the icon of the program that
/// runs it -- the small one in the title bar and the big one in the
/// list of the windows. The icon of the tray is another thing: it does
/// not change the icon of the window.
///
/// Measured on the binary of the v1.1.37.02: the window of
/// the script of the v1 has an icon, and the `Menu, Tray, Icon` does not
/// change it.
///
/// The icons are read once and kept: the windows of the script share
/// them, and the machine does not copy them.
pub fn the_icons_of_the_program() -> (HICON, HICON) {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    // The handles are kept as numbers: a raw pointer is not shared
    // between the threads of the machine without a lock, and the icons
    // are the same for the whole of the program.
    static THE_ICONS: OnceLock<(usize, usize)> = OnceLock::new();
    let (small, large) = *THE_ICONS.get_or_init(|| {
        let mut path = [0u16; 512];
        let len = unsafe { GetModuleFileNameW(std::ptr::null_mut(), path.as_mut_ptr(), 512) };
        if len == 0 {
            return (0usize, 0usize);
        }
        let mut large: HICON = std::ptr::null_mut();
        let mut small: HICON = std::ptr::null_mut();
        unsafe {
            ExtractIconExW(path.as_ptr(), 0, &mut large, &mut small, 1);
        }
        (small as usize, large as usize)
    });
    (
        small as HICON,
        large as HICON,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default tray menu carries the items of the reference, in order.
    #[test]
    fn the_default_tray_menu_has_the_items_of_the_reference() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DestroyMenu, GetMenuItemCount, GetMenuStringW, MF_BYPOSITION,
        };
        unsafe {
            let menu = the_default_tray_menu_is_built();
            assert!(!menu.is_null());
            let count = GetMenuItemCount(menu);
            let mut labels = Vec::new();
            for i in 0..count {
                let mut buf = [0u16; 256];
                let n = GetMenuStringW(menu, i as u32, buf.as_mut_ptr(), 256, MF_BYPOSITION);
                if n > 0 {
                    labels.push(String::from_utf16_lossy(&buf[..n as usize]));
                }
            }
            DestroyMenu(menu);
            assert_eq!(
                labels,
                vec![
                    "&Open",
                    "&Window Spy",
                    "&Pause Script",
                    "&Suspend Hotkeys",
                    "&Reload Script",
                    "&Edit Script",
                    "E&xit",
                ]
            );
        }
    }
}
