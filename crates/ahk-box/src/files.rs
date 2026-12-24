//! The files of the machine, on the box.
//!
//! This module carries the block of the files: the copy, the move, the
//! attributes, the times and the ini files.
//!
//! The names are the names of v2, and the machine is the one of the box:
//! an attribute that the filesystem of the box does not have is refused
//! with the reason, and the times of a file are the milliseconds since
//! the Unix epoch, so that the language can write them the way v2 does.
//!
//! The ini files are the ones of Windows: a section in brackets, a key
//! and a value with an equal sign between them, and a comment that
//! starts with a semicolon. The files that v2 writes are in UTF-16 with
//! a byte order mark, and the ones this box writes are in UTF-8: both
//! are read.

use std::fs::{self, FileTimes};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::desktop::LabDesktop;

/// The message of v2 for a key that is not in an ini file.
const NOT_FOUND: &str = "The requested key, section or file was not found.";

/// The failure of v2 when a copy, a move or the delete of a folder does
/// not happen.
///
/// Measured on the binary of v2.0.19: the dialect does not
/// say what went wrong, and the failure is of the class `Error`.
const FAILED: &str = "Failed";

/// The letters of the attributes that the filesystem of the box has.
///
/// The read-only one is the only bit of its own that the machine keeps;
/// the others are the ordinary state of a file, and a folder is a
/// folder.
const KNOWN: [char; 4] = ['R', 'A', 'N', 'D'];

impl ahk::desktop::Files for LabDesktop {
    fn canonical_path(&mut self, path: &str) -> Result<String, String> {
        canonical_path(path)
    }
    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        short_path_of(path)
    }
    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        let mut options = std::fs::OpenOptions::new();
        let access = match ahk::files::the_mode_of_a_file(mode) {
            Some(ahk::files::TheModeOfAFile::ByPath { access, .. }) => access,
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
                // The file is read as well as it is written: the bytes
                // of its head say the encoding of it.
                options.append(true).read(true).create(true);
            }
            "rw" => {
                options.read(true).write(true).create(true);
            }
            _ => return Err(format!("the mode {mode:?} is not one this desktop knows")),
        }
        // The sharing of a file is a thing of the machine of Windows, and
        // the box of Linux has no share mode: the mode that denies the
        // sharing of the read, of the write or of the delete opens the
        // file here as the mode that shares the three of them.
        //
        // Measured on the binary of v2.0.33: the `FileOpen(path, "r-d")`
        // opens a file that the machine does not let others delete.
        let file = options
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        self.files.push(Some(file));
        Ok((self.files.len() - 1) as i64)
    }

    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        use std::io::{Read, Seek, SeekFrom};
        let index = usize::try_from(handle)
            .ok()
            .filter(|&i| i < self.files.len());
        let file = index
            .and_then(|i| self.files[i].as_mut())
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
        let index = usize::try_from(handle)
            .ok()
            .filter(|&i| i < self.files.len());
        let file = index
            .and_then(|i| self.files[i].as_mut())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        file.seek(SeekFrom::Start(pos.max(0) as u64))
            .map_err(|error| error.to_string())?;
        file.write_all(bytes).map_err(|error| error.to_string())?;
        Ok(bytes.len())
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        let index = usize::try_from(handle)
            .ok()
            .filter(|&i| i < self.files.len());
        let file = index
            .and_then(|i| self.files[i].as_ref())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        let length = file.metadata().map_err(|error| error.to_string())?.len();
        Ok(length as i64)
    }

    fn set_file_length(&mut self, handle: i64, size: i64) -> Result<(), String> {
        let index = usize::try_from(handle)
            .ok()
            .filter(|&i| i < self.files.len());
        let file = index
            .and_then(|i| self.files[i].as_mut())
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        let len = u64::try_from(size).map_err(|_| "Invalid value.".to_string())?;
        file.set_len(len).map_err(|error| error.to_string())
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        let slot = usize::try_from(handle)
            .ok()
            .and_then(|i| self.files.get_mut(i))
            .ok_or_else(|| format!("the file {handle} is not open"))?;
        *slot = None;
        Ok(())
    }

    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        std::fs::remove_file(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(format!("deleted the file {path}"))
    }

    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        std::fs::create_dir_all(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(format!("made the directory {path}"))
    }

    fn recycle_a_file(&mut self, path: &str) -> Result<(), String> {
        // The XDG trash of the user: the file is moved into it, not removed.
        crate::trash::recycle(path)
    }

    fn empty_the_trash(&mut self) -> Result<(), String> {
        crate::trash::empty()
    }

    fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .args(["-t", path])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|error| error.to_string())?;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            for var in ["VISUAL", "EDITOR"] {
                if let Ok(editor) = std::env::var(var) {
                    let trimmed = editor.trim();
                    if !trimmed.is_empty() {
                        let mut parts = trimmed.split_whitespace();
                        if let Some(program) = parts.next() {
                            let mut cmd = std::process::Command::new(program);
                            for arg in parts {
                                cmd.arg(arg);
                            }
                            cmd.arg(path)
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null());
                            if cmd.spawn().is_ok() {
                                return Ok(());
                            }
                        }
                    }
                }
            }
            self.open_with_the_default_program(path)
        }
    }

    fn open_with_the_default_program(&mut self, path: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            // The tool of the system is `open`, and it opens the file with
            // the program that the machine chose for it.
            std::process::Command::new("open")
                .arg(path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|error| error.to_string())?;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            // The desktop's default handler: `xdg-open` (standard on Linux and
            // available via `devel/xdg-utils` on FreeBSD desktops).
            std::process::Command::new("xdg-open")
                .arg(path)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        "opening files with the default application requires `xdg-open` \
                         (`xdg-utils`), which is not installed on this machine."
                            .to_string()
                    } else {
                        error.to_string()
                    }
                })?;
            Ok(())
        }
    }

    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        // Measured on the binary of v2.0.19: the delete of a
        // folder of v2 does not take the contents of it with it, and a
        // folder that is not empty is not deleted.
        if recurse {
            std::fs::remove_dir_all(path).map_err(|_| FAILED.to_string())?;
        } else {
            std::fs::remove_dir(path).map_err(|_| FAILED.to_string())?;
        }
        Ok(format!("deleted the directory {path}"))
    }

    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        // The name of the directory is a subfolder of the working
        // directory when it is not an absolute path, the way v2 says it.
        let path = if Path::new(directory).is_absolute() {
            PathBuf::from(directory)
        } else {
            let here = std::env::current_dir().map_err(|error| error.to_string())?;
            here.join(directory)
        };
        std::env::set_current_dir(&path)
            .map_err(|error| the_failure_of_the_machine(path.to_string_lossy().as_ref(), &error))?;
        Ok(format!("the working directory is now {}", path.display()))
    }

    fn working_directory(&mut self) -> Result<String, String> {
        std::env::current_dir()
            .map(|path| path.to_string_lossy().to_string())
            .map_err(|error| format!("the working directory cannot be read: {error}"))
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        // The desktop read it when it was made, and it kept it: a script
        // that changes the working directory does not change this one.
        self.initial_working_dir
            .clone()
            .ok_or_else(|| "the directory where the run started cannot be read".to_string())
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
        // A folder that is not absolute is a subfolder of the folder the
        // script runs in.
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
        // The order of a directory is not the order of its name, and a
        // script that loops over the files wants the same order every
        // time. The walk sorts the entries of every folder that it visits.
        //
        // Measured on the binary of v2.0.19: the files of a
        // folder of NTFS come in the order of the name with the case taken
        // away, and the tree sorts them the same way.
        Ok(files)
    }
    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(the_lines_of(&text))
    }
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        match fs::read(path) {
            Ok(bytes) => Ok(bytes),
            Err(error) => Err(the_failure_of_the_machine(path, &error)),
        }
    }
    fn write_file(&mut self, path: &str, text: &str) -> Result<String, String> {
        std::fs::write(path, text).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(text.to_string())
    }
    fn append_file(&mut self, path: &str, bytes: &[u8], mark: &[u8]) -> Result<String, String> {
        use std::io::Write;
        // The mark of the encoding is written when the file is made, and not
        // when the file is already there.
        let made = !Path::new(path).exists();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        let empty = file.metadata().map(|meta| meta.len() == 0).unwrap_or(made);
        if empty && !mark.is_empty() {
            file.write_all(mark)
                .map_err(|error| the_failure_of_the_machine(path, &error))?;
        }
        file.write_all(bytes)
            .map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(bytes.len().to_string())
    }
    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let source = Path::new(from);
        if !source.is_file() {
            return Err(FAILED.to_string());
        }
        let target = target_of(source, Path::new(to));
        if target.exists() && !overwrite {
            return Err(FAILED.to_string());
        }
        fs::copy(source, &target).map_err(|_| FAILED.to_string())?;
        Ok(format!(
            "copied the file {from} to {}",
            target.to_string_lossy()
        ))
    }

    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let source = Path::new(from);
        if !source.exists() {
            return Err(FAILED.to_string());
        }
        let target = target_of(source, Path::new(to));
        if target.exists() {
            if let (Ok(cs), Ok(ct)) = (fs::canonicalize(source), fs::canonicalize(&target))
                && cs == ct
            {
                return if overwrite {
                    Ok(format!(
                        "moved the file {from} to {}",
                        target.to_string_lossy()
                    ))
                } else {
                    Err(FAILED.to_string())
                };
            }
            if !overwrite {
                return Err(FAILED.to_string());
            }
            fs::remove_file(&target).map_err(|_| FAILED.to_string())?;
        }
        // The rename is the move, unless the file goes to another volume:
        // the copy and the delete are the move then.
        if fs::rename(source, &target).is_err() {
            fs::copy(source, &target).map_err(|_| FAILED.to_string())?;
            fs::remove_file(source).map_err(|_| FAILED.to_string())?;
        }
        Ok(format!(
            "moved the file {from} to {}",
            target.to_string_lossy()
        ))
    }

    fn copy_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let source = Path::new(from);
        if !source.is_dir() {
            return Err(FAILED.to_string());
        }
        let target = Path::new(to);
        if target.exists() {
            if !overwrite {
                return Err(FAILED.to_string());
            }
        } else {
            fs::create_dir_all(target).map_err(|_| FAILED.to_string())?;
        }
        // A folder that is copied into itself is a copy that never ends:
        // the folder that was made is inside the one that is copied, and
        // the copy walks into it.
        //
        // Measured on the binary of v2.0.19: the copy of a
        // folder into itself fails with "Failed", and the folder that was
        // made is there all the same.
        if is_inside(source, target) {
            return Err(FAILED.to_string());
        }
        // v2 copies the *contents* of the folder: the folder that is
        // there is the one that holds the files.
        copy_tree(source, target, overwrite).map_err(|_| FAILED.to_string())?;
        Ok(format!("copied the folder {from} to {to}"))
    }

    fn move_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let source = Path::new(from);
        if !source.is_dir() {
            return Err(FAILED.to_string());
        }
        let target = Path::new(to);
        if is_inside(source, target) {
            return Err(FAILED.to_string());
        }
        if target.exists() {
            if !overwrite {
                return Err(FAILED.to_string());
            }
            // The folder that is there is merged with the one that
            // comes: the files of the source win, and the ones that are
            // only in the target stay.
            copy_tree(source, target, true).map_err(|_| FAILED.to_string())?;
            fs::remove_dir_all(source).map_err(|_| FAILED.to_string())?;
            return Ok(format!("moved the folder {from} to {to}"));
        }
        fs::rename(source, target).map_err(|_| FAILED.to_string())?;
        Ok(format!("moved the folder {from} to {to}"))
    }

    fn move_dir_of_the_v1(
        &mut self,
        from: &str,
        to: &str,
        overwrite_mode: u8,
    ) -> Result<String, String> {
        let source = PathBuf::from(from);
        let target = PathBuf::from(to);
        if !source.exists() || !target.exists() {
            return self.move_dir(from, to, false);
        }
        if !target.is_dir() || !source.is_dir() {
            return Err(format!("the folder {to:?} is there already."));
        }
        if is_inside(&source, &target) {
            return Err(FAILED.to_string());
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
                if let Err(err) = fs::rename(&source, &inner) {
                    if copy_tree(&source, &inner, false).is_ok()
                        && fs::remove_dir_all(&source).is_ok()
                    {
                        return Ok(to.to_string());
                    }
                    return Err(the_failure_of_the_machine(from, &err));
                }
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

    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        let (folder, name) = split_the_pattern(pattern);
        // A name without a wildcard is the path itself: the entry is
        // there or it is not.
        if !name.contains('*') && !name.contains('?') {
            let Ok(metadata) = fs::metadata(Path::new(pattern)) else {
                return Ok(Vec::new());
            };
            if mode.contains('D') && !metadata.is_dir() {
                return Ok(Vec::new());
            }
            return Ok(letters_of(&metadata)
                .into_iter()
                .map(|letter| letter.to_string())
                .collect());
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
        let mut found: Vec<(String, fs::Metadata)> = Vec::new();
        for entry in entries.flatten() {
            let name_of_the_entry = entry.file_name().to_string_lossy().to_string();
            if !crate::desktop::name_matches(&name, &name_of_the_entry) {
                continue;
            }
            let Ok(metadata) = fs::metadata(entry.path()) else {
                continue;
            };
            if mode.contains('D') && !metadata.is_dir() {
                continue;
            }
            found.push((name_of_the_entry, metadata));
        }
        // The order is the order of the names, the way v2 takes them: the
        // name with the case taken away, and the names of a folder of NTFS
        // come in that order.
        found.sort_by(|one, other| {
            one.0
                .to_uppercase()
                .cmp(&other.0.to_uppercase())
                .then_with(|| one.0.cmp(&other.0))
        });
        Ok(match found.into_iter().next() {
            Some((_, metadata)) => letters_of(&metadata)
                .into_iter()
                .map(|letter| letter.to_string())
                .collect(),
            None => Vec::new(),
        })
    }

    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        let metadata =
            fs::metadata(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        Ok(letters_of(&metadata)
            .into_iter()
            .map(|letter| letter.to_string())
            .collect())
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        let metadata =
            fs::metadata(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        // A folder has no size: the machine gives zero for one.
        if metadata.is_dir() {
            return Ok(0);
        }
        Ok(metadata.len() as i64)
    }

    fn set_file_attributes(&mut self, path: &str, attributes: &[String]) -> Result<String, String> {
        // Measured on the binary of v2.0.19: the attributes of
        // a file that is not there are not a failure: nothing happens.
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(format!(
                    "the attributes of the file {path:?} are not changed"
                ));
            }
            Err(error) => return Err(the_failure_of_the_machine(path, &error)),
        };
        let mut letters = letters_of(&metadata);
        for group in attributes {
            let (operator, wanted) = split_group(group);
            match operator {
                Some('+') => {
                    for letter in wanted.chars() {
                        add(&mut letters, letter);
                    }
                }
                Some('-') => {
                    for letter in wanted.chars() {
                        letters.retain(|have| *have != letter);
                    }
                }
                Some('^') => {
                    for letter in wanted.chars() {
                        if letters.contains(&letter) {
                            letters.retain(|have| *have != letter);
                        } else {
                            add(&mut letters, letter);
                        }
                    }
                }
                // The letters with no operator replace the whole set of
                // the attributes of the file.
                None => {
                    letters.clear();
                    for letter in wanted.chars() {
                        add(&mut letters, letter);
                    }
                }
                _ => {}
            }
        }
        for letter in &letters {
            if !KNOWN.contains(letter) {
                return Err(format!(
                    "the machine of this box has no such attribute: {letter}."
                ));
            }
        }
        if letters.contains(&'D') && !metadata.is_dir() {
            return Err(format!("the file {path:?} is not a folder."));
        }
        // The read-only bit is the only one the machine of the box has
        // of its own.
        let readonly = letters.contains(&'R');
        let mut permissions = metadata.permissions();
        permissions.set_readonly(readonly);
        fs::set_permissions(path, permissions)
            .map_err(|error| format!("the file {path:?} cannot be changed: {error}"))?;
        Ok(format!(
            "the attributes of the file {path:?} are {}",
            letters.iter().collect::<String>()
        ))
    }

    fn file_times(&mut self, path: &str) -> Result<(i64, i64, i64), String> {
        let metadata =
            fs::metadata(path).map_err(|error| the_failure_of_the_machine(path, &error))?;
        let modified = millis_of(metadata.modified()).unwrap_or(0);
        // The machine that does not keep the time a file was made has
        // none: the time it was changed is the oldest it knows.
        let created = millis_of(metadata.created()).unwrap_or(modified);
        let accessed = millis_of(metadata.accessed()).unwrap_or(modified);
        Ok((created, modified, accessed))
    }

    fn set_file_times(
        &mut self,
        path: &str,
        created: Option<i64>,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<String, String> {
        // Measured on the binary of v2.0.19: the time of a
        // file that is not there is not a failure: nothing happens.
        let file = match fs::OpenOptions::new().write(true).open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(format!("the times of the file {path:?} are not changed"));
            }
            Err(error) => return Err(the_failure_of_the_machine(path, &error)),
        };
        let mut times = FileTimes::new();
        if let Some(created) = created {
            times = set_created(times, when_of(created))?;
        }
        if let Some(modified) = modified {
            times = times.set_modified(when_of(modified));
        }
        if let Some(accessed) = accessed {
            times = times.set_accessed(when_of(accessed));
        }
        file.set_times(times).map_err(|error| {
            format!("the times of the file {path:?} cannot be changed: {error}")
        })?;
        Ok(format!("the times of the file {path:?} are set"))
    }

    fn ini_read(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        let text = read_ini(path)?;
        // v2 reads the three of them with the same function: the value
        // of a key, the whole section, or the names of the sections.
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
        let (bytes, there) = match fs::read(path) {
            Ok(bytes) => (bytes, true),
            // A file that is not there is made.
            Err(_) => (Vec::new(), false),
        };
        let text = decode(&bytes);
        let ending = if ending.is_empty() {
            ending_of(&text)
        } else {
            ending
        };
        let written = write_key(&text, ending, section, key, value);
        let encoding = the_encoding_of_an_ini(&bytes, there, encoding);
        fs::write(path, encode_ini(&written, encoding))
            .map_err(|error| format!("the file {path:?} cannot be written: {error}"))?;
        Ok(format!("wrote the key {key:?} of the section {section:?}"))
    }

    fn ini_delete(&mut self, path: &str, section: &str, key: &str) -> Result<String, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            // A file that is not there has no key to take away.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(format!("the file {path:?} has no key {key:?}"));
            }
            Err(error) => return Err(format!("the file {path:?} cannot be read: {error}")),
        };
        let encoded = delete_ini_entry(&bytes, section, key, "");
        fs::write(path, encoded)
            .map_err(|error| format!("the file {path:?} cannot be written: {error}"))?;
        Ok(format!(
            "took the key {key:?} away from the section {section:?}"
        ))
    }

    fn recycle(&mut self, pattern: &str) -> Result<(), String> {
        // The trash of the desk is the one of the XDG specification, and the
        // reading of a pattern is the one of v2: measured on the binary of
        // v2.0.19, a file that is there goes away, a plain path
        // that is not there is "Failed", and a pattern that matches nothing is
        // not a failure.
        crate::trash::recycle(pattern)
    }

    fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
        // A Linux machine has one trash for the user, and not one for each
        // volume: the drive of the call names nothing to empty here.
        crate::trash::empty()
    }

    /// The resources of an executable file are the ones of the format of
    /// Windows: the box reads and writes the files of the machine, and it
    /// has no module whose resources it could name.
    fn resource_exists(
        &mut self,
        _path: &str,
        _name: &ahk::desktop::TheNameOfAResource,
        _kind: &ahk::desktop::TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<bool, String> {
        Err("this desktop has no module whose resources it can read".to_string())
    }

    fn resource_read(
        &mut self,
        _path: &str,
        _name: &ahk::desktop::TheNameOfAResource,
        _kind: &ahk::desktop::TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<ahk::desktop::TheResourceOfAFile, String> {
        Err("this desktop has no module whose resources it can read".to_string())
    }

    fn resource_write(
        &mut self,
        _path: &str,
        _name: &ahk::desktop::TheNameOfAResource,
        _kind: &ahk::desktop::TheNameOfAResource,
        _language: u16,
        _data: Option<&[u8]>,
    ) -> Result<bool, String> {
        Err("this desktop has no module whose resources it can write".to_string())
    }

    fn resource_discard(&mut self, _path: &str) -> Result<bool, String> {
        Err("this desktop has no module whose resources it can write".to_string())
    }

    fn create_shortcut(
        &mut self,
        target: &str,
        shortcut: &str,
        working_directory: &str,
        arguments: &str,
        description: &str,
        icon: &str,
        shortcut_key: &str,
        icon_number: i64,
        run_state: i64,
    ) -> Result<(), String> {
        // A shortcut on this platform is a `.desktop` file, which is what the
        // freedesktop specifications make of one. Standard fields use standard
        // freedesktop keys, while AHK-specific fields (`ShortcutKey`,
        // `IconNumber`, `RunState`) are preserved as `X-AHK-*` extension keys
        // so `FileGetShortcut` can round-trip them losslessly.
        let name = if description.is_empty() {
            target
        } else {
            description
        };
        let exec = if arguments.is_empty() {
            target.to_string()
        } else {
            format!("{target} {arguments}")
        };
        let mut text = String::new();
        text.push_str("[Desktop Entry]\n");
        text.push_str("Type=Application\n");
        text.push_str(&format!("Name={name}\n"));
        text.push_str(&format!("Exec={exec}\n"));
        if !working_directory.is_empty() {
            text.push_str(&format!("Path={working_directory}\n"));
        }
        if !icon.is_empty() {
            text.push_str(&format!("Icon={icon}\n"));
        }
        if !shortcut_key.is_empty() {
            text.push_str(&format!("X-AHK-ShortcutKey={shortcut_key}\n"));
        }
        if icon_number != 0 {
            text.push_str(&format!("X-AHK-IconNumber={icon_number}\n"));
        }
        if run_state != 0 {
            text.push_str(&format!("X-AHK-RunState={run_state}\n"));
        }
        text.push_str("Terminal=false\n");
        std::fs::write(shortcut, text).map_err(|error| error.to_string())?;
        // A `.desktop` file that is not executable is not a shortcut.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(metadata) = std::fs::metadata(shortcut) {
                let mut permissions = metadata.permissions();
                permissions.set_mode(0o755);
                let _ = std::fs::set_permissions(shortcut, permissions);
            }
        }
        Ok(())
    }

    fn full_path(&mut self, path: &str) -> Result<String, String> {
        // The full path of KeySharp is the one `Path.GetFullPath` answers:
        // an absolute path is the one it is, and a relative one is read
        // from the directory the run started in.
        let candidate = std::path::Path::new(path);
        if candidate.is_absolute() {
            return Ok(path.to_string());
        }
        std::env::current_dir()
            .map(|dir| dir.join(path).to_string_lossy().into_owned())
            .map_err(|error| error.to_string())
    }

    fn create_temp_file(&mut self) -> Result<String, String> {
        // An empty file in the temporary directory of the user, named so
        // that two calls in the same nanosecond still do not meet.
        let directory = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or(0);
        let path = directory.join(format!("ahk-{stamp}.tmp"));
        std::fs::File::create(&path).map_err(|error| error.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    }
    fn read_shortcut(&mut self, shortcut: &str) -> Result<ahk::desktop::TheShortcut, String> {
        // The inverse of create_shortcut: read the desktop file back. The
        // Exec line carries the target and the arguments together, split at
        // the first space outside quotes; v2 keeps them apart.
        let text = std::fs::read_to_string(shortcut)
            .map_err(|error| format!("the shortcut {shortcut} could not be read: {error}"))?;
        let mut name = String::new();
        let mut exec = String::new();
        let mut path = String::new();
        let mut icon = String::new();
        let mut icon_number = String::new();
        let mut run_state = String::new();
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("Name=") {
                name = value.to_string();
            } else if let Some(value) = line.strip_prefix("Exec=") {
                exec = value.to_string();
            } else if let Some(value) = line.strip_prefix("Path=") {
                path = value.to_string();
            } else if let Some(value) = line.strip_prefix("Icon=") {
                icon = value.to_string();
            } else if let Some(value) = line.strip_prefix("X-AHK-IconNumber=") {
                icon_number = value.to_string();
            } else if let Some(value) = line.strip_prefix("X-AHK-RunState=") {
                run_state = value.to_string();
            }
        }
        if exec.is_empty() {
            return Err(format!(
                "the shortcut {shortcut} has no Exec line, so it is not a shortcut this tree made"
            ));
        }
        // The arguments are everything after the first space of the Exec line.
        let (target, arguments) = match exec.split_once(' ') {
            Some((target, rest)) if !rest.is_empty() => (target.to_string(), rest.to_string()),
            _ => (exec, String::new()),
        };
        Ok((target, path, arguments, name, icon, icon_number, run_state))
    }
}

// -- the helpers -------------------------------------------------------------------

/// Where a copy of a file goes.
///
/// v2 copies a file into a folder that is there, keeping the name of the
/// file.
pub(crate) fn target_of(source: &Path, destination: &Path) -> PathBuf {
    if destination.is_dir() {
        match source.file_name() {
            Some(name) => destination.join(name),
            None => destination.to_path_buf(),
        }
    } else {
        destination.to_path_buf()
    }
}

/// Whether the target is the source or is inside it.
///
/// The paths are the ones that the machine gives, so that a folder that is
/// reached in two ways is seen as one.
pub(crate) fn is_inside(source: &Path, target: &Path) -> bool {
    let Ok(source) = source.canonicalize() else {
        return false;
    };
    let Ok(target) = target.canonicalize() else {
        return false;
    };
    target == source || target.starts_with(&source)
}

/// Move the contents of a folder into an existing destination folder (v1 `FileMoveDir` mode 2).
fn move_the_tree_into_the_folder(source: &Path, target: &Path) -> Result<(), String> {
    let source_text = source.to_string_lossy().into_owned();
    let entries =
        fs::read_dir(source).map_err(|error| the_failure_of_the_machine(&source_text, &error))?;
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
            } else if fs::rename(&child, &destination).is_err() {
                copy_tree(&child, &destination, true)?;
                fs::remove_dir_all(&child)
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
            if fs::rename(&child, &destination).is_err() {
                fs::copy(&child, &destination)
                    .map_err(|error| the_failure_of_the_machine(&child_text, &error))?;
                fs::remove_file(&child)
                    .map_err(|error| the_failure_of_the_machine(&child_text, &error))?;
            }
        }
    }
    Ok(())
}

/// The files of a folder, and the folders in it, copied into another.
///
/// The files that are already there are left alone unless the copy is
/// told to overwrite them.
pub(crate) fn copy_tree(source: &Path, target: &Path, overwrite: bool) -> Result<(), String> {
    // The folder that receives the copy is made first: the v2 makes the
    // destination of a DirCopy, and the files inside it are copied into it.
    fs::create_dir_all(target)
        .map_err(|error| format!("the folder {target:?} cannot be made: {error}"))?;
    let entries = fs::read_dir(source)
        .map_err(|error| format!("the folder {source:?} cannot be read: {error}"))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("the folder {source:?} cannot be read: {error}"))?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            fs::create_dir_all(&to)
                .map_err(|error| format!("the folder {to:?} cannot be made: {error}"))?;
            copy_tree(&from, &to, overwrite)?;
            continue;
        }
        if to.exists() && !overwrite {
            return Err(format!("the file {to:?} is there already."));
        }
        fs::copy(&from, &to)
            .map_err(|error| format!("the file {from:?} cannot be copied: {error}"))?;
    }
    Ok(())
}

/// The letters of the attributes of a file.
///
/// The order is the order of v2: the read-only one first, and the
/// folder last.
pub(crate) fn letters_of(metadata: &fs::Metadata) -> Vec<char> {
    let mut letters: Vec<char> = Vec::new();
    let readonly = metadata.permissions().readonly();
    if readonly {
        letters.push('R');
    }
    if metadata.is_dir() {
        letters.push('D');
    } else {
        // The archive bit is what a file carries on Windows, and the
        // machine of the box has no bit of its own for it. A file that is
        // read-only keeps it: v2 answers "RA" for one.
        letters.push('A');
    }
    letters
}

/// The folder of a pattern and the name of it.
///
/// The name is the last part of the path, and it is the part that may
/// carry the wildcards. The separators are the ones of the machine: a
/// slash everywhere, and a backslash on Windows as well.
pub(crate) fn split_the_pattern(pattern: &str) -> (String, String) {
    let at = pattern.rfind(|letter: char| letter == '/' || (cfg!(windows) && letter == '\\'));
    match at {
        Some(at) => (pattern[..at].to_string(), pattern[at + 1..].to_string()),
        None => (String::new(), pattern.to_string()),
    }
}

/// Put a letter of an attribute in the set, in the order of v2.
pub(crate) fn add(letters: &mut Vec<char>, letter: char) {
    if letters.contains(&letter) {
        return;
    }
    let at = letters.iter().position(|have| order(*have) > order(letter));
    match at {
        Some(at) => letters.insert(at, letter),
        None => letters.push(letter),
    }
}

/// The place of a letter of an attribute, the order of v2.
fn order(letter: char) -> u8 {
    match letter {
        'R' => 0,
        'A' => 1,
        'S' => 2,
        'H' => 3,
        'O' => 4,
        'T' => 5,
        'D' => 6,
        _ => 7,
    }
}

/// The operator of a group of attributes, and the letters of it.
pub(crate) fn split_group(group: &str) -> (Option<char>, String) {
    let mut letters = group.chars();
    match letters.next() {
        Some(operator @ ('+' | '-' | '^')) => (Some(operator), letters.as_str().to_string()),
        _ => (None, group.to_string()),
    }
}

/// The milliseconds since the epoch of a moment of the machine.
pub(crate) fn millis_of(when: std::io::Result<SystemTime>) -> Option<i64> {
    let when = when.ok()?;
    match when.duration_since(UNIX_EPOCH) {
        Ok(duration) => Some(duration.as_millis() as i64),
        Err(error) => Some(-(error.duration().as_millis() as i64)),
    }
}

/// A moment of the machine, from the milliseconds since the epoch.
pub(crate) fn when_of(millis: i64) -> SystemTime {
    if millis >= 0 {
        UNIX_EPOCH + Duration::from_millis(millis as u64)
    } else {
        UNIX_EPOCH - Duration::from_millis((-millis) as u64)
    }
}

/// The time a file was made.
///
/// The standard library writes it on Windows only: the filesystem of the
/// box has no way of changing it, and the box says so.
#[cfg(windows)]
pub(crate) fn set_created(times: FileTimes, when: SystemTime) -> Result<FileTimes, String> {
    use std::os::windows::fs::FileTimesExt;
    Ok(times.set_created(when))
}

#[cfg(not(windows))]
pub(crate) fn set_created(_times: FileTimes, _when: SystemTime) -> Result<FileTimes, String> {
    Err("the machine of this box cannot change the time a file was made.".to_string())
}

/// The text of an ini file.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the file of an ini
/// that is in Unicode is read in Unicode, and the file that is not is read
/// in the code page of the machine: the bytes of it are written back as
/// they were.
pub(crate) fn decode(bytes: &[u8]) -> String {
    let units = |pair: &[u8; 2]| u16::from_le_bytes(*pair);
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(units).collect();
        return String::from_utf16_lossy(&units);
    }
    decode_ansi(bytes)
}

/// The text of a file in the code page of the machine.
///
/// The code page is the one that the system answers for (`GetACP`), and
/// the conversion is the system's own; elsewhere it is CP1252, the page the
/// dialect was measured on.
fn decode_ansi(bytes: &[u8]) -> String {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetACP() -> u32;
            fn MultiByteToWideChar(
                code_page: u32,
                flags: u32,
                text: *const u8,
                text_len: i32,
                wide: *mut u16,
                wide_len: i32,
            ) -> i32;
        }
        // SAFETY: the bytes are a live slice for the length passed, and the
        // wide buffer is sized by the first call that asks for the size.
        unsafe {
            let page = GetACP();
            let len = bytes.len() as i32;
            let needed =
                MultiByteToWideChar(page, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0);
            if needed > 0 {
                let mut wide = vec![0u16; needed as usize];
                let written = MultiByteToWideChar(
                    page,
                    0,
                    bytes.as_ptr(),
                    len,
                    wide.as_mut_ptr(),
                    needed,
                );
                if written > 0 {
                    wide.truncate(written as usize);
                    return char::decode_utf16(wide)
                        .map(|result| result.unwrap_or('\u{FFFD}'))
                        .collect();
                }
            }
        }
        String::from_utf8_lossy(bytes).into_owned()
    }
    #[cfg(not(windows))]
    {
        bytes.iter().map(|&byte| the_character_of_ansi(byte)).collect()
    }
}

/// The bytes of a text in the code page of the machine.
///
/// The conversion is the system's own on Windows, and CP1252 elsewhere.
fn encode_ansi(text: &str) -> Vec<u8> {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetACP() -> u32;
            fn WideCharToMultiByte(
                code_page: u32,
                flags: u32,
                wide: *const u16,
                wide_len: i32,
                text: *mut u8,
                text_len: i32,
                default_char: *const u8,
                used_default: *mut bool,
            ) -> i32;
        }
        // SAFETY: the wide characters are a live slice for the length
        // passed, and the buffer is sized by the first call that asks for
        // the size.
        unsafe {
            let page = GetACP();
            let wide: Vec<u16> = text.encode_utf16().collect();
            let len = wide.len() as i32;
            let needed = WideCharToMultiByte(
                page,
                0,
                wide.as_ptr(),
                len,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
                std::ptr::null_mut(),
            );
            if needed > 0 {
                let mut out = vec![0u8; needed as usize];
                let written = WideCharToMultiByte(
                    page,
                    0,
                    wide.as_ptr(),
                    len,
                    out.as_mut_ptr(),
                    needed,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                );
                if written > 0 {
                    out.truncate(written as usize);
                    return out;
                }
            }
        }
        text.as_bytes().to_vec()
    }
    #[cfg(not(windows))]
    {
        text.chars().map(the_byte_of_ansi).collect()
    }
}

/// The letters of the CP1252 that the bytes of the high part of the table
/// carry.
#[cfg(not(windows))]
const THE_HIGH_LETTERS_OF_CP1252: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
    '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
    '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
    '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
    '\u{0153}', '\u{019D}', '\u{017E}', '\u{0178}',
];

/// The character of a byte of the CP1252.
#[cfg(not(windows))]
fn the_character_of_ansi(byte: u8) -> char {
    if !(0x80..0xA0).contains(&byte) {
        return char::from(byte);
    }
    THE_HIGH_LETTERS_OF_CP1252[(byte - 0x80) as usize]
}

/// The byte of a character of the CP1252.
#[cfg(not(windows))]
fn the_byte_of_ansi(character: char) -> u8 {
    let code = character as u32;
    if code < 0x80 || (0xA0..=0xFF).contains(&code) {
        return code as u8;
    }
    THE_HIGH_LETTERS_OF_CP1252
        .iter()
        .position(|&letter| letter == character)
        .map(|index| 0x80 + index as u8)
        .unwrap_or(b'?')
}

/// The bytes of an ini file, with the encoding that the script says.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 writes the file
/// of an ini in Unicode when the file is not there yet, and it keeps the
/// encoding that the file has when it is there.
pub(crate) fn encode_ini(text: &str, encoding: &str) -> Vec<u8> {
    if encoding != "UTF-16" {
        return encode_ansi(text);
    }
    let mut out = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// The encoding with which the file of an ini is written.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 writes the file
/// with the encoding that it has, and the file that is not there yet is made
/// in Unicode.
pub(crate) fn the_encoding_of_an_ini(bytes: &[u8], there: bool, _encoding: &str) -> &'static str {
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1 writes the
    // file with the encoding that it has, and the file that is not there
    // yet is made in Unicode. The file that is in Unicode is the one that
    // begins with the byte order mark of the little endian, and the file
    // that is not is in the code page of the machine.
    if !there || bytes.starts_with(&[0xFF, 0xFE]) {
        "UTF-16"
    } else {
        "ANSI"
    }
}

/// The text of an ini file, or the failure of v2 when it is not there.
pub(crate) fn read_ini(path: &str) -> Result<String, String> {
    match fs::read(path) {
        Ok(bytes) => Ok(decode(&bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(NOT_FOUND.to_string()),
        Err(error) => Err(format!("the file {path:?} cannot be read: {error}")),
    }
}

/// The failure of the machine, in the words of v2.
///
/// Measured on the binary of v2.0.19: the failure of the
/// machine is the code of the system in front of what it says: "(2) The
/// system cannot find the file specified.".
pub(crate) fn the_failure_of_the_machine(path: &str, error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => {
            // The file is not there, or the folder of it is not. An empty
            // path is a path that is not there: the machine answers the
            // path not found, and not the file not found.
            if path.is_empty() {
                return "(3) The system cannot find the path specified.".to_string();
            }
            let folder = Path::new(path).parent().unwrap_or(Path::new(""));
            if folder.as_os_str().is_empty() || folder.exists() {
                "(2) The system cannot find the file specified.".to_string()
            } else {
                "(3) The system cannot find the path specified.".to_string()
            }
        }
        std::io::ErrorKind::PermissionDenied => "(5) Access is denied.".to_string(),
        _ => {
            // A folder that is read is a folder that cannot be read.
            if Path::new(path).is_dir() {
                return "(5) Access is denied.".to_string();
            }
            match error.raw_os_error() {
                Some(code) => format!("({code}) {error}"),
                None => format!("({error})"),
            }
        }
    }
}

/// The end of the lines of a text.
///
/// The files of Windows end their lines with two characters, and the
/// files of the box with one: a file that is read and written again
/// keeps the way it was written.
pub(crate) fn ending_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// The lines of a section of an ini file, and where the section ends.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the reader of an ini
/// file does not find the section of a line that carries the quotes that
/// the FileAppend of the v1 writes: the `IniRead` of the section `T` of the
/// file `"[T]` answers "ERROR".
pub(crate) fn section_of(lines: &[String], section: &str) -> Option<(usize, usize)> {
    let mut start = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !(trimmed.starts_with('[') && trimmed.ends_with(']')) {
            continue;
        }
        let name = &trimmed[1..trimmed.len() - 1];
        match start {
            Some(start) => return Some((start, index)),
            None => {
                if name.eq_ignore_ascii_case(section) {
                    start = Some(index);
                }
            }
        }
    }
    start.map(|start| (start, lines.len()))
}

/// The value of a key of an ini file, or the failure when it is not there.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the reader of an ini
/// file reads the three ways of it: the value of a key, the whole content
/// of a section, or the names of the sections. The key that is not there
/// is the failure of the reader, and the default of the script is the
/// answer when the script gives one.
pub(crate) fn the_value_of_an_ini(
    text: &str,
    section: &str,
    key: &str,
    default: &str,
) -> Result<String, String> {
    let found = if section.is_empty() {
        Some(sections_of(text).join("\n"))
    } else if key.is_empty() {
        // Measured on the binary of AutoHotkey v1.1.37.02: the section that
        // is not there is the empty text, and not the failure of the reader;
        // multiple entries are separated by `\n`.
        Some(section_content(text, section, "\n").unwrap_or_default())
    } else {
        value_of(text, section, key)
    };
    match found {
        Some(value) => Ok(value),
        None => {
            if default.is_empty() {
                Err(NOT_FOUND.to_string())
            } else {
                Ok(default.to_string())
            }
        }
    }
}

/// Strip ASCII spaces/tabs and one matching pair of outer `"` or `'` quotes,
/// matching Win32 `GetPrivateProfileString` behavior.
fn unquote_ini_value(raw: &str) -> String {
    let trimmed = raw.trim_matches(|c| c == ' ' || c == '\t');
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

/// The value of a key of a section of an ini file.
pub(crate) fn value_of(text: &str, section: &str, key: &str) -> Option<String> {
    let lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    let (start, end) = section_of(&lines, section)?;
    for line in &lines[(start + 1)..end] {
        let trimmed = line.trim();
        if trimmed.starts_with(';') {
            continue;
        }
        let Some((name, value)) = trimmed.split_once('=') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case(key) {
            return Some(unquote_ini_value(value));
        }
    }
    None
}

/// The content of a section of an ini file, without its comments.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 and v2.0.33: the content
/// of a section does not carry comments or empty lines, trims spaces/tabs
/// around values while keeping quotes intact, and joins lines with the file's
/// line ending.
pub(crate) fn section_content(text: &str, section: &str, ending: &str) -> Option<String> {
    let lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    let (start, end) = section_of(&lines, section)?;
    let content: Vec<String> = lines[(start + 1)..end]
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with(';'))
        .map(|line| match line.split_once('=') {
            Some((name, value)) => format!(
                "{}={}",
                name.trim_end_matches([' ', '\t']),
                value.trim_matches([' ', '\t'])
            ),
            None => line.to_string(),
        })
        .collect();
    Some(content.join(ending))
}

/// The names of the sections of an ini file.
pub(crate) fn sections_of(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                Some(trimmed[1..trimmed.len() - 1].to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Whether the line of an ini file is the line of a key.
///
/// The line of a key is the line that has the name of the key and the value
/// of it, with the equal sign between the two.
fn is_the_key_of_a_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with(';') || trimmed.starts_with('[') {
        return false;
    }
    trimmed.contains('=')
}

/// The text of an ini file with a key of it written.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the writer of an ini
/// file does not find the section of a line that carries the quotes that
/// the FileAppend of the v1 writes: the key of the section `S` of the file
/// `"[S]` is written in a new section at the end of the file. The key that
/// is new goes after the last key of the section, and the empty lines that
/// close the section stay after it.
pub(crate) fn delete_ini_entry(
    bytes: &[u8],
    section: &str,
    key: &str,
    default_encoding: &str,
) -> Vec<u8> {
    let text = decode(bytes);
    let ending = ending_of(&text);
    let mut lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    if let Some((start, end)) = section_of(&lines, section) {
        if key.is_empty() {
            lines.drain(start..end);
        } else {
            let mut key_at = None;
            for (offset, line) in lines[(start + 1)..end].iter().enumerate() {
                if let Some((name, _)) = line.split_once('=')
                    && name.trim().eq_ignore_ascii_case(key)
                {
                    key_at = Some(start + 1 + offset);
                    break;
                }
            }
            if let Some(index) = key_at {
                lines.remove(index);
            }
        }
    }
    let mut written = lines.join(ending);
    if !written.is_empty() {
        written.push_str(ending);
    }
    let encoding = the_encoding_of_an_ini(bytes, true, default_encoding);
    encode_ini(&written, encoding)
}

pub(crate) fn write_key(text: &str, ending: &str, section: &str, key: &str, value: &str) -> String {
    let lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    if key.is_empty() {
        let mut section_body = String::new();
        for entry in value.split('\n') {
            let trimmed = entry.strip_suffix('\r').unwrap_or(entry);
            section_body.push_str(trimmed);
            section_body.push_str(ending);
        }
        let mut written = String::new();
        match section_of(&lines, section) {
            Some((start, end)) => {
                for line in &lines[..=start] {
                    written.push_str(line);
                }
                if !written.is_empty() && !written.ends_with('\n') {
                    written.push_str(ending);
                }
                written.push_str(&section_body);
                for line in &lines[end..] {
                    written.push_str(line);
                }
            }
            None => {
                for line in &lines {
                    written.push_str(line);
                }
                if !written.is_empty() && !written.ends_with('\n') {
                    written.push_str(ending);
                }
                written.push_str(&format!("[{section}]{ending}"));
                written.push_str(&section_body);
            }
        }
        return written;
    }
    let pair = format!("{key}={value}");
    // The line that is written again, the place where the line that is new
    // goes, and whether the line that is new is the header of a section
    // that the file does not have.
    let mut written_at = None;
    let mut inserted_at = None;
    let mut with_a_header = false;
    match section_of(&lines, section) {
        Some((start, end)) => {
            let mut key_at = None;
            for (offset, line) in lines[(start + 1)..end].iter().enumerate() {
                let trimmed = line.trim();
                if let Some((name, _)) = trimmed.split_once('=')
                    && name.trim().eq_ignore_ascii_case(key) {
                        key_at = Some(start + 1 + offset);
                        break;
                    }
            }
            match key_at {
                Some(index) => written_at = Some(index),
                None => {
                    // Measured on the binary of AutoHotkey v1.1.37.02: the key
                    // that is new goes after the last key of the section, and
                    // the lines that close the section stay after it.
                    let mut at = end;
                    while at > start + 1 && !is_the_key_of_a_line(&lines[at - 1]) {
                        at -= 1;
                    }
                    inserted_at = Some(at);
                }
            }
        }
        None => {
            // Measured on the binary of AutoHotkey v1.1.37.02: the writer of
            // an ini file does not find the section of a line that carries the
            // quotes that the FileAppend of the v1 writes: the key of the
            // section `S` of the file `"[S]` is written in a new section at
            // the end of the file.
            inserted_at = Some(lines.len());
            with_a_header = true;
        }
    }
    let mut written = String::new();
    for (index, line) in lines.iter().enumerate() {
        if inserted_at == Some(index) {
            if with_a_header {
                written.push_str(&format!("[{section}]"));
                written.push_str(ending);
            }
            written.push_str(&pair);
            written.push_str(ending);
        }
        if written_at == Some(index) {
            written.push_str(&pair);
            written.push_str(ending);
            continue;
        }
        written.push_str(line);
    }
    if inserted_at == Some(lines.len()) {
        // The new section begins in a line of its own: the line that the
        // file has before it ends with the ending of the writer.
        if !written.is_empty() && !written.ends_with('\n') {
            written.push_str(ending);
        }
        if with_a_header {
            written.push_str(&format!("[{section}]"));
            written.push_str(ending);
        }
        written.push_str(&pair);
        written.push_str(ending);
    }
    written
}

/// The lines of a text, the way v2 counts them.
///
/// Measured on the binary of v2.0.19: the linefeed, the
/// carriage return and the two together end a line. A file that ends with
/// an ending has no empty line at its end, and a file that ends with two
/// of them has one.
pub(crate) fn the_lines_of(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                lines.push(current.clone());
                current.clear();
            }
            '\n' => {
                lines.push(current.clone());
                current.clear();
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// The path of a file, in the form the machine writes it.
///
/// Measured on the binary of v2.0.19: `TraySetIcon` puts the
/// icon of the script, and `A_IconFile` answers the path of it in the
/// canonical form of the machine -- "C:\WINDOWS\System32\SHELL32.dll" for
/// the shell32.dll that the script wrote in another case.
///
/// The canonical form is the absolute path, and the drive of it is written
/// in upper case, the way Windows writes it. The links of the path are not
/// followed: the path is the one the machine would open.
pub fn canonical_path(path: &str) -> Result<String, String> {
    let absolute = std::path::absolute(path).map_err(|error| error.to_string())?;
    let mut text = absolute.to_string_lossy().into_owned();
    // The drive of a path of Windows is written in upper case.
    let mut letters = text.chars();
    if let (Some(drive), Some(':')) = (letters.next(), letters.next())
        && drive.is_ascii_alphabetic() {
            text = format!("{}{}{}", drive.to_ascii_uppercase(), ':', &text[2..]);
        }
    Ok(text)
}

/// The short path of a path on the box.
///
/// The volume of the box keeps the name that was written for an entry and
/// makes no 8.3 name of it: measured on a Linux volume, the folder of
/// "a long folder name" has the entry "a long folder name" and no
/// "ALONGF~1". The short form of a component of a path is therefore the
/// component, and the short path of the path is the path -- the answer the
/// machine of Windows gives for a volume that makes no short name, which the
/// test `the_short_path_of_a_file_is_the_one_of_the_machine` of the Windows
/// backend carries.
///
/// The machine is asked whether the path names an entry: a path that names
/// none is the failure of the machine, with the code of the system, and not
/// a path the tree makes up. The path is read the way the machine reads it,
/// relative to the directory the run is in.
pub fn short_path_of(path: &str) -> Result<String, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(path.to_string()),
        Err(error) => Err(the_failure_of_the_machine(path, &error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahk::desktop::Files;

    /// A folder of its own for the case, in the temporary directory of
    /// the machine.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ahk-box-files-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder of the case");
        folder
    }

    /// A file of the case, with something in it.
    fn file_of(folder: &Path, name: &str) -> String {
        let path = folder.join(name);
        fs::write(&path, "hello").expect("the file of the case");
        path.to_string_lossy().to_string()
    }

    #[test]
    fn a_copy_of_a_file_leaves_the_original_behind() {
        let folder = scratch("copy");
        let from = file_of(&folder, "a.txt");
        let to = folder.join("b.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.copy_file(&from, &to, false);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(Path::new(&from).is_file());
        assert_eq!(fs::read_to_string(&to).expect("the copy"), "hello");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_copy_refuses_to_overwrite_without_the_flag() {
        let folder = scratch("copy-overwrite");
        let from = file_of(&folder, "a.txt");
        let to = file_of(&folder, "b.txt");
        let mut desktop = LabDesktop::new();
        let answer = desktop.copy_file(&from, &to, false);
        assert!(answer.is_err());
        assert_eq!(fs::read_to_string(&to).expect("the file"), "hello");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_copy_overwrites_with_the_flag() {
        let folder = scratch("copy-overwrite-yes");
        let from = file_of(&folder, "a.txt");
        let to = file_of(&folder, "b.txt");
        fs::write(&to, "older").expect("the file");
        let mut desktop = LabDesktop::new();
        let answer = desktop.copy_file(&from, &to, true);
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(fs::read_to_string(&to).expect("the file"), "hello");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_copy_of_a_file_that_is_not_there_fails() {
        let folder = scratch("copy-missing");
        let from = folder.join("nope.txt").to_string_lossy().to_string();
        let to = folder.join("b.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        assert!(desktop.copy_file(&from, &to, false).is_err());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_failure_of_a_copy_is_the_failure_of_v2() {
        // Measured on the binary of v2.0.19: the copy that
        // does not happen fails with "Failed", and the dialect does not
        // say what went wrong.
        let folder = scratch("copy-failed");
        let from = folder.join("nope.txt").to_string_lossy().to_string();
        let to = folder.join("b.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        assert_eq!(
            desktop.copy_file(&from, &to, false),
            Err("Failed".to_string())
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_lines_of_a_file_are_the_lines_of_v2() {
        // Measured on the binary of v2.0.19: the linefeed,
        // the carriage return and the two together end a line, and a file
        // that ends with an ending has no empty line at its end.
        assert_eq!(the_lines_of("one\r\ntwo\r\n"), vec!["one", "two"]);
        assert_eq!(the_lines_of("one\r\ntwo"), vec!["one", "two"]);
        assert_eq!(the_lines_of("one\r\n\r\n"), vec!["one", ""]);
        assert_eq!(the_lines_of("one\r\n"), vec!["one"]);
        assert_eq!(the_lines_of("one"), vec!["one"]);
        assert_eq!(the_lines_of("one\rtwo\r"), vec!["one", "two"]);
        assert!(the_lines_of("").is_empty());
    }

    #[test]
    fn the_file_of_the_machine_has_the_lines_that_v2_sees() {
        let folder = scratch("read-lines");
        let path = folder.join("lines.txt");
        fs::write(&path, "one\r\ntwo\r\n").expect("the file of the case");
        let mut desktop = LabDesktop::new();
        let lines = desktop
            .read_file(&path.to_string_lossy())
            .expect("the lines");
        assert_eq!(lines, vec!["one".to_string(), "two".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_copy_of_a_folder_into_itself_fails() {
        // Measured on the binary of v2.0.19: the copy of a
        // folder into itself fails with "Failed", and the folder that was
        // made is there all the same.
        let folder = scratch("copy-into-itself");
        let source = folder.join("src");
        fs::create_dir_all(&source).expect("the folder of the case");
        fs::write(source.join("inner.txt"), "hello").expect("the file of the case");
        let target = source.join("made");
        let mut desktop = LabDesktop::new();
        assert_eq!(
            desktop.copy_dir(&source.to_string_lossy(), &target.to_string_lossy(), false),
            Err("Failed".to_string())
        );
        assert!(target.is_dir(), "the folder that was made is there");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_failure_of_the_machine_carries_the_code_of_the_system() {
        // Measured on the binary of v2.0.19: the failure of
        // the machine is the code of the system in front of what it says.
        let folder = scratch("delete-missing");
        let path = folder.join("nope.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        assert_eq!(
            desktop.delete_file(&path),
            Err("(2) The system cannot find the file specified.".to_string())
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_delete_of_a_folder_that_is_not_empty_fails() {
        // Measured on the binary of v2.0.19: the delete of a
        // folder of v2 does not take the contents of it with it.
        let folder = scratch("dir-delete-full");
        let with = folder.join("with");
        fs::create_dir_all(&with).expect("the folder of the case");
        fs::write(with.join("inner.txt"), "hello").expect("the file of the case");
        let mut desktop = LabDesktop::new();
        assert_eq!(
            desktop.dir_delete(&with.to_string_lossy(), false),
            Err("Failed".to_string())
        );
        assert!(with.is_dir(), "the folder is still there");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_delete_of_a_folder_with_the_recursion_takes_the_contents_with_it() {
        // Measured on the binary of v2.0.19: the second
        // parameter of the delete of a folder is the recursion.
        let folder = scratch("dir-delete-recurse");
        let with = folder.join("with");
        fs::create_dir_all(&with).expect("the folder of the case");
        fs::write(with.join("inner.txt"), "hello").expect("the file of the case");
        let mut desktop = LabDesktop::new();
        let answer = desktop.dir_delete(&with.to_string_lossy(), true);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(!with.exists(), "the folder is gone");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_attributes_of_a_file_that_is_not_there_are_not_a_failure() {
        // Measured on the binary of v2.0.19: the attributes
        // of a file that is not there are not a failure: nothing happens.
        let folder = scratch("attributes-missing");
        let path = folder.join("nope.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.set_file_attributes(&path, &["+R".to_string()]);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(!Path::new(&path).exists(), "the file was not made");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_time_of_a_file_that_is_not_there_is_not_a_failure() {
        let folder = scratch("times-missing");
        let path = folder.join("nope.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.set_file_times(&path, None, Some(1577836800000), None);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(!Path::new(&path).exists(), "the file was not made");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_move_takes_the_file_away() {
        let folder = scratch("move");
        let from = file_of(&folder, "a.txt");
        let to = folder.join("b.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.move_file(&from, &to, false);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(!Path::new(&from).exists());
        assert_eq!(fs::read_to_string(&to).expect("the file"), "hello");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_move_refuses_to_overwrite_without_the_flag() {
        let folder = scratch("move-overwrite");
        let from = file_of(&folder, "a.txt");
        let to = file_of(&folder, "b.txt");
        let mut desktop = LabDesktop::new();
        assert!(desktop.move_file(&from, &to, false).is_err());
        assert!(Path::new(&from).exists());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_copy_of_a_folder_carries_the_files_in_it() {
        let folder = scratch("copy-folder");
        let source = folder.join("source");
        fs::create_dir_all(source.join("inner")).expect("the folder of the case");
        fs::write(source.join("one.txt"), "one").expect("the file of the case");
        fs::write(source.join("inner/two.txt"), "two").expect("the file of the case");
        let target = folder.join("target");
        let mut desktop = LabDesktop::new();
        let answer = desktop.copy_dir(&source.to_string_lossy(), &target.to_string_lossy(), false);
        assert!(answer.is_ok(), "{answer:?}");
        // v2 copies the contents of the folder, not the folder itself.
        assert!(target.join("one.txt").is_file());
        assert!(target.join("inner/two.txt").is_file());
        assert!(!target.join("source").exists());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_copy_of_a_folder_refuses_a_folder_that_is_there() {
        let folder = scratch("copy-folder-there");
        let source = folder.join("source");
        fs::create_dir_all(&source).expect("the folder of the case");
        fs::write(source.join("one.txt"), "one").expect("the file of the case");
        let target = folder.join("target");
        fs::create_dir_all(&target).expect("the folder of the case");
        let mut desktop = LabDesktop::new();
        let answer = desktop.copy_dir(&source.to_string_lossy(), &target.to_string_lossy(), false);
        assert!(answer.is_err());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_move_of_a_folder_takes_the_folder_away() {
        let folder = scratch("move-folder");
        let source = folder.join("source");
        fs::create_dir_all(&source).expect("the folder of the case");
        fs::write(source.join("one.txt"), "one").expect("the file of the case");
        let target = folder.join("moved");
        let mut desktop = LabDesktop::new();
        let answer = desktop.move_dir(&source.to_string_lossy(), &target.to_string_lossy(), false);
        assert!(answer.is_ok(), "{answer:?}");
        assert!(!source.exists());
        assert!(target.join("one.txt").is_file());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_attributes_of_a_file_are_the_letters_of_v2() {
        let folder = scratch("attrib");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let answer = desktop.file_attributes(&path).expect("the attributes");
        assert_eq!(answer, vec!["A".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_attributes_of_a_folder_carry_the_letter_d() {
        let folder = scratch("attrib-folder");
        let path = folder.to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.file_attributes(&path).expect("the attributes");
        assert_eq!(answer, vec!["D".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_read_only_attribute_is_turned_on_and_off() {
        let folder = scratch("attrib-set");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let answer = desktop.set_file_attributes(&path, &["+R".to_string()]);
        assert!(answer.is_ok(), "{answer:?}");
        // Measured on the binary of v2.0.19: a file that is
        // read-only keeps the archive bit, and v2 answers "RA".
        assert_eq!(
            desktop.file_attributes(&path).expect("the attributes"),
            vec!["R".to_string(), "A".to_string()]
        );
        let answer = desktop.set_file_attributes(&path, &["-R".to_string()]);
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(
            desktop.file_attributes(&path).expect("the attributes"),
            vec!["A".to_string()]
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_pattern_answers_the_first_entry_that_matches() {
        // Measured on the binary of v2.0.19: the pattern
        // may carry the wildcards, and the answer is the attributes of
        // the first entry that matches, in the order of the names.
        let folder = scratch("pattern");
        file_of(&folder, "b.txt");
        file_of(&folder, "a.txt");
        let pattern = folder.join("*.txt").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop
            .attributes_of_the_pattern(&pattern, "")
            .expect("the attributes");
        assert_eq!(answer, vec!["A".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_pattern_of_a_folder_skips_the_files() {
        let folder = scratch("pattern-folder");
        file_of(&folder, "a.txt");
        fs::create_dir_all(folder.join("sub")).expect("the folder of the case");
        let pattern = folder.join("*").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        // The file comes first in the order of the names, and it is not a
        // folder: the mode "D" skips it, and the folder answers.
        let answer = desktop
            .attributes_of_the_pattern(&pattern, "D")
            .expect("the attributes");
        assert_eq!(answer, vec!["D".to_string()]);
        // Without the mode, the file is the one that answers.
        let answer = desktop
            .attributes_of_the_pattern(&pattern, "")
            .expect("the attributes");
        assert_eq!(answer, vec!["A".to_string()]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_pattern_that_matches_nothing_answers_nothing() {
        let folder = scratch("pattern-empty");
        let pattern = folder.join("*.nope").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop
            .attributes_of_the_pattern(&pattern, "")
            .expect("the attributes");
        assert!(answer.is_empty(), "{answer:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_attribute_the_machine_has_not_is_refused() {
        let folder = scratch("attrib-missing");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let answer = desktop.set_file_attributes(&path, &["+H".to_string()]);
        assert!(answer.is_err());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_times_of_a_file_are_the_milliseconds_since_the_epoch() {
        let folder = scratch("times");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let (created, modified, accessed) = desktop.file_times(&path).expect("the times");
        // The file was made a moment ago: the time is after the year
        // two thousand, in the milliseconds since the epoch.
        assert!(created > 1_577_836_800_000, "{created}");
        assert!(modified > 0);
        assert!(accessed > 0);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_times_of_a_file_can_be_changed() {
        let folder = scratch("times-set");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let when = 1_577_836_800_000;
        let answer = desktop.set_file_times(&path, None, Some(when), None);
        assert!(answer.is_ok(), "{answer:?}");
        let (_, modified, _) = desktop.file_times(&path).expect("the times");
        // The file system keeps the time to the second, and the two
        // times are the same moment.
        assert!((modified - when).abs() < 2000, "{modified}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_time_a_file_was_made_is_changed_where_the_machine_can() {
        let folder = scratch("times-created");
        let path = file_of(&folder, "a.txt");
        let mut desktop = LabDesktop::new();
        let when = 1_577_836_800_000;
        let answer = desktop.set_file_times(&path, Some(when), None, None);
        // The standard library writes the time a file was made on
        // Windows only: the machine of the box says so elsewhere.
        #[cfg(windows)]
        assert!(answer.is_ok(), "{answer:?}");
        #[cfg(not(windows))]
        assert_eq!(
            answer,
            Err("the machine of this box cannot change the time a file was made.".to_string())
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_ini_file_is_written_and_read() {
        let folder = scratch("ini");
        let path = folder.join("a.ini").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        let answer = desktop.ini_write(&path, "Sec", "Key", "the value");
        assert!(answer.is_ok(), "{answer:?}");
        let read = desktop
            .ini_read(&path, "Sec", "Key", "")
            .expect("the value");
        assert_eq!(read, "the value");
        // The file is the one of Windows: it is in Unicode, and it has a
        // section in brackets, and a key with an equal sign.
        let bytes = fs::read(&path).expect("the file");
        assert_eq!(&bytes[..2], &[0xFF, 0xFE], "{bytes:?}");
        let text = String::from_utf16_lossy(
            &bytes[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect::<Vec<u16>>(),
        );
        assert!(text.contains("[Sec]"), "{text:?}");
        assert!(text.contains("Key=the value"), "{text:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_key_that_is_not_in_the_ini_file_answers_with_the_default() {
        let folder = scratch("ini-default");
        let path = folder.join("a.ini").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        desktop
            .ini_write(&path, "Sec", "Key", "the value")
            .expect("the write");
        let read = desktop
            .ini_read(&path, "Sec", "Nope", "fallback")
            .expect("the value");
        assert_eq!(read, "fallback");
        // Without a default the key that is not there is the failure of
        // v2.
        let answer = desktop.ini_read(&path, "Sec", "Nope", "");
        assert_eq!(answer, Err(NOT_FOUND.to_string()));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_key_is_taken_away_from_an_ini_file() {
        let folder = scratch("ini-delete");
        let path = folder.join("a.ini").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        desktop
            .ini_write(&path, "Sec", "Key", "the value")
            .expect("the write");
        desktop
            .ini_write(&path, "Sec", "Other", "another")
            .expect("the write");
        let answer = desktop.ini_delete(&path, "Sec", "Key");
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(
            desktop
                .ini_read(&path, "Sec", "Key", "gone")
                .expect("the value"),
            "gone"
        );
        assert_eq!(
            desktop
                .ini_read(&path, "Sec", "Other", "")
                .expect("the value"),
            "another"
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_ini_file_of_v2_is_read() {
        let folder = scratch("ini-utf16");
        let path = folder.join("a.ini");
        // The file that v2 writes: UTF-16 with a byte order mark.
        let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
        for letter in "[Sec]\r\nKey=the value\r\n".encode_utf16() {
            bytes.extend_from_slice(&letter.to_le_bytes());
        }
        fs::write(&path, bytes).expect("the file of the case");
        let mut desktop = LabDesktop::new();
        let read = desktop
            .ini_read(&path.to_string_lossy(), "Sec", "Key", "")
            .expect("the value");
        assert_eq!(read, "the value");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_sections_of_an_ini_file_are_read() {
        let folder = scratch("ini-sections");
        let path = folder.join("a.ini").to_string_lossy().to_string();
        let mut desktop = LabDesktop::new();
        desktop
            .ini_write(&path, "One", "Key", "a")
            .expect("the write");
        desktop
            .ini_write(&path, "Two", "Key", "b")
            .expect("the write");
        let sections = desktop.ini_read(&path, "", "", "").expect("the sections");
        assert_eq!(sections, "One\nTwo");
        let _ = fs::remove_dir_all(&folder);
    }

    /// The order of the files of a folder is the order of the name with
    /// the case taken away, and the names are compared byte-wise.
    /// Measured on the binary of v2.0.19.
    #[test]
    fn the_files_of_a_folder_come_in_the_order_of_v2() {
        let folder = scratch("order");
        for name in [
            "b.txt", "A.txt", "a1.txt", "ab.txt", "a_b.txt", "10.txt", "2.txt",
        ] {
            file_of(&folder, name);
        }
        let mut desktop = LabDesktop::new();
        let files = desktop
            .list_files(&folder.to_string_lossy(), "*", "")
            .expect("the files of the folder");
        let names: Vec<String> = files
            .iter()
            .map(|file| {
                Path::new(file)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                "10.txt", "2.txt", "A.txt", "a1.txt", "ab.txt", "a_b.txt", "b.txt"
            ]
        );
        let _ = fs::remove_dir_all(&folder);
    }

    /// The pattern of a loop over the files is a path: the folder of it is
    /// where the files are, and the rest of it is the name.
    /// Measured on the binary of v2.0.19.
    #[test]
    fn the_pattern_of_the_files_is_a_path() {
        let folder = scratch("pattern-path");
        let sub = folder.join("sub");
        fs::create_dir_all(&sub).expect("the subfolder");
        file_of(&folder, "a.txt");
        file_of(&sub, "b.txt");
        let mut desktop = LabDesktop::new();
        let separator = std::path::MAIN_SEPARATOR;
        let pattern = format!("{}{separator}sub{separator}*", folder.to_string_lossy());
        let files = desktop
            .list_files(&folder.to_string_lossy(), &pattern, "")
            .expect("the files of the folder");
        assert_eq!(files.len(), 1);
        assert!(files[0].ends_with("b.txt"), "{files:?}");
        let _ = fs::remove_dir_all(&folder);
    }

    /// The mode of the loop of the files is a set of letters.
    ///
    /// Measured on the binary of AutoHotkey v2.0.19: the "D"
    /// gives the folders, the "K" gives them too, the "F" and the "V" give the
    /// files, and the "FD" gives the two of them.
    #[test]
    fn the_mode_of_the_loop_of_the_files_is_a_set_of_letters() {
        let folder = scratch("modes");
        let sub = folder.join("sub");
        fs::create_dir_all(&sub).expect("the subfolder");
        file_of(&folder, "a.txt");
        file_of(&sub, "b.txt");
        let mut desktop = LabDesktop::new();
        let mut names = |mode: &str| {
            let files = desktop
                .list_files(&folder.to_string_lossy(), "*", mode)
                .expect("the files of the folder");
            files
                .iter()
                .map(|file| {
                    Path::new(file)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                })
                .collect::<Vec<String>>()
        };
        assert_eq!(names("D"), vec!["sub"]);
        assert_eq!(names("K"), vec!["sub"]);
        assert_eq!(names("F"), vec!["a.txt"]);
        assert_eq!(names("V"), vec!["a.txt"]);
        assert_eq!(names("FD"), vec!["a.txt", "sub"]);
        assert_eq!(names(""), vec!["a.txt"]);
        let _ = fs::remove_dir_all(&folder);
    }

    /// The key that is new goes after the last key of the section.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// key that the section does not have writes the key after the last key
    /// of the section, and the empty lines that close the section stay after
    /// it.
    #[test]
    fn the_new_key_of_an_ini_file_goes_after_the_last_key_of_the_section() {
        let text = "[S]\r\nE1=one\r\n; a comment\r\n";
        assert_eq!(
            write_key(text, "\r\n", "S", "E2", "two"),
            "[S]\r\nE1=one\r\nE2=two\r\n; a comment\r\n"
        );
    }

    /// The writer of an ini file keeps the ending of the lines that it does
    /// not write.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// key in a file whose lines end with a linefeed keeps the linefeeds of
    /// the lines that it does not write, and the line that it writes ends
    /// with a carriage return and a linefeed.
    #[test]
    fn the_writer_of_an_ini_file_keeps_the_ending_of_the_lines_that_it_does_not_write() {
        let text = "[S]\nE1=one\n\n[T]\nT1=two\n";
        assert_eq!(
            write_key(text, "\r\n", "S", "E2", "two"),
            "[S]\nE1=one\nE2=two\r\n\n[T]\nT1=two\n"
        );
    }

    /// The writer of an ini file does not find the section of a line that
    /// carries the quotes.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// key of the section `T` of the file `"[T]` writes the key in a new
    /// section at the end of the file: the writer of the v1 does not take the
    /// quotes away, and the reader of the v1 does not either.
    #[test]
    fn the_writer_of_an_ini_file_does_not_find_a_quoted_section() {
        let text = "\"[S]\r\nE1=one\r\n\"[T]\r\nT1=two\r\n\"";
        assert_eq!(
            write_key(text, "\r\n", "T", "T2", "three"),
            "\"[S]\r\nE1=one\r\n\"[T]\r\nT1=two\r\n\"\r\n[T]\r\nT2=three\r\n"
        );
    }

    /// The reader of an ini file does not find the section of a line that
    /// carries the quotes.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniRead` of the
    /// section `T` of the file `"[T]` answers "ERROR": the reader of the v1
    /// does not take the quotes away.
    #[test]
    fn the_reader_of_an_ini_file_does_not_find_a_quoted_section() {
        let text = "\"[S]\r\nE1=one\r\n\"[T]\r\nT1=two\r\n\"";
        assert_eq!(value_of(text, "T", "T1"), None);
        assert_eq!(value_of(text, "S", "E1"), None);
    }

    #[test]
    fn ini_reader_trims_and_strips_matching_outer_quotes_like_win32() {
        let text = "[S]\n\
k1 =   spaced  \t\n\
k2 = \"dq\"\n\
k3 = 'sq'\n\
k4 =  \"outer\" \n\
k5 = \"\"double\"\"\n\
k6 = \"mismatch\n\
k7 = a'b\n";
        assert_eq!(value_of(text, "S", "k1").as_deref(), Some("spaced"));
        assert_eq!(value_of(text, "S", "k2").as_deref(), Some("dq"));
        assert_eq!(value_of(text, "S", "k3").as_deref(), Some("sq"));
        assert_eq!(value_of(text, "S", "k4").as_deref(), Some("outer"));
        assert_eq!(value_of(text, "S", "k5").as_deref(), Some("\"double\""));
        assert_eq!(value_of(text, "S", "k6").as_deref(), Some("\"mismatch"));
        assert_eq!(value_of(text, "S", "k7").as_deref(), Some("a'b"));
        assert_eq!(
            section_content(text, "S", ";").as_deref(),
            Some("k1=spaced;k2=\"dq\";k3='sq';k4=\"outer\";k5=\"\"double\"\";k6=\"mismatch;k7=a'b")
        );
    }

    /// The section that is not there is the empty text.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniRead` of a
    /// section that is not there, without a key, answers the empty text, and
    /// not the failure of the reader.
    #[test]
    fn the_section_of_an_ini_file_that_is_not_there_is_the_empty_text() {
        let text = "[S]\r\nE1=one\r\n";
        assert_eq!(
            the_value_of_an_ini(text, "T", "", ""),
            Ok(String::new())
        );
    }

    /// The key that is not there is the failure of the reader.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniRead` of a
    /// key that is not there answers "ERROR", and the default of the script
    /// is the answer when the script gives one.
    #[test]
    fn the_key_of_an_ini_file_that_is_not_there_is_the_failure_of_the_reader() {
        let text = "[S]\r\nE1=one\r\n";
        assert!(the_value_of_an_ini(text, "S", "E2", "").is_err());
        assert_eq!(
            the_value_of_an_ini(text, "S", "E2", "the default"),
            Ok("the default".to_string())
        );
        assert_eq!(
            the_value_of_an_ini(text, "S", "E1", ""),
            Ok("one".to_string())
        );
    }

    /// The reader of an ini file reads the names of the sections.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniRead` of a
    /// file without a section answers the names of the sections, separated by
    /// the end of the lines of the file.
    #[test]
    fn the_names_of_the_sections_of_an_ini_file_are_read() {
        let text = "[S]\r\nE1=one\r\n[T]\r\nT1=two\r\n";
        assert_eq!(
            the_value_of_an_ini(text, "", "", ""),
            Ok("S\nT".to_string())
        );
    }

    /// The file of an ini that is not there yet is made in Unicode.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// file that is not there makes it in Unicode, and the file that is there
    /// keeps the encoding that it has.
    #[test]
    fn the_file_of_an_ini_that_is_not_there_yet_is_made_in_unicode() {
        assert_eq!(the_encoding_of_an_ini(&[], false, "UTF-16"), "UTF-16");
        assert_eq!(
            the_encoding_of_an_ini(&[0xFF, 0xFE, 0x5B, 0x00], true, "UTF-16"),
            "UTF-16"
        );
        // The file that is not in Unicode is in the code page of the machine,
        // and the file that is not there yet is made in Unicode whatever the
        // dialect of the script is.
        assert_eq!(the_encoding_of_an_ini(b"[S]\r\n", true, "UTF-16"), "ANSI");
        assert_eq!(the_encoding_of_an_ini(b"[S]\r\n", true, "UTF-8"), "ANSI");
        assert_eq!(the_encoding_of_an_ini(&[], false, "UTF-8"), "UTF-16");
    }

    /// The writer of an ini file keeps the encoding of the file that is
    /// there, and the bytes of the text that was there are the bytes that
    /// were there.
    ///
    /// Measured on the binary of AutoHotkey v1.1.37.02: the `IniWrite` of a
    /// key in a file that is in the code page of the machine keeps the file
    /// in that code page.
    #[test]
    fn the_writer_of_an_ini_file_keeps_the_encoding_of_the_file() {
        let bytes = b"[S]\r\nE1=caf\xe9\r\n";
        let text = decode(bytes);
        assert_eq!(encode_ini(&text, "ANSI"), bytes);
    }

    #[test]
    fn desktop_shortcut_round_trips_icon_number_run_state_and_shortcut_key() {
        use ahk::desktop::Files;
        let path = std::env::temp_dir().join(format!("ahk-sc-{}.desktop", std::process::id()));
        let path_str = path.to_string_lossy().to_string();
        let mut desktop = crate::desktop::LabDesktop::new();
        desktop
            .create_shortcut(
                "/usr/bin/env",
                &path_str,
                "/tmp",
                "bash",
                "My Tool",
                "utilities-terminal",
                "^!t",
                3,
                7,
            )
            .expect("create shortcut");
        let raw = std::fs::read_to_string(&path).expect("read raw");
        assert!(raw.contains("X-AHK-ShortcutKey=^!t"));
        assert!(raw.contains("X-AHK-IconNumber=3"));
        assert!(raw.contains("X-AHK-RunState=7"));
        let (target, workdir, args, desc, icon, icon_num, run_state) =
            desktop.read_shortcut(&path_str).expect("read shortcut");
        assert_eq!(target, "/usr/bin/env");
        assert_eq!(workdir, "/tmp");
        assert_eq!(args, "bash");
        assert_eq!(desc, "My Tool");
        assert_eq!(icon, "utilities-terminal");
        assert_eq!(icon_num, "3");
        assert_eq!(run_state, "7");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn append_file_writes_bom_only_when_empty_or_new() {
        use ahk::desktop::Files;
        let path = std::env::temp_dir().join(format!(
            "ahk-lab-append-bom-{}-{}.txt",
            std::process::id(),
            line!()
        ));
        std::fs::write(&path, b"").expect("create empty file");
        let path_str = path.to_string_lossy().to_string();
        let mut desktop = crate::desktop::LabDesktop::new();
        let bom = b"\xEF\xBB\xBF";
        desktop
            .append_file(&path_str, b"line1\n", bom)
            .expect("first append on empty file");
        desktop
            .append_file(&path_str, b"line2\n", bom)
            .expect("second append on non-empty file");
        let raw = std::fs::read(&path).expect("read raw");
        assert_eq!(raw, b"\xEF\xBB\xBFline1\nline2\n");
        let _ = std::fs::remove_file(&path);
    }
}
