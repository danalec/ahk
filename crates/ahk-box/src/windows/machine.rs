//! The machine, the session and the user, on Windows.
//!
//! The runtime does no I/O of its own: the names of the machine -- the
//! user, the computer, the shell, the folders, the version of the
//! operating system, the language, the rights of the script, the registry
//! and the idle times -- are asked of the desktop, and the Windows
//! machine is the desktop.
//!
//! The answers are read where Windows keeps them: the account of the
//! user, the name of the computer, the known folders of the shell, the
//! registry of `advapi32`, and the drives of the kernel.
//!
//! The failure of a call is the text of the system, with the number of
//! the failure in front of it -- "(2) The system cannot find the file
//! specified." is what the machine says when the key of the registry is
//! not there.

use ahk::desktop::{Drive, DriveSpace, Folders, Idle};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, FILETIME, GENERIC_READ, GENERIC_WRITE,
    GetLastError, HANDLE, INVALID_HANDLE_VALUE, SetLastError, SYSTEMTIME,
};
use windows_sys::Win32::Globalization::{
    GetLocaleInfoW, GetSystemDefaultUILanguage, LOCALE_SNAME, LOCALE_USER_DEFAULT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDrives, GetTempPathW, GetVolumeInformationW, OPEN_EXISTING, SetVolumeLabelW,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Diagnostics::Debug::{
    FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS, FormatMessageW, OutputDebugStringW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_CONFIG, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    HKEY_USERS, KEY_READ, KEY_WRITE, REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_QWORD,
    REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegEnumKeyExW,
    RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::SystemInformation::{
    GetTickCount, GetWindowsDirectoryW, OSVERSIONINFOW,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenProcessToken,
};
use windows_sys::Win32::System::WindowsProgramming::{GetComputerNameW, GetUserNameW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_CommonStartup, FOLDERID_Documents, FOLDERID_ProgramData,
    FOLDERID_ProgramFiles, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData,
    FOLDERID_StartMenu, FOLDERID_Startup,
};

use super::sys::{Wide, the_last_error, the_message_of};

// The version of the machine, as the kernel of it says it.
//
// `RtlGetVersion` is the function of `ntdll` that the shim of the
// manifest does not touch: `GetVersionExW` answers the version of
// Windows 6.2 to a program that has no manifest, and this one answers
// the version of the machine.
#[link(name = "ntdll")]
unsafe extern "system" {
    // The status of the call is zero when it succeeded: `STATUS_SUCCESS`
    // is the zero of the status of the kernel.
    fn RtlGetVersion(version: *mut OSVERSIONINFOW) -> i32;
}

/// The name of the user that launched the session.
///
/// The account of the user is the one that the token of the process
/// carries: `GetUserNameW` is of Windows 2000.
pub fn user_name() -> Result<String, String> {
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    let length = unsafe { GetUserNameW(buffer.as_mut_ptr(), &mut length) };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The name of the computer, as the network sees it.
///
/// `GetComputerNameW` is of Windows 2000, and the name it answers is the
/// name of the NetBIOS of the machine.
pub fn computer_name() -> Result<String, String> {
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    let length = unsafe { GetComputerNameW(buffer.as_mut_ptr(), &mut length) };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The program that runs a command of the session.
///
/// v2 calls it `A_ComSpec`, and the machine carries it in the
/// environment of the session: `cmd.exe` on a machine that has it, and
/// the command processor of the session otherwise.
pub fn shell() -> Result<String, String> {
    match std::env::var("COMSPEC") {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Ok("cmd.exe".to_string()),
    }
}

/// The path of the executable that is running the script.
///
/// It is what `A_AhkPath` answers. The path of the binary of the runner
/// is the path of the process, and the process reads it out of itself.
pub fn executable() -> Result<String, String> {
    let mut buffer = [0u16; 32768];
    let length = unsafe {
        GetModuleFileNameW(
            std::ptr::null_mut(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The folder of the temporary files of the user.
///
/// `GetTempPathW` is of Windows 2000, and it answers the folder where the
/// temporary files of the user are made.
fn the_temp_folder() -> Result<Option<String>, String> {
    let mut buffer = [0u16; 32768];
    let length = unsafe { GetTempPathW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(Some(String::from_utf16_lossy(&buffer[..end])))
}

/// The version of the operating system.
///
/// `GetVersionExW` is of Windows 2000, and it is shimmed by the manifest
/// of the program: a program that has no manifest is told the version of
/// Windows 6.2 whatever the machine runs. The tree reads the version of
/// the machine and not the version of the manifest, and the reader of it
/// is `RtlGetVersion` -- the function of `ntdll` that the shim does not
/// touch.
pub fn os_version() -> Result<String, String> {
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    let status = unsafe { RtlGetVersion(&mut info) };
    if status != 0 {
        return Err(format!(
            "the machine did not say the version of the system: {status}"
        ));
    }
    Ok(format!(
        "{}.{}.{}",
        info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
    ))
}

/// The language of the session.
///
/// `GetUserDefaultLocaleName` is of Windows Vista, and it answers the
/// name of the locale of the user -- "pt-BR" on the machine of the tree.
pub fn language() -> Result<String, String> {
    let mut buffer = [0u16; 85];
    let length = buffer.len() as i32;
    // `GetUserDefaultLocaleName` is of Windows Vista: the XP gives the name
    // of the language with the `GetLocaleInfoW`, which is of Windows 2000.
    let length = unsafe { GetLocaleInfoW(LOCALE_USER_DEFAULT, LOCALE_SNAME, buffer.as_mut_ptr(), length) };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The language identifier of the user interface of the system.
///
/// Read in the source of v1.1.37.02 (`script2.cpp`, `BIV_Language`): the
/// `A_Language` of the v1 is `GetSystemDefaultUILanguage()`, written with
/// four hexadecimal digits.
pub fn system_language_id() -> Result<u16, String> {
    Ok(unsafe { GetSystemDefaultUILanguage() })
}

/// Whether the script has the rights of an administrator.
///
/// The token of the process is the one that says it: `TokenElevation` is
/// of Windows Vista, and it answers the height of the token.
pub fn is_admin() -> Result<bool, String> {
    let mut token: HANDLE = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(the_last_error());
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let answer = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut core::ffi::c_void,
            size,
            &mut size,
        );
        CloseHandle(token);
        if answer == 0 {
            return Err(the_last_error());
        }
        Ok(elevation.TokenIsElevated != 0)
    }
}

/// The folder of the machine, and the reason when it is not there.
///
/// The known folders of the shell are of Windows Vista: `SHGetKnownFolderPath`
/// is the reader of them, and the memory of the answer is the memory of
/// the shell, which is freed with `CoTaskMemFree`.
fn the_folder_of(guid: &windows_sys::core::GUID) -> Result<Option<String>, String> {
    // The known folders of the shell are of Windows Vista, and the
    // function that reads them cannot be imported: the XP does not have
    // it. The name of it is asked of the machine, and the classic folder
    // of the XP is the answer.
    let Some(symbol) = super::sys::the_symbol_of("shell32.dll", "SHGetKnownFolderPath") else {
        return Ok(the_folder_of_the_xp(guid));
    };
    type Reader = unsafe extern "system" fn(
        *const windows_sys::core::GUID,
        u32,
        *mut core::ffi::c_void,
        *mut *mut u16,
    ) -> windows_sys::core::HRESULT;
    let reader: Reader = unsafe { std::mem::transmute(symbol) };
    let mut path: *mut u16 = std::ptr::null_mut();
    let answer = unsafe { reader(guid, 0, std::ptr::null_mut(), &mut path) };
    if answer < 0 {
        return Err(format!(
            "the folder of the machine is not there: {}",
            the_message_of(answer as u32)
        ));
    }
    let text = unsafe {
        let end = (0..)
            .find(|index| *path.add(*index) == 0)
            .unwrap_or_default();
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(path, end));
        windows_sys::Win32::System::Com::CoTaskMemFree(path.cast());
        text
    };
    Ok(Some(text))
}

/// The folder of a known folder, on a machine of Windows XP.
///
/// WHY: the known folders are of Windows Vista. The XP has the folders
/// of the classic age: the ones of the user, and the ones of everybody,
/// and the names of them are the names of the environment.
fn the_folder_of_the_xp(guid: &windows_sys::core::GUID) -> Option<String> {
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_CommonPrograms, FOLDERID_CommonStartMenu, FOLDERID_CommonStartup,
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_ProgramData, FOLDERID_Programs,
        FOLDERID_PublicDesktop, FOLDERID_RoamingAppData, FOLDERID_StartMenu, FOLDERID_Startup,
    };
    let variable = |name: &str| std::env::var(name).ok();
    let user = variable("USERPROFILE");
    let all = variable("ALLUSERSPROFILE");
    let app = variable("APPDATA");
    let same = |other: &windows_sys::core::GUID| {
        guid.data1 == other.data1
            && guid.data2 == other.data2
            && guid.data3 == other.data3
            && guid.data4 == other.data4
    };
    let folder = if same(&FOLDERID_RoamingAppData) {
        app?
    } else if same(&FOLDERID_ProgramData) {
        variable("PROGRAMDATA").or(all)?
    } else if same(&FOLDERID_Desktop) {
        format!("{}\\Desktop", user?)
    } else if same(&FOLDERID_PublicDesktop) {
        format!("{}\\Desktop", all?)
    } else if same(&FOLDERID_StartMenu) {
        format!("{}\\Microsoft\\Windows\\Start Menu", app?)
    } else if same(&FOLDERID_CommonStartMenu) {
        format!("{}\\Microsoft\\Windows\\Start Menu", all?)
    } else if same(&FOLDERID_Programs) {
        format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", app?)
    } else if same(&FOLDERID_CommonPrograms) {
        format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", all?)
    } else if same(&FOLDERID_Startup) {
        format!("{}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup", app?)
    } else if same(&FOLDERID_CommonStartup) {
        format!("{}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup", all?)
    } else if same(&FOLDERID_Documents) {
        format!("{}\\My Documents", user?)
    } else {
        return None;
    };
    Some(folder)
}

/// The folders of the user and of everybody.
///
/// The names of the v2 are the names of the known folders of the shell:
/// `A_AppData`, `A_Desktop`, `A_StartMenu`, `A_Programs`, `A_Startup`,
/// `A_MyDocuments` and `A_Temp`.
pub fn folders() -> Result<Folders, String> {
    Ok(Folders {
        app_data: the_folder_of(&FOLDERID_RoamingAppData)?,
        app_data_common: the_folder_of(&FOLDERID_ProgramData)?,
        desktop: the_folder_of(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop)?,
        desktop_common: the_folder_of(&FOLDERID_PublicDesktop)?,
        start_menu: the_folder_of(&FOLDERID_StartMenu)?,
        start_menu_common: the_folder_of(&windows_sys::Win32::UI::Shell::FOLDERID_CommonStartMenu)?,
        programs: the_folder_of(&FOLDERID_Programs)?,
        programs_common: the_folder_of(&FOLDERID_CommonPrograms)?,
        startup: the_folder_of(&FOLDERID_Startup)?,
        startup_common: the_folder_of(&FOLDERID_CommonStartup)?,
        my_documents: the_folder_of(&FOLDERID_Documents)?,
        temp: the_temp_folder()?,
    })
}

/// The folder of the Windows itself.
///
/// `GetWindowsDirectoryW` is of Windows 2000, and it answers the folder
/// where the system is installed.
pub fn windows_directory() -> Result<String, String> {
    let mut buffer = [0u16; 32768];
    let length = unsafe { GetWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if length == 0 {
        return Err(the_last_error());
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The folder of the programs of the machine.
///
/// It is the known folder of the shell: `FOLDERID_ProgramFiles` is of
/// Windows Vista.
pub fn program_files() -> Result<String, String> {
    the_folder_of(&FOLDERID_ProgramFiles)?
        .ok_or_else(|| "the folder of the programs is not there.".to_string())
}

/// The kind of a drive, in the word of the v2.
///
/// `GetDriveTypeW` is of Windows 2000, and the words of the machine are
/// the words of the v2: "Fixed", "Removable", "Network", "CDROM" and
/// "Unknown".
pub fn drive_type(path: &str) -> Result<Option<String>, String> {
    let root = the_root_of(path);
    let kind = unsafe { GetDriveTypeW(Wide::of(&root).as_ptr()) };
    Ok(Some(
        match kind {
            2 => "Removable",
            3 => "Fixed",
            4 => "Network",
            5 => "CDROM",
            6 => "RAMDisk",
            _ => "Unknown",
        }
        .to_string(),
    ))
}

/// The root of a drive: the letter of it and the separator.
fn the_root_of(path: &str) -> String {
    let path = path.trim();
    if path.len() >= 2 && path.as_bytes()[1] == b':' {
        return format!("{}\\", &path[..2]);
    }
    path.to_string()
}

/// The free space and the capacity of a drive.
///
/// `GetDiskFreeSpaceExW` is of Windows 2000, and it answers the space of
/// the drive for the caller of it.
pub fn drive_space(path: &str) -> Result<Option<DriveSpace>, String> {
    let root = the_root_of(path);
    let mut free = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let answer = unsafe {
        GetDiskFreeSpaceExW(
            Wide::of(&root).as_ptr(),
            &mut free,
            &mut total,
            &mut total_free,
        )
    };
    if answer == 0 {
        return Err(the_last_error());
    }
    let (filesystem, kind) = the_volume_of(&root);
    Ok(Some(DriveSpace {
        free: (free / (1024 * 1024)) as i64,
        capacity: (total / (1024 * 1024)) as i64,
        filesystem,
        kind,
    }))
}

/// The name of the format of a volume, and the kind of the drive.
fn the_volume_of(root: &str) -> (String, String) {
    let mut name = [0u16; 261];
    let mut serial = 0u32;
    let mut maximum = 0u32;
    let mut flags = 0u32;
    let mut filesystem = [0u16; 261];
    let answer = unsafe {
        GetVolumeInformationW(
            Wide::of(root).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            &mut serial,
            &mut maximum,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };
    let kind = match unsafe { GetDriveTypeW(Wide::of(root).as_ptr()) } {
        2 => "Removable",
        3 => "Fixed",
        4 => "Network",
        5 => "CDROM",
        6 => "RAMDisk",
        _ => "Unknown",
    };
    if answer == 0 {
        return (String::new(), kind.to_string());
    }
    let end = filesystem
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(filesystem.len());
    (
        String::from_utf16_lossy(&filesystem[..end]),
        kind.to_string(),
    )
}

/// The label of a volume.
pub fn drive_label(path: &str) -> Result<Option<String>, String> {
    let root = the_root_of(path);
    let mut name = [0u16; 261];
    let mut serial = 0u32;
    let mut maximum = 0u32;
    let mut flags = 0u32;
    let mut filesystem = [0u16; 261];
    let answer = unsafe {
        GetVolumeInformationW(
            Wide::of(&root).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            &mut serial,
            &mut maximum,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };
    if answer == 0 {
        return Err(the_last_error());
    }
    let end = name
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(name.len());
    Ok(Some(String::from_utf16_lossy(&name[..end])))
}

/// The label of a volume is written, or taken away when it is empty.
///
/// The machine answers with `SetVolumeLabelW` of the root of the drive.
/// The empty label is the null pointer of the text, the way the machine
/// takes a label away.
pub fn drive_set_label(path: &str, label: &str) -> Result<(), String> {
    let root = the_root_of(path);
    let wide = Wide::of(label);
    let answer = unsafe {
        SetVolumeLabelW(
            Wide::of(&root).as_ptr(),
            if label.is_empty() {
                std::ptr::null()
            } else {
                wide.as_ptr()
            },
        )
    };
    if answer == 0 {
        return Err(the_last_error());
    }
    Ok(())
}

/// The Windows device path (`\\.\X:`) for a drive specification.
fn volume_device_path(path: &str) -> Result<String, String> {
    let letter = path
        .chars()
        .find(|ch| ch.is_ascii_alphabetic())
        .ok_or_else(|| format!("the drive {path:?} has no drive letter."))?;
    Ok(format!("\\\\.\\{}:", letter.to_ascii_uppercase()))
}

/// Send a storage IOCTL (`IOCTL_STORAGE_*`) to a drive volume.
fn drive_ioctl(path: &str, code: u32, input: Option<&[u8]>) -> Result<(), String> {
    let device = volume_device_path(path)?;
    let wide = Wide::of(&device);
    let mut handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        // Read-only optical media may refuse GENERIC_WRITE; retry with GENERIC_READ.
        handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
    }
    if handle == INVALID_HANDLE_VALUE {
        return Err(the_last_error());
    }
    let (in_ptr, in_len) = match input {
        Some(bytes) => (bytes.as_ptr() as *const core::ffi::c_void, bytes.len() as u32),
        None => (std::ptr::null(), 0),
    };
    let mut returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            handle,
            code,
            in_ptr,
            in_len,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    let err = if ok == 0 { Some(the_last_error()) } else { None };
    unsafe {
        CloseHandle(handle);
    }
    match err {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

const IOCTL_STORAGE_MEDIA_REMOVAL: u32 = 0x002D_4804;
const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D_4808;
const IOCTL_STORAGE_LOAD_MEDIA: u32 = 0x002D_480C;

/// Eject removable/optical media from a drive (`IOCTL_STORAGE_EJECT_MEDIA`).
pub fn drive_eject(path: &str) -> Result<(), String> {
    drive_ioctl(path, IOCTL_STORAGE_EJECT_MEDIA, None)
}

/// Retract/load optical media into a drive (`IOCTL_STORAGE_LOAD_MEDIA`).
pub fn drive_retract(path: &str) -> Result<(), String> {
    drive_ioctl(path, IOCTL_STORAGE_LOAD_MEDIA, None)
}

/// Prevent media removal on a drive (`IOCTL_STORAGE_MEDIA_REMOVAL`, prevent=1).
pub fn drive_lock(path: &str) -> Result<(), String> {
    let prevent = [1u8];
    drive_ioctl(path, IOCTL_STORAGE_MEDIA_REMOVAL, Some(&prevent))
}

/// Allow media removal on a drive (`IOCTL_STORAGE_MEDIA_REMOVAL`, prevent=0).
pub fn drive_unlock(path: &str) -> Result<(), String> {
    let allow = [0u8];
    drive_ioctl(path, IOCTL_STORAGE_MEDIA_REMOVAL, Some(&allow))
}

/// The number that identifies a volume.
pub fn drive_serial(path: &str) -> Result<Option<String>, String> {
    let root = the_root_of(path);
    let mut name = [0u16; 261];
    let mut serial = 0u32;
    let mut maximum = 0u32;
    let mut flags = 0u32;
    let mut filesystem = [0u16; 261];
    let answer = unsafe {
        GetVolumeInformationW(
            Wide::of(&root).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            &mut serial,
            &mut maximum,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };
    if answer == 0 {
        return Err(the_last_error());
    }
    Ok(Some(serial.to_string()))
}

/// The drives of the machine.
///
/// `GetLogicalDrives` is of Windows 2000, and it answers the letters of
/// the drives that the machine has.
pub fn drive_list() -> Result<Vec<String>, String> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for index in 0..26u32 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = (b'A' + index as u8) as char;
        drives.push(format!("{letter}:"));
    }
    Ok(drives)
}

/// The state of a drive: "Ready" when the machine says it is ready.
pub fn drive_status(path: &str) -> Result<Option<String>, String> {
    let root = the_root_of(path);
    let mut name = [0u16; 261];
    let mut serial = 0u32;
    let mut maximum = 0u32;
    let mut flags = 0u32;
    let mut filesystem = [0u16; 261];
    let answer = unsafe {
        GetVolumeInformationW(
            Wide::of(&root).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            &mut serial,
            &mut maximum,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };
    if answer == 0 {
        let code = unsafe { GetLastError() };
        return match code {
            21 => Ok(Some("NotReady".to_string())), // ERROR_NOT_READY
            3 | 15 => Ok(None),                     // ERROR_PATH_NOT_FOUND / ERROR_INVALID_DRIVE
            _ => Err(the_message_of(code)),
        };
    }
    Ok(Some("Ready".to_string()))
}

/// The state of a drive of a disc.
pub fn drive_status_cd(path: &str) -> Result<Option<String>, String> {
    drive_status(path)
}

/// The drive of the machine, with everything that is known of it.
pub fn drive(path: &str) -> Result<Option<Drive>, String> {
    let root = the_root_of(path);
    let mut name = [0u16; 261];
    let mut serial = 0u32;
    let mut maximum = 0u32;
    let mut flags = 0u32;
    let mut filesystem = [0u16; 261];
    let answer = unsafe {
        GetVolumeInformationW(
            Wide::of(&root).as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            &mut serial,
            &mut maximum,
            &mut flags,
            filesystem.as_mut_ptr(),
            filesystem.len() as u32,
        )
    };
    if answer == 0 {
        return Err(the_last_error());
    }
    let end_of_name = name
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(name.len());
    let end_of_the_format = filesystem
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(filesystem.len());
    let mut free = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    unsafe {
        GetDiskFreeSpaceExW(
            Wide::of(&root).as_ptr(),
            &mut free,
            &mut total,
            &mut total_free,
        )
    };
    let kind = match unsafe { GetDriveTypeW(Wide::of(&root).as_ptr()) } {
        2 => "Removable",
        3 => "Fixed",
        4 => "Network",
        5 => "CDROM",
        6 => "RAMDisk",
        _ => "Unknown",
    };
    Ok(Some(Drive {
        drive_type: kind.to_string(),
        filesystem: String::from_utf16_lossy(&filesystem[..end_of_the_format]),
        label: String::from_utf16_lossy(&name[..end_of_name]),
        serial: serial as i64,
        free_megabytes: (free / (1024 * 1024)) as i64,
        capacity_megabytes: (total / (1024 * 1024)) as i64,
        status: "Ready".to_string(),
    }))
}

/// The idle times of the session, in milliseconds.
///
/// `GetLastInputInfo` is of Windows 2000, and it answers the moment of the
/// last input of the session.
pub fn idle_times() -> Result<Idle, String> {
    let mut info: LASTINPUTINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<LASTINPUTINFO>() as u32;
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return Err(the_last_error());
    }
    let now = unsafe { GetTickCount() };
    let any = u64::from(now.wrapping_sub(info.dwTime));
    Ok(Idle {
        any,
        physical: any,
        keyboard: any,
        mouse: any,
    })
}

/// The code of the last error of the machine.
///
/// It is the code that the `OSError` of the v2 carries when the script
/// does not name it.
pub fn last_error() -> Result<i64, String> {
    Ok(unsafe { GetLastError() } as i64)
}

/// The error of the machine is told.
///
/// It is the error that the script keeps, and the next native call of the
/// script sees it.
pub fn set_last_error(code: i64) -> Result<(), String> {
    unsafe { SetLastError(code as u32) };
    Ok(())
}

/// The text that the machine says about the code of an error.
///
/// The text of the system is what the `OSError` of the v2 carries with the
/// code: "(87) The parameter is incorrect.".
pub fn the_text_of_an_error(code: i64) -> Result<String, String> {
    let mut buffer = [0u16; 512];
    let read = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            std::ptr::null(),
            code as u32,
            0,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            std::ptr::null(),
        )
    };
    if read == 0 {
        return Ok(String::new());
    }
    let mut text = String::from_utf16_lossy(&buffer[..read as usize]);
    // The text of the system ends with the line break that the v2 takes
    // away.
    while text.ends_with('\r') || text.ends_with('\n') {
        text.pop();
    }
    Ok(text)
}

/// The text of the session, for the debugger of the machine.
///
/// `OutputDebugStringW` is of Windows 2000, and it writes the text where
/// the debugger of the machine reads it.
pub fn output_debug(text: &str) -> Result<(), String> {
    unsafe { OutputDebugStringW(Wide::of(text).as_ptr()) };
    Ok(())
}

/// The number of the thread that runs the script.
///
/// `GetCurrentThreadId` is of Windows 2000, and it answers the number of
/// the thread of the caller.
pub fn the_current_thread_id() -> Result<i64, String> {
    Ok(unsafe { GetCurrentThreadId() } as i64)
}

/// The number of the thread that started the process.
///
/// `GetCurrentThreadId` answers the number of the thread of the caller, so
/// the number is read once -- on the thread that made the desktop -- and
/// kept: a worker that asks later reads the number of the thread the
/// process started on, which is the `A_MainThreadID` of the fork.
static THE_MAIN_THREAD: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

pub fn the_main_thread_id() -> Result<i64, String> {
    Ok(*THE_MAIN_THREAD.get_or_init(|| unsafe { GetCurrentThreadId() } as i64))
}

/// The handle of the module of the executable that runs the script.
///
/// `GetModuleHandle(NULL)` is of Windows 2000, and it answers the base of
/// the image of the process: the `A_ModuleHandle` of the fork is its
/// `g_hInstance`, which is this handle when the script runs in the
/// executable.
pub fn the_handle_of_the_module() -> Result<i64, String> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    if module.is_null() {
        return Err("the machine cannot say the handle of its module".to_string());
    }
    Ok(module as i64)
}

/// The hive of a key of the registry, and the path under it.
///
/// The hive is **required**: measured on the binary of v2.0.19 `RegCreateKey("Software\\X")` is refused with "Parameter
/// #1 of RegCreateKey is invalid.".
fn the_hive_of(key: &str) -> Option<(HKEY, &str)> {
    let (hive, path) = key.split_once('\\')?;
    let hive = match hive.trim().to_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => HKEY_CURRENT_USER,
        "HKLM" | "HKEY_LOCAL_MACHINE" => HKEY_LOCAL_MACHINE,
        "HKU" | "HKEY_USERS" => HKEY_USERS,
        "HKCR" | "HKEY_CLASSES_ROOT" => HKEY_CLASSES_ROOT,
        "HKCC" | "HKEY_CURRENT_CONFIG" => HKEY_CURRENT_CONFIG,
        _ => return None,
    };
    Some((hive, path))
}

/// The key of the registry, opened for the reading.
fn the_key_to_read(key: &str) -> Result<HKEY, String> {
    the_key_opened(key, KEY_READ)
}

/// The key of the registry, opened for the writing.
///
/// Removing a value of a key needs the right to write in it: the key
/// that is opened for the reading only is not enough, and the machine
/// answers "(5) Access is denied.".
fn the_key_to_write(key: &str) -> Result<HKEY, String> {
    the_key_opened(key, KEY_WRITE)
}

/// The key of the registry, opened with the rights that are asked for.
fn the_key_opened(key: &str, rights: u32) -> Result<HKEY, String> {
    let Some((hive, path)) = the_hive_of(key) else {
        return Err("the key of the registry has no hive: the hive is required.".to_string());
    };
    let mut handle: HKEY = std::ptr::null_mut();
    let answer = unsafe { RegOpenKeyExW(hive, Wide::of(path).as_ptr(), 0, rights, &mut handle) };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    Ok(handle)
}

/// The value of a key of the registry, and the kind of it.
///
/// A value that is not there is `None`, and a key that is not there is
/// the failure of the machine: "(2) The system cannot find the file
/// specified." is what Windows says for a key that is not there.
pub fn registry_value(key: &str, name: &str) -> Result<Option<(String, String)>, String> {
    let handle = the_key_to_read(key)?;
    let mut kind = 0u32;
    let mut size = 0u32;
    let answer = unsafe {
        RegQueryValueExW(
            handle,
            Wide::of(name).as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if answer == ERROR_FILE_NOT_FOUND {
        unsafe { RegCloseKey(handle) };
        return Ok(None);
    }
    if answer != 0 {
        unsafe { RegCloseKey(handle) };
        return Err(the_message_of(answer as u32));
    }
    let mut data = vec![0u8; size as usize];
    let answer = unsafe {
        RegQueryValueExW(
            handle,
            Wide::of(name).as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            data.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(handle) };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    Ok(Some(the_value_of(kind, &data)))
}

/// The items of a key of the registry, for the `Loop, Reg` of the v1.
///
/// Measured on the binary of v1.1.37.02: the values of the key come
/// first, then the subkeys, and each subkey is followed by its own items
/// when the mode asks for the recursion. The mode that is not there is
/// the "V": the values alone.
pub fn registry_enumerate(
    key: &str,
    mode: &str,
    quiet: bool,
) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
    let mode = mode.trim();
    let mode = if mode.is_empty() { "V" } else { mode };
    let upper = mode.to_ascii_uppercase();
    let with_keys = upper.contains('K');
    let with_values = upper.contains('V');
    let recurse = upper.contains('R');
    let root = the_root_name_of(key);
    if root.is_empty() {
        if quiet {
            return Ok(Vec::new());
        }
        return Err("Parameter #1 invalid.".to_string());
    }
    let mut out = Vec::new();
    the_key_is_enumerated(key, &root, with_keys, with_values, recurse, &mut out)?;
    Ok(out)
}

/// The root of a key, spelled whole the way the v1 writes it.
fn the_root_name_of(key: &str) -> String {
    let hive = key.split('\\').next().unwrap_or("").trim().to_uppercase();
    match hive.as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => "HKEY_CURRENT_USER",
        "HKLM" | "HKEY_LOCAL_MACHINE" => "HKEY_LOCAL_MACHINE",
        "HKU" | "HKEY_USERS" => "HKEY_USERS",
        "HKCR" | "HKEY_CLASSES_ROOT" => "HKEY_CLASSES_ROOT",
        "HKCC" | "HKEY_CURRENT_CONFIG" => "HKEY_CURRENT_CONFIG",
        _ => "",
    }
    .to_string()
}

/// The items of one key, and the items of its subkeys when the recursion
/// is asked for.
fn the_key_is_enumerated(
    key: &str,
    root: &str,
    with_keys: bool,
    with_values: bool,
    recurse: bool,
    out: &mut Vec<ahk::desktop::TheRegEntry>,
) -> Result<(), String> {
    use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
    use windows_sys::Win32::System::Time::FileTimeToSystemTime;
    // Measured on v1.1.37.02, v2.0.33, v2.1-alpha.40, and h-v2: when the root
    // hive is valid but `RegOpenKeyExW` fails (e.g. key does not exist),
    // `Loop Reg` silently yields 0 iterations rather than throwing.
    let Ok(handle) = the_key_to_read(key) else {
        return Ok(());
    };
    let subkey = key
        .split_once('\\')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_default();
    struct KeyGuard(HKEY);
    impl Drop for KeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { RegCloseKey(self.0) };
            }
        }
    }
    let _handle_guard = KeyGuard(handle);
    if with_values {
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 16384];
            let mut len = name.len() as u32;
            let mut kind = 0u32;
            let answer = unsafe {
                RegEnumValueW(
                    handle,
                    index,
                    name.as_mut_ptr(),
                    &mut len,
                    std::ptr::null_mut(),
                    &mut kind,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if answer == ERROR_NO_MORE_ITEMS {
                break;
            }
            if answer != 0 {
                return Err(the_message_of(answer as u32));
            }
            out.push(ahk::desktop::TheRegEntry {
                name: String::from_utf16_lossy(&name[..len as usize]),
                kind: the_kind_name(kind),
                root: root.to_string(),
                subkey: subkey.clone(),
                modified: String::new(),
            });
            index += 1;
        }
    }
    if with_keys || recurse {
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 16384];
            let mut len = name.len() as u32;
            let mut written: FILETIME = unsafe { std::mem::zeroed() };
            let answer = unsafe {
                RegEnumKeyExW(
                    handle,
                    index,
                    name.as_mut_ptr(),
                    &mut len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut written,
                )
            };
            if answer == ERROR_NO_MORE_ITEMS {
                break;
            }
            if answer != 0 {
                return Err(the_message_of(answer as u32));
            }
            let child = String::from_utf16_lossy(&name[..len as usize]);
            if with_keys {
                let mut local: FILETIME = unsafe { std::mem::zeroed() };
                let mut system: SYSTEMTIME = unsafe { std::mem::zeroed() };
                let modified = unsafe {
                    if FileTimeToLocalFileTime(&written, &mut local) != 0
                        && FileTimeToSystemTime(&local, &mut system) != 0
                    {
                        format!(
                            "{:04}{:02}{:02}{:02}{:02}{:02}",
                            system.wYear,
                            system.wMonth,
                            system.wDay,
                            system.wHour,
                            system.wMinute,
                            system.wSecond
                        )
                    } else {
                        String::new()
                    }
                };
                out.push(ahk::desktop::TheRegEntry {
                    name: child.clone(),
                    kind: "KEY".to_string(),
                    root: root.to_string(),
                    subkey: subkey.clone(),
                    modified,
                });
            }
            index += 1;
            if recurse {
                let full = format!("{}\\{}", key, child);
                the_key_is_enumerated(&full, root, with_keys, with_values, recurse, out)?;
            }
        }
    }
    Ok(())
}

/// The name of the kind of a value, as the v1 writes it.
fn the_kind_name(kind: u32) -> String {
    match kind {
        REG_SZ => "REG_SZ",
        REG_EXPAND_SZ => "REG_EXPAND_SZ",
        REG_MULTI_SZ => "REG_MULTI_SZ",
        REG_DWORD => "REG_DWORD",
        REG_QWORD => "REG_QWORD",
        REG_BINARY => "REG_BINARY",
        _ => "REG_NONE",
    }
    .to_string()
}

/// The kind of a value and the text of it, as the v2 names them.
fn the_value_of(kind: u32, data: &[u8]) -> (String, String) {
    match kind {
        REG_DWORD => {
            let number = if data.len() >= 4 {
                u32::from_le_bytes([data[0], data[1], data[2], data[3]])
            } else {
                0
            };
            ("REG_DWORD".to_string(), number.to_string())
        }
        REG_QWORD => {
            let number = if data.len() >= 8 {
                u64::from_le_bytes([
                    data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
                ])
            } else {
                0
            };
            ("REG_QWORD".to_string(), number.to_string())
        }
        REG_BINARY => {
            let text = data
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<String>>()
                .join("");
            ("REG_BINARY".to_string(), text)
        }
        REG_MULTI_SZ => {
            // Measured on AutoHotkey v2.0.33 and v1.1.37.02: REG_MULTI_SZ stores
            // NUL-separated UTF-16 strings terminated by an empty string (double-NUL),
            // and `RegRead` returns each string followed by `\n` (empty value -> `""`).
            let letters: Vec<u16> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let mut text = String::new();
            for chunk in letters.split(|&ch| ch == 0) {
                if chunk.is_empty() {
                    break;
                }
                text.push_str(&String::from_utf16_lossy(chunk));
                text.push('\n');
            }
            ("REG_MULTI_SZ".to_string(), text)
        }
        _ => {
            // The text of a value is wide, and the machine gives the
            // bytes of it: the letters are the pairs of them.
            let letters: Vec<u16> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            let text = String::from_utf16_lossy(&letters);
            let text = text.trim_end_matches('\0').to_string();
            let kind = if kind == REG_EXPAND_SZ {
                "REG_EXPAND_SZ"
            } else {
                "REG_SZ"
            };
            (kind.to_string(), text)
        }
    }
}

/// The kind of a value, as the machine knows it.
fn the_kind_of(kind: &str) -> u32 {
    match kind.trim().to_uppercase().as_str() {
        "REG_EXPAND_SZ" => REG_EXPAND_SZ,
        "REG_MULTI_SZ" => REG_MULTI_SZ,
        "REG_DWORD" => REG_DWORD,
        "REG_QWORD" => REG_QWORD,
        "REG_BINARY" => REG_BINARY,
        _ => REG_SZ,
    }
}

/// Writes a value in a key of the registry.
///
/// The key is made when it is not there, with its ancestors: the
/// documentation of the v2 says so and the binary does it.
pub fn registry_write(key: &str, name: &str, kind: &str, value: &str) -> Result<(), String> {
    let Some((hive, path)) = the_hive_of(key) else {
        return Err("the key of the registry has no hive: the hive is required.".to_string());
    };
    let mut handle: HKEY = std::ptr::null_mut();
    let answer = unsafe {
        RegCreateKeyExW(
            hive,
            Wide::of(path).as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_WRITE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    let kind = the_kind_of(kind);
    let data: Vec<u8> = if kind == REG_DWORD {
        let number = value.trim().parse::<u32>().unwrap_or(0);
        number.to_le_bytes().to_vec()
    } else if kind == REG_QWORD {
        let number = value.trim().parse::<u64>().unwrap_or(0);
        number.to_le_bytes().to_vec()
    } else if kind == REG_BINARY {
        let text = value.trim();
        let mut data = Vec::with_capacity(text.len() / 2);
        let bytes = text.as_bytes();
        let mut index = 0;
        while index + 1 < bytes.len() {
            let Ok(pair) = core::str::from_utf8(&bytes[index..index + 2]) else {
                break;
            };
            match u8::from_str_radix(pair, 16) {
                Ok(byte) => data.push(byte),
                Err(_) => break,
            }
            index += 2;
        }
        data
    } else if kind == REG_MULTI_SZ {
        // Measured on AutoHotkey v2.0.33 and v1.1.37.02: each `\n`-delimited
        // line is NUL-terminated in UTF-16LE, followed by a final NUL terminator
        // (an empty string writes double-NUL).
        let mut data: Vec<u8> = Vec::new();
        if value.is_empty() {
            data.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let trimmed = value.strip_suffix('\n').unwrap_or(value);
            for part in trimmed.split('\n') {
                data.extend(part.encode_utf16().flat_map(|ch| ch.to_le_bytes()));
                data.extend_from_slice(&[0, 0]);
            }
            data.extend_from_slice(&[0, 0]);
        }
        data
    } else {
        let mut data: Vec<u8> = value
            .encode_utf16()
            .flat_map(|letter| letter.to_le_bytes())
            .collect();
        data.extend_from_slice(&[0, 0]);
        data
    };
    let answer = unsafe {
        RegSetValueExW(
            handle,
            Wide::of(name).as_ptr(),
            0,
            kind,
            data.as_ptr(),
            data.len() as u32,
        )
    };
    unsafe { RegCloseKey(handle) };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    Ok(())
}

/// Removes a value of a key of the registry.
pub fn registry_delete(key: &str, name: &str) -> Result<(), String> {
    let handle = the_key_to_write(key)?;
    let answer = unsafe { RegDeleteValueW(handle, Wide::of(name).as_ptr()) };
    unsafe { RegCloseKey(handle) };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    Ok(())
}

fn delete_key_recursive(parent: HKEY, subkey: &str) -> u32 {
    let subkey_w = Wide::of(subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    let open = unsafe {
        RegOpenKeyExW(
            parent,
            subkey_w.as_ptr(),
            0,
            KEY_READ | KEY_WRITE,
            &mut handle,
        )
    };
    if open != 0 {
        return open as u32;
    }
    loop {
        let mut name_buf = [0u16; 260];
        let mut name_len = name_buf.len() as u32;
        let enum_res = unsafe {
            RegEnumKeyExW(
                handle,
                0,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if enum_res != 0 {
            break;
        }
        let child = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let child_res = delete_key_recursive(handle, &child);
        if child_res != 0 {
            unsafe { RegCloseKey(handle) };
            return child_res;
        }
    }
    unsafe { RegCloseKey(handle) };
    unsafe { RegDeleteKeyW(parent, subkey_w.as_ptr()) as u32 }
}

/// Removes a key of the registry and its subkeys recursively (XP-compatible).
pub fn registry_delete_key(key: &str) -> Result<(), String> {
    let Some((hive, path)) = the_hive_of(key) else {
        return Err("the key of the registry has no hive: the hive is required.".to_string());
    };
    let answer = delete_key_recursive(hive, path);
    if answer != 0 {
        return Err(the_message_of(answer));
    }
    Ok(())
}

/// Makes a key of the registry, with its ancestors.
pub fn registry_create_key(key: &str) -> Result<(), String> {
    let Some((hive, path)) = the_hive_of(key) else {
        return Err("the key of the registry has no hive: the hive is required.".to_string());
    };
    let mut handle: HKEY = std::ptr::null_mut();
    let answer = unsafe {
        RegCreateKeyExW(
            hive,
            Wide::of(path).as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_WRITE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    if answer != 0 {
        return Err(the_message_of(answer as u32));
    }
    unsafe { RegCloseKey(handle) };
    Ok(())
}

/// Log off, shut down, reboot, or power off Windows via `user32!ExitWindowsEx`
/// (acquiring `SeShutdownPrivilege` via `LookupPrivilegeValueW` +
/// `AdjustTokenPrivileges` when shutdown/reboot/poweroff bits are requested).
/// All privilege/exit calls are resolved dynamically to preserve the XP floor.
pub fn shutdown(flags: i64) -> Result<(), String> {
    if std::env::var_os("AHK_DRY_RUN_SHUTDOWN").is_some() {
        return Ok(());
    }
    const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
    const SE_PRIVILEGE_ENABLED: u32 = 0x0000_0002;
    #[repr(C)]
    struct Luid {
        low: u32,
        high: i32,
    }
    #[repr(C)]
    struct LuidAndAttributes {
        luid: Luid,
        attributes: u32,
    }
    #[repr(C)]
    struct TokenPrivileges {
        count: u32,
        privileges: [LuidAndAttributes; 1],
    }
    type LookupPrivFn = unsafe extern "system" fn(*const u16, *const u16, *mut Luid) -> i32;
    type AdjustPrivFn = unsafe extern "system" fn(
        HANDLE,
        i32,
        *const TokenPrivileges,
        u32,
        *mut TokenPrivileges,
        *mut u32,
    ) -> i32;
    type ExitWindowsExFn = unsafe extern "system" fn(u32, u32) -> i32;

    if (flags & (1 | 2 | 8)) != 0 {
        let lookup = super::sys::the_symbol_of("advapi32.dll", "LookupPrivilegeValueW")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, LookupPrivFn>(p) });
        let adjust = super::sys::the_symbol_of("advapi32.dll", "AdjustTokenPrivileges")
            .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, AdjustPrivFn>(p) });
        if let (Some(lookup_fn), Some(adjust_fn)) = (lookup, adjust) {
            unsafe {
                let mut token: HANDLE = std::ptr::null_mut();
                if OpenProcessToken(
                    GetCurrentProcess(),
                    TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                    &mut token,
                ) != 0
                {
                    let mut luid = Luid { low: 0, high: 0 };
                    let priv_name = Wide::of("SeShutdownPrivilege");
                    if lookup_fn(std::ptr::null(), priv_name.as_ptr(), &mut luid) != 0 {
                        let tp = TokenPrivileges {
                            count: 1,
                            privileges: [LuidAndAttributes {
                                luid,
                                attributes: SE_PRIVILEGE_ENABLED,
                            }],
                        };
                        adjust_fn(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
                    }
                    CloseHandle(token);
                }
            }
        }
    }

    let exit_fn = super::sys::the_symbol_of("user32.dll", "ExitWindowsEx")
        .map(|p| unsafe { core::mem::transmute::<*const core::ffi::c_void, ExitWindowsExFn>(p) })
        .ok_or_else(|| "user32.dll!ExitWindowsEx is not available on this host".to_string())?;
    let ok = unsafe { exit_fn(flags as u32, 0) };
    if ok != 0 {
        Ok(())
    } else {
        Err(the_last_error())
    }
}

/// The AES of the CryptoAPI, the cipher of the `CryptAES` of the fork.
///
/// The calls are the ones of `source/util.cpp` of both forks, in the order
/// they are made there: a provider of `PROV_RSA_AES` without a container
/// (`CRYPT_VERIFYCONTEXT`), a hash of SHA-1 over the password in UTF-16, a
/// key derived from that hash with the algorithm and the flags the script
/// named, and `CryptEncrypt` or `CryptDecrypt` on the last block. The fork
/// does not read what the two last calls answer, and neither does this: the
/// size the call leaves is the answer even when the call failed, which is
/// how a decryption with a wrong password answers a size of `0xFFFFFFBA`.
///
/// The password is hashed up to its first zero unit, the way `_tcslen`
/// measures it; the fork copies the units into a block of 1024 of them and
/// writes past it with a longer password, which this does not do.
///
/// The bytes are ciphered where they are: `data` holds the memory of the
/// script, and the encryption is given sixteen bytes more than it has, as
/// the fork gives `sz + 16` to `CryptEncrypt`.
pub fn crypt_aes(
    data: &mut Vec<u8>,
    password: &str,
    encrypt: bool,
    algorithm: u32,
) -> Result<Option<u32>, String> {
    use super::dyn_api;
    use windows_sys::Win32::Security::Cryptography::{
        CALG_AES_128, CALG_AES_192, CALG_AES_256, CALG_SHA1, CRYPT_VERIFYCONTEXT, PROV_RSA_AES,
    };
    let size = data.len() as u32;
    if encrypt {
        data.resize(data.len() + 16, 0);
    }
    let room = data.len() as u32;
    // The units of the password, up to the first zero one.
    let units: Vec<u16> = password
        .encode_utf16()
        .take_while(|unit| *unit != 0)
        .collect();
    let mut bytes: Vec<u8> = Vec::with_capacity(units.len() * 2);
    for unit in &units {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    unsafe {
        let mut provider: usize = 0;
        if dyn_api::crypt_acquire_context_w(
            &mut provider,
            std::ptr::null(),
            std::ptr::null(),
            PROV_RSA_AES,
            CRYPT_VERIFYCONTEXT,
        ) == 0
        {
            return Ok(None);
        }
        let mut hash: usize = 0;
        if dyn_api::crypt_create_hash(provider, CALG_SHA1, 0, 0, &mut hash) == 0 {
            dyn_api::crypt_release_context(provider, 0);
            return Ok(None);
        }
        if dyn_api::crypt_hash_data(hash, bytes.as_ptr(), bytes.len() as u32, 0) == 0 {
            dyn_api::crypt_destroy_hash(hash);
            dyn_api::crypt_release_context(provider, 0);
            return Ok(None);
        }
        let cipher = match algorithm {
            128 => CALG_AES_128,
            192 => CALG_AES_192,
            _ => CALG_AES_256,
        };
        let mut key: usize = 0;
        // The flags carry the length of the key in their upper half, and the
        // shift of the fork is one of a `DWORD`: 65536 shifts to zero, which
        // is the length the cipher takes by itself.
        if dyn_api::crypt_derive_key(
            provider,
            cipher,
            hash,
            algorithm.wrapping_mul(65_536),
            &mut key,
        ) == 0
        {
            dyn_api::crypt_destroy_hash(hash);
            dyn_api::crypt_release_context(provider, 0);
            return Ok(None);
        }
        let mut length = size;
        if encrypt {
            dyn_api::crypt_encrypt(
                key,
                0,
                1,
                0,
                data.as_mut_ptr(),
                &mut length,
                room,
            );
        } else {
            dyn_api::crypt_decrypt(key, 0, 1, 0, data.as_mut_ptr(), &mut length);
        }
        dyn_api::crypt_destroy_key(key);
        dyn_api::crypt_destroy_hash(hash);
        dyn_api::crypt_release_context(provider, 0);
        Ok(Some(length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number of the thread that started the process is read once and
    /// kept: a worker that asks for it reads the same number, whatever
    /// thread read it first. The runner reads it on the thread that makes
    /// the desktop, which is the thread the process started on.
    #[test]
    fn the_number_of_the_main_thread_does_not_move_to_a_worker() {
        let here = the_main_thread_id().expect("the machine says the thread that started it");
        let mine = the_current_thread_id().expect("the machine says its thread");
        let (of_the_worker, the_worker) = std::thread::spawn(|| {
            (
                the_main_thread_id().expect("the machine says the thread that started it"),
                the_current_thread_id().expect("the machine says its thread"),
            )
        })
        .join()
        .expect("the worker ends");
        assert_eq!(here, of_the_worker);
        assert_ne!(mine, the_worker, "the worker reads the thread it runs on");
    }

    /// The key that the tests of the registry use.
    ///
    /// The key is under the hive of the user of the run, and its name
    /// carries the number of the process and the name of the test: a key
    /// that a run left behind is marked for deletion by the machine, and
    /// a key that is marked cannot be made again. The tests run at the
    /// same time, and each one has a key of its own.
    fn the_key(what: &str) -> String {
        format!(r"HKCU\Software\ahk-rs-test-{what}-{}", std::process::id())
    }

    #[test]
    fn the_name_of_the_user_is_not_empty() {
        let name = user_name().expect("the machine says the name of the user");
        assert!(!name.is_empty());
    }

    #[test]
    fn the_name_of_the_computer_is_not_empty() {
        let name = computer_name().expect("the machine says the name of the computer");
        assert!(!name.is_empty());
    }

    #[test]
    fn the_version_of_the_operating_system_has_three_numbers() {
        let version = os_version().expect("the machine says the version of the system");
        let numbers: Vec<&str> = version.split('.').collect();
        assert_eq!(numbers.len(), 3, "{version}");
        for number in numbers {
            assert!(
                number.chars().all(|letter| letter.is_ascii_digit()),
                "{version}"
            );
        }
    }

    #[test]
    fn the_language_of_the_session_is_not_empty() {
        let language = language().expect("the machine says the language of the session");
        assert!(!language.is_empty());
    }

    #[test]
    fn the_thread_of_the_script_has_a_number() {
        let id = the_current_thread_id().expect("the machine says the thread of the script");
        assert_ne!(id, 0);
    }

    #[test]
    fn the_drives_of_the_machine_are_not_empty() {
        let drives = drive_list().expect("the machine says its drives");
        assert!(!drives.is_empty());
        for drive in drives {
            assert!(drive.ends_with(':'), "{drive}");
        }
    }

    #[test]
    fn the_folders_of_the_user_are_paths() {
        let folders = folders().expect("the machine says its folders");
        let desktop = folders.desktop.expect("the desktop of the user");
        assert!(std::path::Path::new(&desktop).is_absolute(), "{desktop}");
        let documents = folders.my_documents.expect("the documents of the user");
        assert!(
            std::path::Path::new(&documents).is_absolute(),
            "{documents}"
        );
    }

    #[test]
    fn a_value_of_the_registry_is_written_read_and_removed() {
        let key = the_key("the-value");
        registry_create_key(&key).expect("the key of the registry is made");
        registry_write(&key, "the value", "REG_SZ", "the text of the value")
            .expect("the value is written");
        let (kind, value) = registry_value(&key, "the value")
            .expect("the value is read")
            .expect("the value is there");
        assert_eq!(kind, "REG_SZ");
        assert_eq!(value, "the text of the value");
        registry_delete(&key, "the value").expect("the value is removed");
        assert!(
            registry_value(&key, "the value")
                .expect("the value is read")
                .is_none()
        );
        registry_delete_key(&key).expect("the key of the registry is removed");
    }

    #[test]
    fn a_number_of_the_registry_is_written_as_a_number() {
        let key = the_key("the-number");
        registry_write(&key, "the number", "REG_DWORD", "42").expect("the value is written");
        let (kind, value) = registry_value(&key, "the number")
            .expect("the value is read")
            .expect("the value is there");
        assert_eq!(kind, "REG_DWORD");
        assert_eq!(value, "42");
        let _ = registry_delete_key(&key);
    }

    #[test]
    fn a_key_of_the_registry_without_a_hive_is_refused() {
        let answer = registry_create_key(r"Software\ahk-rs-test");
        assert_eq!(
            answer,
            Err("the key of the registry has no hive: the hive is required.".to_string())
        );
    }

    /// The sixteen bytes the probes of the fork filled a buffer with:
    /// `Mod(A_Index * 17 + 3, 256)` for `A_Index` of 1 to 16.
    fn the_sixteen_bytes() -> Vec<u8> {
        (1..=16u32).map(|index| ((index * 17 + 3) % 256) as u8).collect()
    }

    #[test]
    fn the_cipher_answers_the_bytes_of_the_fork() {
        // Measured on the binary of the v1-H (1.1.37.02) through the MCP
        // server of the headless builds: `CryptAES(&buf, 16, "senha", 1, N)`.
        for (algorithm, expected) in [
            (
                128u32,
                "11 13 B4 EF F1 F3 7B 17 9F 6F E6 08 DD BB D8 19 \
                 EF 9E 5F 4B 93 E4 4E 07 B1 E5 1C 8E 82 EE D7 C6",
            ),
            (
                192,
                "55 EE 3D 5B ED 2E 92 E8 94 2C 77 2A FC 9E DA 6C \
                 23 65 D2 A7 52 F8 BD E9 E7 61 8D 14 E7 41 83 7E",
            ),
            (
                256,
                "25 03 38 F7 76 39 EB 81 A4 B4 7C 0B 4B C6 2E 6D \
                 DE 31 6D C1 5F B0 6F 62 E7 75 BA 74 B8 89 0A AC",
            ),
        ] {
            let mut data = the_sixteen_bytes();
            let size = crypt_aes(&mut data, "senha", true, algorithm)
                .expect("the machine ciphers")
                .expect("the key is derived");
            assert_eq!(size, 32, "the algorithm {algorithm}");
            let expected: Vec<u8> = expected
                .split_whitespace()
                .map(|byte| u8::from_str_radix(byte, 16).expect("a byte"))
                .collect();
            assert_eq!(data[..32], expected[..], "the algorithm {algorithm}");
        }
    }

    #[test]
    fn the_algorithm_that_is_no_length_of_a_key_answers_none() {
        // 64, 129, 300, 512 and -1 are lengths no AES takes: the derivation
        // fails and the fork answers the empty text.
        for algorithm in [64u32, 129, 300, 512, 0xFFFF_FFFF] {
            let mut data = the_sixteen_bytes();
            assert_eq!(
                crypt_aes(&mut data, "senha", true, algorithm).expect("the machine ciphers"),
                None,
                "the algorithm {algorithm}"
            );
        }
    }

    #[test]
    fn the_length_the_cipher_takes_by_itself_is_the_one_of_256() {
        // 0 and 65536 shift to no length at all in the flags of a `DWORD`,
        // and the AES of 256 takes 256 then; a text that is no number is 0.
        let mut of_256 = the_sixteen_bytes();
        crypt_aes(&mut of_256, "senha", true, 256).expect("the machine ciphers");
        for algorithm in [0u32, 65_536, 65_792] {
            let mut data = the_sixteen_bytes();
            let size = crypt_aes(&mut data, "senha", true, algorithm)
                .expect("the machine ciphers")
                .expect("the key is derived");
            assert_eq!(size, 32, "the algorithm {algorithm}");
            assert_eq!(data[..32], of_256[..32], "the algorithm {algorithm}");
        }
    }

    #[test]
    fn the_round_trip_gives_the_bytes_back() {
        for algorithm in [128u32, 192, 256] {
            let mut data = the_sixteen_bytes();
            let size = crypt_aes(&mut data, "senha", true, algorithm)
                .expect("the machine ciphers")
                .expect("the key is derived");
            assert_eq!(size, 32);
            let size = crypt_aes(&mut data, "senha", false, algorithm)
                .expect("the machine ciphers")
                .expect("the key is derived");
            assert_eq!(size, 16, "the algorithm {algorithm}");
            assert_eq!(data[..16], the_sixteen_bytes()[..], "the algorithm {algorithm}");
        }
    }

    #[test]
    fn the_bytes_of_the_v2_gate_are_the_same_cipher() {
        // Measured on the binary of the v2-H (2.0-beta.1): sixteen zero bytes
        // at an address, `CryptAES(buf.Ptr, 16, "senha", 1, 128)`.
        let mut data = vec![0u8; 16];
        let size = crypt_aes(&mut data, "senha", true, 128)
            .expect("the machine ciphers")
            .expect("the key is derived");
        assert_eq!(size, 32);
        assert_eq!(
            data[..16],
            [
                0xA1, 0xE3, 0x00, 0xF4, 0xD3, 0xA4, 0x80, 0x2C, 0x2B, 0xA4, 0x1D, 0xB5, 0x60, 0x8F,
                0x34, 0xDE
            ]
        );
        // The text form of the v2 reads the memory of the string: the first
        // sixteen bytes of `"0123456789abcdef"` in UTF-16.
        let mut data: Vec<u8> = "0123456789abcdef"
            .encode_utf16()
            .take(8)
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        let size = crypt_aes(&mut data, "senha", true, 128)
            .expect("the machine ciphers")
            .expect("the key is derived");
        assert_eq!(size, 32);
        assert_eq!(
            data[..16],
            [
                0xC3, 0x0C, 0x25, 0x03, 0xB3, 0x95, 0x76, 0x56, 0x17, 0x6C, 0x9B, 0xCF, 0x23, 0x7B,
                0xA9, 0xD9
            ]
        );
    }

    #[test]
    fn a_decryption_of_no_whole_number_of_blocks_leaves_the_bytes() {
        // `CryptAES(&d, 17, "senha", 0, 128)` of the v1-H answers 17 and
        // leaves the memory as it was.
        let mut data = the_sixteen_bytes();
        data.push(0x42);
        let before = data.clone();
        let size = crypt_aes(&mut data, "senha", false, 128)
            .expect("the machine ciphers")
            .expect("the key is derived");
        assert_eq!(size, 17);
        assert_eq!(data, before);
    }

    #[test]
    fn a_decryption_that_fails_answers_the_size_the_call_leaves() {
        // The fork does not read what `CryptDecrypt` answers: the size is the
        // one the call leaves. With invalid PKCS#7 padding (last decrypted
        // byte `0xC6`), Windows 11's `rsaenh.dll` subtracts the padding byte
        // before rejecting it (`16u32.wrapping_sub(0xC6) == 4_294_967_098`),
        // whereas Windows Server 2022 rejects the padding first and leaves the
        // input length `16` untouched.
        let mut data = the_sixteen_bytes();
        let size = crypt_aes(&mut data, "senha", false, 128)
            .expect("the machine ciphers")
            .expect("the key is derived");
        assert!(
            size == 4_294_967_098 || size == 16,
            "unexpected CryptDecrypt failure length: {size}"
        );
    }

    #[test]
    fn the_password_that_is_empty_is_the_hash_of_nothing() {
        // Measured on the binary of the v1-H: `CryptAES(&buf, 16, "", 1, 128)`.
        let mut of_empty = the_sixteen_bytes();
        crypt_aes(&mut of_empty, "", true, 128).expect("the machine ciphers");
        assert_eq!(
            of_empty[..16],
            [
                0x77, 0x32, 0x27, 0x87, 0xA8, 0x2E, 0x30, 0xAE, 0x87, 0x5A, 0x42, 0xC2, 0x75, 0xBB,
                0x14, 0x7A
            ]
        );
        // The hash stops at the first zero unit, the way `_tcslen` measures
        // the password the fork copies.
        let mut of_abc = the_sixteen_bytes();
        let mut of_the_zero = the_sixteen_bytes();
        crypt_aes(&mut of_abc, "abc", true, 128).expect("the machine ciphers");
        crypt_aes(&mut of_the_zero, "abc\0def", true, 128).expect("the machine ciphers");
        assert_eq!(of_abc[..32], of_the_zero[..32]);
        assert_ne!(of_abc[..32], of_empty[..32]);
    }

    #[test]
    fn registry_default_value_and_recursive_key_delete() {
        let base = "HKCU\\Software\\AhkBoxTestReg161";
        let leaf = "HKCU\\Software\\AhkBoxTestReg161\\shell\\open\\command";
        let _ = registry_delete_key(base);

        registry_write(base, "", "REG_SZ", "ahk.Script").expect("write default value");
        registry_write(leaf, "", "REG_SZ", "\"ahk.exe\" \"%1\"").expect("write nested default");

        let read_base = registry_value(base, "").expect("read default");
        assert_eq!(read_base, Some(("REG_SZ".to_string(), "ahk.Script".to_string())));

        registry_delete(base, "").expect("delete default value");
        assert_eq!(registry_value(base, "").expect("read after delete"), None);

        registry_delete_key(base).expect("recursive delete key");
        assert!(registry_value(leaf, "").is_err());
    }
}
