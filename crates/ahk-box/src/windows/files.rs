//! The files of the machine.
//!
//! The files of a Windows machine are the files of every machine: the
//! reading, the writing, the copy and the move are the work of the
//! standard library, and the ini of a file is the work of the crate.
//! What is a thing of Windows are the attributes of a file, the times
//! of it and the shortcuts -- and the trash of the machine.

use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};

use super::sys::Wide;

use ahk::desktop::{Files, TheNameOfAResource, TheResourceOfAFile};

use crate::files::{
    decode, delete_ini_entry, encode_ini, read_ini, split_group, split_the_pattern,
    the_encoding_of_an_ini, the_failure_of_the_machine, the_lines_of, the_value_of_an_ini,
    write_key,
};

/// The work of the files, for the desktop of a Windows machine.
///
/// The state of the files is the state of the desktop: the files that
/// the script opened live in it.
#[derive(Debug, Default)]
pub struct TheFiles {
    /// The files that the script opened.
    pub files: Vec<Option<fs::File>>,
    /// The folder where the run began.
    pub initial_working_dir: Option<String>,
}

impl TheFiles {
    /// The state of the files of a desktop.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Move the contents of a folder into the folder that is there already.
///
/// This is the mode two of the `FileMoveDir` of the v1 (`script_autoit.cpp`,
/// `Util_CopyDir`, `FOF_MULTIDESTFILES`): the folder of the source is
/// merged into the folder of the destination, the files of the same name
/// are overwritten, and the folder of the source is left empty for the
/// caller to take away.
fn move_the_tree_into_the_folder(source: &Path, target: &Path) -> Result<(), String> {
    let source_text = source.to_string_lossy().into_owned();
    let entries = fs::read_dir(source)
        .map_err(|error| the_failure_of_the_machine(&source_text, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let child = entry.path();
        let destination = target.join(entry.file_name());
        let child_text = child.to_string_lossy().into_owned();
        if child.is_dir() {
            if destination.exists() {
                if !destination.is_dir() {
                    return Err(format!("the folder {child_text:?} is there already."));
                }
                move_the_tree_into_the_folder(&child, &destination)?;
                fs::remove_dir(&child)
                    .map_err(|error| the_failure_of_the_machine(&child_text, &error))?;
            } else {
                fs::rename(&child, &destination)
                    .map_err(|error| the_failure_of_the_machine(&child_text, &error))?;
            }
        } else {
            if destination.exists() {
                if destination.is_dir() {
                    return Err(format!("the folder {child_text:?} is there already."));
                }
                let destination_text = destination.to_string_lossy().into_owned();
                fs::remove_file(&destination)
                    .map_err(|error| the_failure_of_the_machine(&destination_text, &error))?;
            }
            fs::rename(&child, &destination)
                .map_err(|error| the_failure_of_the_machine(&child_text, &error))?;
        }
    }
    Ok(())
}

impl Files for TheFiles {
    fn canonical_path(&mut self, path: &str) -> Result<String, String> {
        // The whole path is the `GetFullPathNameW` of the kernel32, and
        // not the `canonicalize` of the `std`: the `canonicalize` asks the
        // `GetFinalPathNameByHandleW`, which is of Windows Vista.
        let wide = super::sys::Wide::of(path);
        let mut buffer = [0u16; 32768];
        let length = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetFullPathNameW(
                wide.as_ptr(),
                buffer.len() as u32,
                buffer.as_mut_ptr(),
                std::ptr::null_mut(),
            )
        };
        if length == 0 {
            return Err(the_failure_of_the_machine(
                path,
                &std::io::Error::from_raw_os_error(
                    unsafe { windows_sys::Win32::Foundation::GetLastError() } as i32,
                ),
            ));
        }
        let end = buffer
            .iter()
            .position(|letter| *letter == 0)
            .unwrap_or(buffer.len());
        Ok(String::from_utf16_lossy(&buffer[..end]))
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        the_short_path_of(path)
    }

    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        use std::os::windows::fs::OpenOptionsExt;
        let mut options = fs::OpenOptions::new();
        let (access, shared) = match ahk::files::the_mode_of_a_file(mode) {
            Some(ahk::files::TheModeOfAFile::ByPath { access, shared }) => (access, shared),
            _ => return Err(format!("the mode {mode:?} is not one this desktop knows")),
        };
        match access {
            "r" => {
                options.read(true);
            }
            "w" => {
                options.write(true).create(true).truncate(true);
            }
            "a" => {
                // The file is read as well as it is written: the bytes of
                // its head say the encoding of it.
                options.append(true).read(true).create(true);
            }
            "rw" => {
                options.read(true).write(true).create(true);
            }
            _ => return Err(format!("the mode {mode:?} is not one this desktop knows")),
        }
        // The sharing of the file: the mode says the sharing that the
        // file does not have, and the machine shares the three of them
        // when the mode does not say otherwise.
        //
        // Measured on the binary of v2.0.33: the `FileOpen(path, "r")`
        // shares the read, the write and the delete, and the
        // `FileOpen(path, "r-d")` does not share the delete.
        let mut share = 0x1u32 | 0x2 | 0x4;
        if shared & ahk::files::NO_SHARE_READ != 0 {
            share &= !0x1;
        }
        if shared & ahk::files::NO_SHARE_WRITE != 0 {
            share &= !0x2;
        }
        if shared & ahk::files::NO_SHARE_DELETE != 0 {
            share &= !0x4;
        }
        options.share_mode(share);
        let file = options
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        self.files.push(Some(file));
        Ok((self.files.len() - 1) as i64)
    }

    /// Open a file with the program that the machine opens it with.
    ///
    /// The shell of the machine knows the program of a kind of file: the
    /// editor of a script, the player of a sound, the reader of a text.
    /// This is the `Edit` of v2.0.33, which opens the script of the run in
    /// the editor of the machine.
    fn open_with_the_default_program(&mut self, path: &str) -> Result<(), String> {
        open_with_the_program_of_the_machine(path)
    }

    /// Open a file in the machine's editor (ShellExecuteExW verb "edit").
    fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
        edit_with_the_editor_of_the_machine(path)
    }

    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        use std::io::{Read, Seek, SeekFrom};
        let file = usize::try_from(handle)
            .ok()
            .and_then(|at| self.files.get_mut(at))
            .and_then(|file| file.as_mut())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        file.seek(SeekFrom::Start(pos.max(0) as u64))
            .map_err(|error| error.to_string())?;
        let mut buffer = vec![0u8; count.max(0) as usize];
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        buffer.truncate(read);
        Ok(buffer)
    }

    fn write_file_at(&mut self, handle: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
        use std::io::{Seek, SeekFrom, Write};
        let file = usize::try_from(handle)
            .ok()
            .and_then(|at| self.files.get_mut(at))
            .and_then(|file| file.as_mut())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        file.seek(SeekFrom::Start(pos.max(0) as u64))
            .map_err(|error| error.to_string())?;
        file.write_all(bytes).map_err(|error| error.to_string())?;
        Ok(bytes.len())
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        let file = usize::try_from(handle)
            .ok()
            .and_then(|at| self.files.get(at))
            .and_then(|file| file.as_ref())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        Ok(file.metadata().map_err(|error| error.to_string())?.len() as i64)
    }

    fn set_file_length(&mut self, handle: i64, size: i64) -> Result<(), String> {
        let file = usize::try_from(handle)
            .ok()
            .and_then(|at| self.files.get_mut(at))
            .and_then(|file| file.as_mut())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        let len = u64::try_from(size).map_err(|_| "Invalid value.".to_string())?;
        file.set_len(len).map_err(|error| error.to_string())
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        match usize::try_from(handle).ok().and_then(|at| self.files.get_mut(at)) {
            Some(slot) => {
                *slot = None;
                Ok(())
            }
            None => Err(format!("the file {handle} is not open")),
        }
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        let text =
            fs::read_to_string(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(the_lines_of(&text))
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        fs::read(path).map_err(|error| the_failure_of_the_machine(path, &error))
    }

    fn write_file(&mut self, path: &str, text: &str) -> Result<String, String> {
        fs::write(path, text).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(text.to_string())
    }

    fn append_file(&mut self, path: &str, bytes: &[u8], mark: &[u8]) -> Result<String, String> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        let empty = file.metadata().map(|meta| meta.len() == 0).unwrap_or(false);
        if empty && !mark.is_empty() {
            file.write_all(mark).map_err(|error| error.to_string())?;
        }
        file.write_all(bytes).map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        fs::remove_file(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(String::new())
    }

    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        fs::create_dir_all(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(path.to_string())
    }

    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        let target = PathBuf::from(path);
        if recurse {
            for entry in
                fs::read_dir(&target).map_err(|error| the_failure_of_the_machine(path, &error))?
            {
                let entry = entry.map_err(|error| error.to_string())?;
                let child = entry.path();
                if child.is_dir() {
                    self.dir_delete(&child.to_string_lossy(), true)?;
                } else {
                    fs::remove_file(&child)
                        .map_err(|error| the_failure_of_the_machine(path, &error))?;
                }
            }
            fs::remove_dir(&target).map_err(|error| the_failure_of_the_machine(path, &error))?;
        } else {
            fs::remove_dir(&target).map_err(|error| the_failure_of_the_machine(path, &error))?;
        }
        Ok(String::new())
    }

    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        if !overwrite && Path::new(to).exists() {
            return Err("Failed".to_string());
        }
        fs::copy(from, to).map_err(|error| the_failure_of_the_machine(from, &error))?;
        Ok(to.to_string())
    }

    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        if !overwrite && Path::new(to).exists() {
            return Err("Failed".to_string());
        }
        fs::rename(from, to).map_err(|error| the_failure_of_the_machine(from, &error))?;
        Ok(to.to_string())
    }

    fn copy_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let source = PathBuf::from(from);
        let target = PathBuf::from(to);
        // Measured on the binary of v2.0.19: the destination that is there
        // already refuses the copy without the flag of the overwrite.
        if target.exists() && !overwrite {
            return Err(format!("the folder {to:?} is there already."));
        }
        crate::files::copy_tree(&source, &target, overwrite)
            .map_err(|error| format!("the folder {from:?} cannot be copied: {error}"))?;
        Ok(to.to_string())
    }

    fn move_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        if Path::new(to).exists() {
            // Measured on the binary of v2.0.19: the destination that is
            // there already refuses the move without the flag of the
            // overwrite.
            if !overwrite {
                return Err(format!("the folder {to:?} is there already."));
            }
            self.dir_delete(to, true)?;
        }
        fs::rename(from, to).map_err(|error| the_failure_of_the_machine(from, &error))?;
        Ok(to.to_string())
    }

    fn move_dir_of_the_v1(&mut self, from: &str, to: &str, overwrite_mode: u8) -> Result<String, String> {
        let source = PathBuf::from(from);
        let target = PathBuf::from(to);
        if !source.exists() || !target.exists() {
            return self.move_dir(from, to, false);
        }
        if !target.is_dir() || !source.is_dir() {
            return Err(format!("the folder {to:?} is there already."));
        }
        match overwrite_mode {
            0 => Err(format!("the folder {to:?} is there already.")),
            1 => {
                let Some(name) = source.file_name() else {
                    return Err(format!("the folder {from:?} has no name."));
                };
                let inner = target.join(name);
                if inner.exists() {
                    return Err(format!("the folder {inner:?} is there already."));
                }
                fs::rename(&source, &inner)
                    .map_err(|error| the_failure_of_the_machine(from, &error))?;
                Ok(to.to_string())
            }
            2 => {
                move_the_tree_into_the_folder(&source, &target)?;
                fs::remove_dir(&source)
                    .map_err(|error| the_failure_of_the_machine(from, &error))?;
                Ok(to.to_string())
            }
            _ => Err(format!("the folder {to:?} is there already.")),
        }
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        let metadata =
            fs::metadata(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(metadata.len() as i64)
    }

    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        let mut files: Vec<String> = Vec::new();
        // v2 takes a path with a wildcard: the folder of the path is where
        // the files are, and the rest of it is the pattern of the names.
        let (where_to_look, name) = split_the_pattern(pattern);
        let where_to_look = if where_to_look.is_empty() {
            PathBuf::from(folder)
        } else if Path::new(&where_to_look).is_absolute() {
            PathBuf::from(&where_to_look)
        } else {
            PathBuf::from(folder).join(&where_to_look)
        };
        crate::desktop::walk_the_folder(
            &where_to_look,
            &name,
            &mode.to_ascii_uppercase(),
            &mut files,
        )?;
        Ok(files)
    }

    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        let (folder, name) = split_the_pattern(pattern);
        // A name without a wildcard is the path itself: the entry is
        // there or it is not.
        if !name.contains('*') && !name.contains('?') {
            let Some(letters) = the_letters_of_the_path(pattern) else {
                return Ok(Vec::new());
            };
            if mode.contains('D') && !letters.contains(&'D') {
                return Ok(Vec::new());
            }
            return Ok(letters.into_iter().map(|letter| letter.to_string()).collect());
        }
        // A pattern with a wildcard is looked for in the folder of it, and
        // the first entry that matches is the one that answers.
        let folder = if folder.is_empty() {
            PathBuf::from(".")
        } else {
            PathBuf::from(&folder)
        };
        let Ok(entries) = fs::read_dir(&folder) else {
            return Ok(Vec::new());
        };
        // The first entry that matches answers, in the order the machine
        // of the folder gives them -- the enumeration of the directory, the
        // way v2 takes it with FindFirstFile. Only its attributes answer;
        // v2 does not name the file.
        for entry in entries.flatten() {
            let name_of_the_entry = entry.file_name().to_string_lossy().to_string();
            if !crate::desktop::name_matches(&name, &name_of_the_entry) {
                continue;
            }
            let Some(letters) = the_letters_of_the_path(&entry.path().to_string_lossy()) else {
                continue;
            };
            if mode.contains('D') && !letters.contains(&'D') {
                continue;
            }
            return Ok(letters.into_iter().map(|letter| letter.to_string()).collect());
        }
        Ok(Vec::new())
    }

    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        the_attributes_of(path)
    }

    fn recycle_a_file(&mut self, path: &str) -> Result<(), String> {
        super::trash::recycle(path)
    }

    fn empty_the_trash(&mut self) -> Result<(), String> {
        super::trash::empty_the_trash(None)
    }

    fn recycle(&mut self, pattern: &str) -> Result<(), String> {
        if pattern.contains('*') || pattern.contains('?') {
            let matches = self.list_files("", pattern, "FD")?;
            for entry in matches {
                super::trash::recycle(&entry)?;
            }
            return Ok(());
        }
        if !Path::new(pattern).exists() {
            return Err("Failed".to_string());
        }
        super::trash::recycle(pattern)
    }

    fn empty_trash(&mut self, drive: Option<&str>) -> Result<(), String> {
        super::trash::empty_the_trash(drive)
    }

    fn set_file_attributes(&mut self, path: &str, attributes: &[String]) -> Result<String, String> {
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL,
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM,
            FILE_ATTRIBUTE_TEMPORARY, GetFileAttributesW, INVALID_FILE_ATTRIBUTES,
            SetFileAttributesW,
        };
        let wide = Wide::of(path);
        let current = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if current == INVALID_FILE_ATTRIBUTES {
            let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            return Err(the_failure_of_the_machine(
                path,
                &std::io::Error::from_raw_os_error(code as i32),
            ));
        }
        let bit_for = |ch: char| -> u32 {
            match ch.to_ascii_uppercase() {
                'R' => FILE_ATTRIBUTE_READONLY,
                'A' => FILE_ATTRIBUTE_ARCHIVE,
                'S' => FILE_ATTRIBUTE_SYSTEM,
                'H' => FILE_ATTRIBUTE_HIDDEN,
                'N' => FILE_ATTRIBUTE_NORMAL,
                'O' => FILE_ATTRIBUTE_OFFLINE,
                'T' => FILE_ATTRIBUTE_TEMPORARY,
                _ => 0,
            }
        };
        let editable = FILE_ATTRIBUTE_READONLY
            | FILE_ATTRIBUTE_ARCHIVE
            | FILE_ATTRIBUTE_SYSTEM
            | FILE_ATTRIBUTE_HIDDEN
            | FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_TEMPORARY;
        let mut attrs = current;
        for group in attributes {
            let (operator, wanted) = split_group(group);
            let mut mask = 0u32;
            for ch in wanted.chars() {
                mask |= bit_for(ch);
            }
            match operator {
                Some('+') => attrs |= mask,
                Some('-') => attrs &= !mask,
                Some('^') => attrs ^= mask,
                None => attrs = (attrs & !editable) | mask,
                _ => {}
            }
        }
        let mut final_attrs = attrs & !FILE_ATTRIBUTE_NORMAL;
        if final_attrs == 0 {
            final_attrs = FILE_ATTRIBUTE_NORMAL;
        }
        let ok = unsafe { SetFileAttributesW(wide.as_ptr(), final_attrs) };
        if ok == 0 {
            let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            return Err(the_failure_of_the_machine(
                path,
                &std::io::Error::from_raw_os_error(code as i32),
            ));
        }
        Ok(String::new())
    }

    fn file_times(&mut self, path: &str) -> Result<(i64, i64, i64), String> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::Storage::FileSystem::GetFileTime;
        let file = fs::OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        let handle = file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
        let mut created = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut modified = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut accessed = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        unsafe {
            GetFileTime(handle, &mut created, &mut accessed, &mut modified);
        }
        Ok((
            the_time_of_the_machine(created),
            the_time_of_the_machine(modified),
            the_time_of_the_machine(accessed),
        ))
    }

    fn set_file_times(
        &mut self,
        path: &str,
        created: Option<i64>,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<String, String> {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        // The times of a file of Windows are the three of them, and the
        // machine writes them with `SetFileTime`.
        let times = [
            (created, WhichTime::Created),
            (modified, WhichTime::Modified),
            (accessed, WhichTime::Accessed),
        ];
        for (when, which) in times {
            let Some(when) = when else { continue };
            the_time_is_written(&file, when, which)?;
        }
        Ok(String::new())
    }

    fn ini_read(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        let text = read_ini(path)?;
        // Measured on the binary of AutoHotkey v1.1.37.02: the reader of an
        // ini file reads the three ways of it: the value of a key, the whole
        // content of a section, or the names of the sections. The key that is
        // not there is the failure of the reader, and the default of the
        // script is the answer when the script gives one.
        the_value_of_an_ini(&text, section, key, default)
    }

    fn ini_write(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<String, String> {
        self.ini_write_in(path, section, key, value, "UTF-8", "")
    }

    fn ini_write_in(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
        encoding: &str,
        ending: &str,
    ) -> Result<String, String> {
        // Measured on the binary of AutoHotkey v1.1.37.02: the writer of an
        // ini file writes it with the encoding that the script says, and the
        // lines of it end with a carriage return and a linefeed.
        let (bytes, there) = match fs::read(path) {
            Ok(bytes) => (bytes, true),
            Err(_) => (Vec::new(), false),
        };
        let text = decode(&bytes);
        // The lines that the v1 writes end with a carriage return and a
        // linefeed, and the lines that it does not write keep the ending
        // they were written with.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite`
        // of a key in a file whose lines end with a linefeed keeps the
        // linefeeds of the lines that it does not write, and the line that
        // it writes ends with a carriage return and a linefeed.
        let ending = if ending.is_empty() { "\r\n" } else { ending };
        let written = write_key(&text, ending, section, key, value);
        let encoding = the_encoding_of_an_ini(&bytes, there, encoding);
        fs::write(path, encode_ini(&written, encoding))
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(String::new())
    }

    fn ini_delete(&mut self, path: &str, section: &str, key: &str) -> Result<String, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(String::new());
            }
            Err(error) => return Err(the_failure_of_the_machine(path, &error)),
        };
        let encoded = delete_ini_entry(&bytes, section, key, "ANSI");
        fs::write(path, encoded).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(String::new())
    }

    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        // Measured on the binary of v2.0.19: the folder that is not there is
        // the refusal of the machine, the OSError of the number of it.
        std::env::set_current_dir(directory)
            .map_err(|error| the_failure_of_the_machine(directory, &error))?;
        Ok(directory.to_string())
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        if let Some(directory) = &self.initial_working_dir {
            return Ok(directory.clone());
        }
        let directory = std::env::current_dir()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| format!("the machine did not say the folder of the run: {error}"))?;
        self.initial_working_dir = Some(directory.clone());
        Ok(directory)
    }

    fn working_directory(&mut self) -> Result<String, String> {
        std::env::current_dir()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| format!("the machine did not say the folder of the run: {error}"))
    }

    fn create_temp_file(&mut self) -> Result<String, String> {
        let folder = std::env::temp_dir();
        let name = folder.join(format!("ahk-{}.tmp", std::process::id()));
        let name = name.to_string_lossy().into_owned();
        fs::write(&name, b"").map_err(|error| the_failure_of_the_machine(&name, &error))?;
        Ok(name)
    }

    fn full_path(&mut self, path: &str) -> Result<String, String> {
        let path = PathBuf::from(path);
        if path.is_absolute() {
            return Ok(path.to_string_lossy().into_owned());
        }
        let folder = std::env::current_dir().map_err(|error| error.to_string())?;
        Ok(folder.join(path).to_string_lossy().into_owned())
    }

    fn resource_exists(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<bool, String> {
        let Some(module) = TheModule::of(path) else {
            return Ok(false);
        };
        let found = module.find(name, kind, language).is_some();
        module.release();
        Ok(found)
    }

    fn resource_read(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<TheResourceOfAFile, String> {
        let Some(module) = TheModule::of(path) else {
            return Ok(TheResourceOfAFile::NoFile);
        };
        let answer = module.read(name, kind, language);
        module.release();
        Ok(match answer {
            Some(bytes) => TheResourceOfAFile::Bytes(bytes),
            None => TheResourceOfAFile::NoResource,
        })
    }

    fn resource_write(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: u16,
        data: Option<&[u8]>,
    ) -> Result<bool, String> {
        use super::dyn_api;
        // The fork opens the file the way the script named it: the full
        // path is not asked for, and a file that cannot be opened for the
        // update is the answer 0 and not a failure of the machine.
        let file = Wide::of(path);
        let update = unsafe { dyn_api::begin_update_resource_w(file.as_ptr(), 0) };
        if update.is_null() {
            return Ok(false);
        }
        let (kind_pointer, _kind) = the_pointer_of(kind);
        let (name_pointer, _name) = the_pointer_of(name);
        let (pointer, size) = match data {
            Some(bytes) => (bytes.as_ptr() as *const c_void, bytes.len() as u32),
            None => (std::ptr::null(), 0),
        };
        let updated = unsafe {
            dyn_api::update_resource_w(update, kind_pointer, name_pointer, language, pointer, size)
        };
        // The fork ends the update with the changes thrown away when the
        // resource could not be written, and answers what that call says.
        let ended = unsafe {
            dyn_api::end_update_resource_w(update, if updated != 0 { 0 } else { 1 })
        };
        Ok(ended != 0)
    }

    fn resource_discard(&mut self, path: &str) -> Result<bool, String> {
        use super::dyn_api;
        let file = Wide::of(path);
        let update = unsafe { dyn_api::begin_update_resource_w(file.as_ptr(), 0) };
        if update.is_null() {
            return Ok(false);
        }
        let ended = unsafe { dyn_api::end_update_resource_w(update, 1) };
        Ok(ended != 0)
    }
}

/// The pointer the API wants for the name of a resource or for the kind of
/// one, and the text that keeps it alive: an identifier is the number
/// itself, and a text is the wide text of it.
fn the_pointer_of(name: &TheNameOfAResource) -> (windows_sys::core::PCWSTR, Option<Wide>) {
    match name {
        TheNameOfAResource::Id(id) => (*id as usize as windows_sys::core::PCWSTR, None),
        TheNameOfAResource::Text(text) => {
            let wide = Wide::of(text);
            (wide.as_ptr(), Some(wide))
        }
    }
}

/// The full path of a file, the way the resource library of the fork asks
/// for it: `GetFullPathName` into 260 letters. A path that does not fit is
/// no path the library can load, and neither is one the machine cannot
/// name at all.
fn the_full_path_of_a_module(path: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::GetFullPathNameW;
    let wide = Wide::of(path);
    let mut buffer = [0u16; 260];
    let length = unsafe {
        GetFullPathNameW(
            wide.as_ptr(),
            buffer.len() as u32,
            buffer.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if length == 0 || length as usize > buffer.len() {
        return None;
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
}

/// The handle of a module of this process whose path is the full path, when
/// one is loaded already.
///
/// The library of the fork walks the modules of the process with a snapshot
/// of the tool help, and the comparison of the paths is the `=` of the
/// language, which does not tell the case.
fn the_loaded_module(full: &str) -> Option<windows_sys::Win32::Foundation::HMODULE> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW,
        TH32CS_SNAPMODULE,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    let snapshot =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, GetCurrentProcessId()) };
    if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry = MODULEENTRY32W {
        dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let wanted = full.to_lowercase();
    let mut found = None;
    let mut more = unsafe { Module32FirstW(snapshot, &mut entry) } != 0;
    while more {
        let end = entry
            .szExePath
            .iter()
            .position(|letter| *letter == 0)
            .unwrap_or(entry.szExePath.len());
        let path = String::from_utf16_lossy(&entry.szExePath[..end]);
        if path.to_lowercase() == wanted {
            found = Some(entry.hModule);
            break;
        }
        more = unsafe { Module32NextW(snapshot, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snapshot) };
    found
}

/// The module of a file, the way the resource library of the fork looks for
/// it: a module that is loaded already, and one this call loads and frees
/// again otherwise.
struct TheModule {
    /// The handle of the module.
    handle: windows_sys::Win32::Foundation::HMODULE,
    /// Whether this call loaded the module.
    loaded: bool,
}

impl TheModule {
    /// The module of the path, or `None` when the machine can load none.
    fn of(path: &str) -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
        let full = the_full_path_of_a_module(path)?;
        if let Some(handle) = the_loaded_module(&full) {
            return Some(Self {
                handle,
                loaded: false,
            });
        }
        let handle = unsafe { LoadLibraryW(Wide::of(&full).as_ptr()) };
        if handle.is_null() {
            return None;
        }
        Some(Self {
            handle,
            loaded: true,
        })
    }

    /// The handle of the resource, when the module has one.
    fn find(
        &self,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Option<windows_sys::Win32::Foundation::HRSRC> {
        use super::dyn_api;
        let (name_pointer, _name) = the_pointer_of(name);
        let (kind_pointer, _kind) = the_pointer_of(kind);
        let found = unsafe {
            match language {
                None => dyn_api::find_resource_w(self.handle, name_pointer, kind_pointer),
                Some(language) => {
                    dyn_api::find_resource_ex_w(self.handle, kind_pointer, name_pointer, language)
                }
            }
        };
        (!found.is_null()).then_some(found)
    }

    /// The bytes of the resource, when the module has one.
    fn read(
        &self,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Option<Vec<u8>> {
        use super::dyn_api;
        let resource = self.find(name, kind, language)?;
        let size = unsafe { dyn_api::sizeof_resource(self.handle, resource) } as usize;
        let data = unsafe { dyn_api::load_resource(self.handle, resource) };
        if data.is_null() {
            return None;
        }
        let pointer = unsafe { dyn_api::lock_resource(data) };
        if pointer.is_null() {
            return None;
        }
        // The bytes are copied while the module is loaded: the memory of a
        // resource belongs to the module, and the fork frees it after the
        // copy as well.
        Some(unsafe { std::slice::from_raw_parts(pointer as *const u8, size) }.to_vec())
    }

    /// Free the module when this call is the one that loaded it.
    fn release(self) {
        use windows_sys::Win32::Foundation::FreeLibrary;
        if self.loaded {
            unsafe { FreeLibrary(self.handle) };
        }
    }
}

/// The time of a file, and the one that is asked for.
///
/// The times of a file of Windows are the three of them: the one of the
/// creation, the one of the writing and the one of the reading.
#[derive(Clone, Copy)]
enum WhichTime {
    Created,
    Modified,
    Accessed,
}

/// The number of the milliseconds between the epoch of the tree and the
/// epoch of the machine.
///
/// The machine counts from the year 1601, and the tree counts from the
/// year 1970: the difference is the number of the milliseconds between
/// the two epochs.
const THE_EPOCH_OF_THE_MACHINE: i64 = 11_644_473_600_000;

/// The time of the machine, in the words of the tree.
///
/// The machine counts the hundred-nanoseconds since the year 1601, and
/// the tree counts the milliseconds since the year 1970.
fn the_time_of_the_machine(time: windows_sys::Win32::Foundation::FILETIME) -> i64 {
    let hundred_nanoseconds = ((time.dwHighDateTime as i64) << 32) | time.dwLowDateTime as i64;
    hundred_nanoseconds / 10_000 - THE_EPOCH_OF_THE_MACHINE
}

/// The time of the tree, in the words of the machine.
fn the_time_of_the_tree(time: i64) -> i64 {
    (time + THE_EPOCH_OF_THE_MACHINE) * 10_000
}

/// The time of a file is written.
///
/// The machine writes the three times of a file with one call, and the
/// call takes the time of the one that is written and the time of the
/// others: a time that is not written is the zero of the machine.
fn the_time_is_written(file: &fs::File, when: i64, which: WhichTime) -> Result<(), String> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::SetFileTime;
    let time = the_time_of_the_tree(when);
    let written = FILETIME {
        dwLowDateTime: (time & 0xFFFF_FFFF) as u32,
        dwHighDateTime: ((time >> 32) & 0xFFFF_FFFF) as u32,
    };
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (created, modified, accessed) = match which {
        WhichTime::Created => (written, zero, zero),
        WhichTime::Modified => (zero, written, zero),
        WhichTime::Accessed => (zero, zero, written),
    };
    use std::os::windows::io::AsRawHandle;
    let handle = file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
    unsafe {
        if SetFileTime(handle, &created, &accessed, &modified) == 0 {
            return Err("the machine did not write the time of the file.".to_string());
        }
    }
    Ok(())
}

/// The attributes of a file, the way the machine spells them.
///
/// The letters are the ones of the v2: "R" is the read-only, "H" the
/// hidden, "S" the system, "A" the archive, "N" the normal, "D" the
/// directory, "O" the offline, "T" the temporary, "C" the compressed
/// and "E" the encrypted.
fn the_letters_of_the_attributes(attributes: u32) -> Vec<String> {
    let mut letters = Vec::new();
    for (letter, bit) in [
        ('R', 0x0000_0001),
        ('H', 0x0000_0002),
        ('S', 0x0000_0004),
        ('D', 0x0000_0010),
        ('A', 0x0000_0020),
        ('O', 0x0000_1000),
        ('T', 0x0000_0400),
        ('C', 0x0000_0800),
        ('E', 0x0000_4000),
    ] {
        if attributes & bit != 0 {
            letters.push(letter.to_string());
        }
    }
    if letters.is_empty() {
        letters.push("N".to_string());
    }
    letters
}

/// The letters of the attributes of a path, in the order of v2.
///
/// The machine of Windows reads the attributes with `GetFileAttributesW`,
/// and the letters are put in the order of v2 -- R, A, S, H, O, T, D --
/// the way the `add` of the crate orders them. A path that is not there
/// has no letters.
fn the_letters_of_the_path(path: &str) -> Option<Vec<char>> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let attributes = unsafe { GetFileAttributesW(Wide::of(path).as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        return None;
    }
    let mut letters: Vec<char> = Vec::new();
    for (letter, bit) in [
        ('R', 0x0000_0001u32),
        ('H', 0x0000_0002),
        ('S', 0x0000_0004),
        ('A', 0x0000_0020),
        ('D', 0x0000_0010),
        ('O', 0x0000_1000),
        ('T', 0x0000_0400),
        ('C', 0x0000_0800),
        ('E', 0x0000_4000),
    ] {
        if attributes & bit != 0 {
            crate::files::add(&mut letters, letter);
        }
    }
    if letters.is_empty() {
        letters.push('N');
    }
    Some(letters)
}

/// The short path of a path, the way the machine of Windows writes it.
///
/// The whole path is the `GetShortPathNameW` of the kernel32: every component
/// of the path comes back in the 8.3 form of it, and a path that has no short
/// name -- a name that already fits one, or a volume that makes none -- comes
/// back as it is. A path that is not there is the failure of the machine.
fn the_short_path_of(path: &str) -> Result<String, String> {
    use super::dyn_api;
    let wide = Wide::of(path);
    let mut buffer = vec![0u16; 32768];
    let mut length = unsafe {
        dyn_api::get_short_path_name_w(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    };
    if length as usize > buffer.len() {
        // The machine says how long the answer is when the buffer is too
        // small for it: the path is asked for again with the buffer it needs.
        buffer = vec![0u16; length as usize + 1];
        length = unsafe {
            dyn_api::get_short_path_name_w(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
        };
    }
    if length == 0 {
        return Err(the_failure_of_the_machine(
            path,
            &std::io::Error::from_raw_os_error(
                unsafe { windows_sys::Win32::Foundation::GetLastError() } as i32,
            ),
        ));
    }
    let end = buffer
        .iter()
        .position(|letter| *letter == 0)
        .unwrap_or(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..end]))
}

/// The attributes of a file, the way the machine reads them.
///
/// The attributes of a file of Windows are a number, and the letters of
/// the v2 are the bits of it.
fn the_attributes_of(path: &str) -> Result<Vec<String>, String> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let attributes = unsafe { GetFileAttributesW(Wide::of(path).as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        return Err(the_failure_of_the_machine(
            path,
            &std::io::Error::from_raw_os_error(code as i32),
        ));
    }
    Ok(the_letters_of_the_attributes(attributes))
}

/// The files of the desktop of a Windows machine.
///
/// The desktop holds the files of the crate -- the reading, the writing,
/// the copy, the move and the ini of a file are the work of the
/// standard library -- and the methods of the trait are the ones of it.
macro_rules! the_files_of_the_desktop {
    () => {
        fn create_shortcut(
            &mut self,
            _target: &str,
            _shortcut: &str,
            _working_directory: &str,
            _arguments: &str,
            _description: &str,
            _icon: &str,
            _shortcut_key: &str,
            _icon_number: i64,
            _run_state: i64,
        ) -> Result<(), String> {
            // A shortcut of a Windows machine is made by the shell of the
            // machine, and not by a text file: the class of the link
            // (CLSID_ShellLink) is served by the `shell32.dll` of the
            // machine, and it is served to a plain program (measured on
            // the machine of the tree).
            super::com::the_shortcut_is_created(
                _target,
                _shortcut,
                _working_directory,
                _arguments,
                _description,
                _icon,
                _shortcut_key,
                _icon_number,
                _run_state,
            )
        }
        fn empty_the_trash(&mut self) -> Result<(), String> {
            self.state.files.empty_the_trash()
        }
        fn recycle_a_file(&mut self, _path: &str) -> Result<(), String> {
            self.state.files.recycle_a_file(_path)
        }
        fn read_shortcut(
            &mut self,
            _shortcut: &str,
        ) -> Result<(String, String, String, String, String, String, String), String> {
            super::com::the_shortcut_is_read(_shortcut)
        }
        fn set_working_directory(&mut self, _directory: &str) -> Result<String, String> {
            self.state.files.set_working_directory(_directory)
        }
        fn list_files(
            &mut self,
            _folder: &str,
            _pattern: &str,
            _mode: &str,
        ) -> Result<Vec<String>, String> {
            self.state.files.list_files(_folder, _pattern, _mode)
        }
        fn initial_working_directory(&mut self) -> Result<String, String> {
            self.state.files.initial_working_directory()
        }
        fn working_directory(&mut self) -> Result<String, String> {
            self.state.files.working_directory()
        }
        fn read_file(&mut self, _path: &str) -> Result<Vec<String>, String> {
            self.state.files.read_file(_path)
        }
        fn read_the_bytes_of_a_file(&mut self, _path: &str) -> Result<Vec<u8>, String> {
            self.state.files.read_the_bytes_of_a_file(_path)
        }
        fn canonical_path(&mut self, _path: &str) -> Result<String, String> {
            self.state.files.canonical_path(_path)
        }
        fn short_path_of(&mut self, _path: &str) -> Result<String, String> {
            self.state.files.short_path_of(_path)
        }
        fn write_file(&mut self, _path: &str, _text: &str) -> Result<String, String> {
            self.state.files.write_file(_path, _text)
        }
        fn append_file(
            &mut self,
            _path: &str,
            _bytes: &[u8],
            _mark: &[u8],
        ) -> Result<String, String> {
            self.state.files.append_file(_path, _bytes, _mark)
        }
        fn attributes_of_the_pattern(
            &mut self,
            _pattern: &str,
            _mode: &str,
        ) -> Result<Vec<String>, String> {
            self.state.files.attributes_of_the_pattern(_pattern, _mode)
        }
        fn delete_file(&mut self, _path: &str) -> Result<String, String> {
            self.state.files.delete_file(_path)
        }
        fn create_dir(&mut self, _path: &str) -> Result<String, String> {
            self.state.files.create_dir(_path)
        }
        fn dir_delete(&mut self, _path: &str, _recurse: bool) -> Result<String, String> {
            self.state.files.dir_delete(_path, _recurse)
        }
        fn open_file(&mut self, _path: &str, _mode: &str) -> Result<i64, String> {
            self.state.files.open_file(_path, _mode)
        }
        fn open_with_the_default_program(&mut self, _path: &str) -> Result<(), String> {
            self.state.files.open_with_the_default_program(_path)
        }
        fn edit_with_the_default_editor(&mut self, _path: &str) -> Result<(), String> {
            self.state.files.edit_with_the_default_editor(_path)
        }
        fn read_file_at(
            &mut self,
            _handle: i64,
            _pos: i64,
            _count: i64,
        ) -> Result<Vec<u8>, String> {
            self.state.files.read_file_at(_handle, _pos, _count)
        }
        fn write_file_at(
            &mut self,
            _handle: i64,
            _pos: i64,
            _bytes: &[u8],
        ) -> Result<usize, String> {
            self.state.files.write_file_at(_handle, _pos, _bytes)
        }
        fn file_size(&mut self, _handle: i64) -> Result<i64, String> {
            self.state.files.file_size(_handle)
        }
        fn set_file_length(&mut self, _handle: i64, _size: i64) -> Result<(), String> {
            self.state.files.set_file_length(_handle, _size)
        }
        fn the_size_of_a_file(&mut self, _path: &str) -> Result<i64, String> {
            self.state.files.the_size_of_a_file(_path)
        }
        fn close_file(&mut self, _handle: i64) -> Result<(), String> {
            self.state.files.close_file(_handle)
        }
        fn copy_file(
            &mut self,
            _from: &str,
            _to: &str,
            _overwrite: bool,
        ) -> Result<String, String> {
            self.state.files.copy_file(_from, _to, _overwrite)
        }
        fn move_file(
            &mut self,
            _from: &str,
            _to: &str,
            _overwrite: bool,
        ) -> Result<String, String> {
            self.state.files.move_file(_from, _to, _overwrite)
        }
        fn copy_dir(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
            self.state.files.copy_dir(_from, _to, _overwrite)
        }
        fn move_dir(&mut self, _from: &str, _to: &str, _overwrite: bool) -> Result<String, String> {
            self.state.files.move_dir(_from, _to, _overwrite)
        }
        fn move_dir_of_the_v1(
            &mut self,
            _from: &str,
            _to: &str,
            _overwrite_mode: u8,
        ) -> Result<String, String> {
            self.state
                .files
                .move_dir_of_the_v1(_from, _to, _overwrite_mode)
        }
        fn file_attributes(&mut self, _path: &str) -> Result<Vec<String>, String> {
            self.state.files.file_attributes(_path)
        }
        fn set_file_attributes(
            &mut self,
            _path: &str,
            _attributes: &[String],
        ) -> Result<String, String> {
            self.state.files.set_file_attributes(_path, _attributes)
        }
        fn file_times(&mut self, _path: &str) -> Result<(i64, i64, i64), String> {
            self.state.files.file_times(_path)
        }
        fn set_file_times(
            &mut self,
            _path: &str,
            _created: Option<i64>,
            _modified: Option<i64>,
            _accessed: Option<i64>,
        ) -> Result<String, String> {
            self.state
                .files
                .set_file_times(_path, _created, _modified, _accessed)
        }
        fn ini_read(
            &mut self,
            _path: &str,
            _section: &str,
            _key: &str,
            _default: &str,
        ) -> Result<String, String> {
            self.state.files.ini_read(_path, _section, _key, _default)
        }
        fn ini_write(
            &mut self,
            _path: &str,
            _section: &str,
            _key: &str,
            _value: &str,
        ) -> Result<String, String> {
            self.state.files.ini_write(_path, _section, _key, _value)
        }
        fn ini_write_in(
            &mut self,
            _path: &str,
            _section: &str,
            _key: &str,
            _value: &str,
            _encoding: &str,
            _ending: &str,
        ) -> Result<String, String> {
            self.state
                .files
                .ini_write_in(_path, _section, _key, _value, _encoding, _ending)
        }
        fn ini_delete(
            &mut self,
            _path: &str,
            _section: &str,
            _key: &str,
        ) -> Result<String, String> {
            self.state.files.ini_delete(_path, _section, _key)
        }
        fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
            self.state.files.empty_trash(_drive)
        }
        fn recycle(&mut self, _pattern: &str) -> Result<(), String> {
            self.state.files.recycle(_pattern)
        }
        fn create_temp_file(&mut self) -> Result<String, String> {
            self.state.files.create_temp_file()
        }
        fn full_path(&mut self, _path: &str) -> Result<String, String> {
            self.state.files.full_path(_path)
        }
        fn resource_exists(
            &mut self,
            _path: &str,
            _name: &ahk::desktop::TheNameOfAResource,
            _kind: &ahk::desktop::TheNameOfAResource,
            _language: Option<u16>,
        ) -> Result<bool, String> {
            self.state
                .files
                .resource_exists(_path, _name, _kind, _language)
        }
        fn resource_read(
            &mut self,
            _path: &str,
            _name: &ahk::desktop::TheNameOfAResource,
            _kind: &ahk::desktop::TheNameOfAResource,
            _language: Option<u16>,
        ) -> Result<ahk::desktop::TheResourceOfAFile, String> {
            self.state
                .files
                .resource_read(_path, _name, _kind, _language)
        }
        fn resource_write(
            &mut self,
            _path: &str,
            _name: &ahk::desktop::TheNameOfAResource,
            _kind: &ahk::desktop::TheNameOfAResource,
            _language: u16,
            _data: Option<&[u8]>,
        ) -> Result<bool, String> {
            self.state
                .files
                .resource_write(_path, _name, _kind, _language, _data)
        }
        fn resource_discard(&mut self, _path: &str) -> Result<bool, String> {
            self.state.files.resource_discard(_path)
        }
    };
}

pub(crate) use the_files_of_the_desktop;

/// Open a file with the program that the machine opens it with.
///
/// The call is the one of the shell: the verb is "open", and the shell
/// starts the program that is registered for the kind of the file. A file
/// that is not there is a failure of the machine, and the reason is the
/// one of the system.
///
/// Two guards, and both are about the same half hour of a test run:
/// without them the shell of Windows **answers a missing file with a
/// dialog of its own** -- "Windows can't find ..." -- and the dialog
/// waits for a hand that a headless run does not have. Measured on this
/// host: the bare call on a file that is not there took
/// 67 s and held the process, and the suite behind it could not re-link
/// its own binary.
///
/// - the file is looked up first, and what is not there fails with the
///   reason before the shell is asked;
/// - `SEE_MASK_FLAG_NO_UI` says the shell not to put up a window even
///   when the program of the kind of the file is the one that fails:
///   the failure of the call is the failure of the run, and the run
///   reports it in the report, not on the screen.
pub fn open_with_the_program_of_the_machine(path: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    if std::fs::metadata(path).is_err() {
        return Err(format!("there is no file to open: {path}"));
    }
    let verb = Wide::of("open");
    let file = Wide::of(path);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    info.fMask = SEE_MASK_FLAG_NO_UI;
    let answer = unsafe { ShellExecuteExW(&mut info) };
    if answer == 0 {
        return Err(super::sys::the_last_error());
    }
    Ok(())
}

/// Open a file in the machine's editor ("edit" verb, falling back to notepad.exe).
pub fn edit_with_the_editor_of_the_machine(path: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    const SEE_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
    let verb = Wide::of("edit");
    let file = Wide::of(path);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    info.fMask = SEE_MASK_FLAG_NO_UI;
    if unsafe { ShellExecuteExW(&mut info) } != 0 {
        return Ok(());
    }
    let open_verb = Wide::of("open");
    let notepad = Wide::of("notepad.exe");
    let quoted = Wide::of(&format!("\"{path}\""));
    let mut fallback: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    fallback.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    fallback.lpVerb = open_verb.as_ptr();
    fallback.lpFile = notepad.as_ptr();
    fallback.lpParameters = quoted.as_ptr();
    fallback.nShow = SW_SHOWNORMAL;
    fallback.fMask = SEE_MASK_FLAG_NO_UI;
    if unsafe { ShellExecuteExW(&mut fallback) } == 0 {
        return Err(super::sys::the_last_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder where the test writes.
    fn a_folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ahk-rs-files-{}", std::process::id()));
        let _ = fs::create_dir_all(&folder);
        folder
    }

    #[test]
    fn the_short_path_of_a_file_is_the_one_of_the_machine() {
        // The short path of a path is the `GetShortPathNameW` of the machine:
        // the answer is a path of the same file, and the name of it is the
        // 8.3 name of the file when the volume makes one -- a volume that
        // makes none answers the name of the file as it is. A path that is
        // not there has no short path.
        let folder = a_folder();
        let path = folder.join("the file with a long name.txt");
        fs::write(&path, "x").expect("the file of the test is written");
        let mut files = TheFiles::new();
        let long = path.to_string_lossy().into_owned();
        let short = files
            .short_path_of(&long)
            .expect("the machine gives the short path of a file that is there");
        assert!(Path::new(&short).exists(), "{short}");
        let name = short.rsplit(['\\', '/']).next().unwrap_or(&short);
        assert!(
            name.len() <= 12 || name == "the file with a long name.txt",
            "{name}"
        );
        assert!(name.ends_with(".TXT") || name.ends_with(".txt"), "{name}");
        assert!(files
            .short_path_of("C:\\there-is-no-such-file-here\\the-script.ahk")
            .is_err());
    }

    #[test]
    fn a_file_that_is_not_there_is_not_opened_with_the_program_of_the_machine() {
        // The test does not open anything, and it must not: the lookup of
        // the file answers before the shell is asked, and the shell with
        // `SEE_MASK_FLAG_NO_UI` would fail with the reason of the system
        // rather than wait on a dialog for a hand. Without the guards the
        // same call took 67 s on this host and kept the process alive --
        // measured, when the dialog of the shell was still
        // the way Windows answered.
        let answer =
            open_with_the_program_of_the_machine("C:\\there-is-no-such-file-here\\the-script.ahk");
        assert!(answer.is_err(), "{answer:?}");
    }

    #[test]
    fn a_file_is_written_and_read_back() {
        let folder = a_folder();
        let path = folder.join("the file.txt");
        let name = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let written = files
            .write_file(&name, "the text of the file")
            .expect("the file is written");
        assert_eq!(written, "the text of the file");
        let read = files.read_file(&name).expect("the file is read");
        assert_eq!(read, vec!["the text of the file".to_string()]);
        let bytes = files
            .read_the_bytes_of_a_file(&name)
            .expect("the bytes are read");
        assert_eq!(bytes, b"the text of the file".to_vec());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_file_is_copied_and_moved_and_removed() {
        let folder = a_folder();
        let from = folder.join("the first.txt");
        let to = folder.join("the second.txt");
        let mut files = TheFiles::new();
        let _ = files.write_file(&from.to_string_lossy(), "the text");
        let copied = files
            .copy_file(&from.to_string_lossy(), &to.to_string_lossy(), false)
            .expect("the file is copied");
        assert!(copied.ends_with("the second.txt"));
        assert!(to.exists());
        let _ = files.delete_file(&to.to_string_lossy());
        assert!(!to.exists());
        let _ = fs::remove_file(&from);
    }

    #[test]
    fn the_times_of_a_file_are_the_times_of_the_machine() {
        let folder = a_folder();
        let path = folder.join("the file with the times.txt");
        let name = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let _ = files.write_file(&name, "the text");
        let (created, modified, _accessed) = files.file_times(&name).expect("the times are read");
        assert!(created > 0, "{created}");
        assert!(modified > 0, "{modified}");
        // The time that the tree writes is the time that the machine reads.
        let written = files
            .set_file_times(&name, None, Some(1_000_000_000), None)
            .expect("the time is written");
        assert_eq!(written, "");
        let (_created, modified, _accessed) = files.file_times(&name).expect("the times are read");
        assert_eq!(modified, 1_000_000_000);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn the_attributes_of_a_file_are_the_letters_of_the_machine() {
        let folder = a_folder();
        let path = folder.join("the file with the attributes.txt");
        let name = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let _ = files.write_file(&name, "the text");
        let attributes = files
            .file_attributes(&name)
            .expect("the attributes are read");
        assert!(!attributes.is_empty(), "{attributes:?}");
        // The read-only letter is the one that the machine writes.
        let _ = files.set_file_attributes(&name, &["R".to_string()]);
        let attributes = files
            .file_attributes(&name)
            .expect("the attributes are read");
        assert!(
            attributes.iter().any(|letter| letter == "R"),
            "{attributes:?}"
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn an_ini_file_is_written_and_read_back() {
        let folder = a_folder();
        let path = folder.join("the file of the ini.ini");
        let name = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let _ = files.ini_write(&name, "the section", "the key", "the value");
        let read = files
            .ini_read(&name, "the section", "the key", "the default")
            .expect("the ini is read");
        assert_eq!(read, "the value");
        let missing = files
            .ini_read(&name, "the section", "the other key", "the default")
            .expect("the ini is read");
        assert_eq!(missing, "the default");
        // Measured on the binary of AutoHotkey v1.1.37.02: the key that is
        // not there is the failure of the reader when the script does not
        // give a default.
        let missing = files.ini_read(&name, "the section", "the other key", "");
        assert!(missing.is_err(), "{missing:?}");
        let _ = files.ini_delete(&name, "the section", "the key");
        let missing = files
            .ini_read(&name, "the section", "the key", "the default")
            .expect("the ini is read");
        assert_eq!(missing, "the default");
        let _ = fs::remove_file(&path);
    }

    /// The file of an ini that is not there yet is made in Unicode.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// file that is not there makes it in Unicode, with the mark of the byte
    /// order at the front of it.
    #[test]
    fn the_file_of_an_ini_that_is_not_there_yet_is_made_in_unicode() {
        let folder = a_folder();
        let path = folder.join("the file of the ini in unicode.ini");
        let name = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let _ = files.ini_write_in(
            &name,
            "the section",
            "the key",
            "the value",
            "UTF-16",
            "\r\n",
        );
        let bytes = fs::read(&path).expect("the file is there");
        assert_eq!(bytes[0], 0xFF, "the mark of the byte order");
        assert_eq!(bytes[1], 0xFE, "the mark of the byte order");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn the_files_of_a_pattern_are_the_files_of_the_folder() {
        // The folder is of the test alone: the other tests write their
        // own files in the folder of them.
        let folder = a_folder().join("the listing");
        let _ = fs::create_dir_all(&folder);
        let _ = fs::write(folder.join("one.txt"), "one");
        let _ = fs::write(folder.join("two.txt"), "two");
        let _ = fs::write(folder.join("three.txt"), "three");
        let mut files = TheFiles::new();
        let found = files
            .list_files(&folder.to_string_lossy(), "*.txt", "F")
            .expect("the files are listed");
        assert_eq!(found.len(), 3, "{found:?}");
        let _ = fs::remove_file(folder.join("one.txt"));
        let _ = fs::remove_file(folder.join("two.txt"));
        let _ = fs::remove_file(folder.join("three.txt"));
    }

    /// A copy of the executable of the test, which the resources of the
    /// tests are written into.
    fn a_copy_of_the_executable_of_the_test(name: &str) -> PathBuf {
        let path = a_folder().join(name);
        let _ = fs::remove_file(&path);
        fs::copy(
            std::env::current_exe().expect("the executable of the test is named"),
            &path,
        )
        .expect("the copy is made");
        path
    }

    #[test]
    fn a_resource_is_written_read_and_taken_away() {
        let path = a_copy_of_the_executable_of_the_test("the module of the resources.exe");
        let name = path.to_string_lossy().into_owned();
        let resource = TheNameOfAResource::Text("AHKTEST".to_string());
        let kind = TheNameOfAResource::Id(10);
        let mut files = TheFiles::new();
        // Nothing is there at first: the module has no such resource, and
        // the answer of the fork is 0.
        assert!(
            !files
                .resource_exists(&name, &resource, &kind, None)
                .expect("the module is read")
        );
        assert_eq!(
            files
                .resource_read(&name, &resource, &kind, None)
                .expect("the module is read"),
            TheResourceOfAFile::NoResource
        );
        // The resource takes the bytes, with the language the call named.
        assert!(
            files
                .resource_write(&name, &resource, &kind, 1033, Some(b"the bytes"))
                .expect("the resource is written")
        );
        assert!(
            files
                .resource_exists(&name, &resource, &kind, Some(1033))
                .expect("the module is read")
        );
        // The language of the file itself is the one `FindResource` reads,
        // and another language is not the resource that was written.
        assert_eq!(
            files
                .resource_read(&name, &resource, &kind, None)
                .expect("the module is read"),
            TheResourceOfAFile::Bytes(b"the bytes".to_vec())
        );
        assert!(
            !files
                .resource_exists(&name, &resource, &kind, Some(1036))
                .expect("the module is read")
        );
        // The resource is taken away, and the module is whole again.
        assert!(
            files
                .resource_write(&name, &resource, &kind, 1033, None)
                .expect("the resource is taken away")
        );
        assert_eq!(
            files
                .resource_read(&name, &resource, &kind, None)
                .expect("the module is read"),
            TheResourceOfAFile::NoResource
        );
        // A file that is no module is no file the machine can load, and a
        // file that is not there cannot be opened for the update.
        let other = a_folder().join("the text that is no module.txt");
        let _ = fs::write(&other, "the text");
        assert_eq!(
            files
                .resource_read(&other.to_string_lossy(), &resource, &kind, None)
                .expect("the file is read"),
            TheResourceOfAFile::NoFile
        );
        assert!(
            !files
                .resource_write(
                    &other.to_string_lossy(),
                    &resource,
                    &kind,
                    1033,
                    Some(b"the bytes")
                )
                .expect("the update is tried")
        );
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&other);
    }

    #[test]
    fn an_update_that_is_thrown_away_leaves_the_file_alone() {
        // The fork ends an update with the changes thrown away when the
        // resource could not be written, and answers what the call that
        // ends it says. Measured here: the call that ends an update whose
        // changes are thrown away answers 1, and the file keeps its bytes.
        use super::super::dyn_api;
        let path = a_copy_of_the_executable_of_the_test("the module of the thrown update.exe");
        let name = path.to_string_lossy().into_owned();
        let before = fs::read(&path).expect("the file is read");
        let file = Wide::of(&name);
        let update = unsafe { dyn_api::begin_update_resource_w(file.as_ptr(), 0) };
        assert!(!update.is_null(), "the file is opened for the update");
        let kind = Wide::of("AHKTEST");
        let resource = Wide::of("AHKTEST");
        let updated = unsafe {
            dyn_api::update_resource_w(
                update,
                kind.as_ptr(),
                resource.as_ptr(),
                1033,
                b"the bytes".as_ptr() as *const c_void,
                9,
            )
        };
        assert_ne!(updated, 0, "the resource is written");
        let ended = unsafe { dyn_api::end_update_resource_w(update, 1) };
        assert_ne!(ended, 0, "the update is ended");
        let after = fs::read(&path).expect("the file is read");
        assert_eq!(before, after, "the file keeps its bytes");
        let mut files = TheFiles::new();
        assert_eq!(
            files
                .resource_read(
                    &name,
                    &TheNameOfAResource::Text("AHKTEST".to_string()),
                    &TheNameOfAResource::Id(10),
                    None
                )
                .expect("the module is read"),
            TheResourceOfAFile::NoResource
        );
        // The desktop of the tree answers the same for a file it opens and
        // closes again: what the call that ends the update says.
        assert!(files.resource_discard(&name).expect("the update is tried"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn append_file_writes_bom_mark_only_when_file_is_empty() {
        let dir = std::env::temp_dir().join(format!(
            "ahk-win-append-bom-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("log.txt");
        let _ = fs::remove_file(&path);
        let path_str = path.to_string_lossy().into_owned();
        let mut files = TheFiles::new();
        let bom = b"\xEF\xBB\xBF";
        files.append_file(&path_str, b"line1\n", bom).expect("first append");
        files.append_file(&path_str, b"line2\n", bom).expect("second append");
        let raw = fs::read(&path).expect("read appended file");
        assert_eq!(raw, b"\xEF\xBB\xBFline1\nline2\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recycle_missing_plain_path_returns_failed_and_empty_wildcard_succeeds() {
        let mut files = TheFiles::new();
        let miss = files.recycle(r"C:\Windows\Temp\definitely_missing_ahk_recycle_xyz_99.txt");
        assert_eq!(miss.err().as_deref(), Some("Failed"));
        assert!(files
            .recycle(r"C:\Windows\Temp\definitely_missing_ahk_recycle_xyz_*.txt")
            .is_ok());
    }

    #[test]
    fn empty_trash_missing_drive_returns_os_error_message() {
        let mut files = TheFiles::new();
        let err = files.empty_trash(Some("Z:\\")).expect_err("Z: cannot empty");
        assert!(err.starts_with('(') && !err.starts_with("(0x"), "{err}");
    }

    #[test]
    fn move_dir_of_the_v1_modes_match_the_source() {
        let root = std::env::temp_dir().join(format!("ahk-v1-move-dir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut files = TheFiles::new();

        let source = root.join("s1");
        let target = root.join("d1");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("m.txt"), b"m").unwrap();
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("d.txt"), b"d").unwrap();
        let s = source.to_string_lossy().into_owned();
        let t = target.to_string_lossy().into_owned();
        files.move_dir_of_the_v1(&s, &t, 1).unwrap();
        assert!(!source.exists());
        assert!(target.join("d.txt").exists());
        assert!(target.join("s1").join("m.txt").exists());

        let source2 = root.join("s2");
        let target2 = root.join("d2");
        fs::create_dir_all(&source2).unwrap();
        fs::write(source2.join("m2.txt"), b"m").unwrap();
        fs::create_dir_all(&target2).unwrap();
        fs::write(target2.join("d2.txt"), b"d").unwrap();
        let s2 = source2.to_string_lossy().into_owned();
        let t2 = target2.to_string_lossy().into_owned();
        files.move_dir_of_the_v1(&s2, &t2, 2).unwrap();
        assert!(!source2.exists());
        assert!(target2.join("m2.txt").exists());
        assert!(target2.join("d2.txt").exists());

        let source0 = root.join("s0");
        let target0 = root.join("d0");
        fs::create_dir_all(&source0).unwrap();
        fs::write(source0.join("m0.txt"), b"m").unwrap();
        fs::create_dir_all(&target0).unwrap();
        fs::write(target0.join("d0.txt"), b"d").unwrap();
        let s0 = source0.to_string_lossy().into_owned();
        let t0 = target0.to_string_lossy().into_owned();
        assert!(files.move_dir_of_the_v1(&s0, &t0, 0).is_err());
        assert!(source0.exists());
        assert!(target0.join("d0.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
