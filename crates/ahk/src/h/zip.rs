//! The archive of the fork: the container of PKWARE, read and written; the
//! password an entry carries, which is the encryption the format had from
//! the start; the stream of gzip that one entry may be; and the raw stream
//! of the resources of a compiled script.
//!
//! # What is the format and what is a reading
//!
//! The pages of the fork give the names and the parameters, and not one byte
//! of what it writes: no binary of it is on the host of this round. The
//! container is the one every tool reads, so an archive of the tree is read
//! by them and theirs is read by the tree, and the tests do both. The
//! encryption of an entry is the traditional one of the format, the one
//! every tool opens with a password. The raw stream is the format of this
//! tree -- a signature, the size and the check of the plain bytes, and the
//! body -- and the stream of a resource made by the compiler of the fork is
//! not read: [`unzip_the_memory`] says so.
//!
//! # Nothing here trusts its input
//!
//! An archive arrives from a file or from the memory of a script, and
//! either may be damaged or hostile. A field that points past the end, a
//! count of entries that does not match, a name that leaves the folder of
//! the extraction, a check that does not match: each is an error with the
//! reason. The lengths the format gives are read where they are used, and
//! never followed without a look.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::crc32::{crc32, crc32_update};
use crate::deflate::{deflate, inflate, inflate_with_limit};

/// The signature of the header of a file, where its bytes are.
const LOCAL: u32 = 0x0403_4B50;
/// The signature of an entry of the directory, where the archive lists its
/// files.
const CENTRAL: u32 = 0x0201_4B50;
/// The signature of the end of the archive, where the directory is named.
const THE_END: u32 = 0x0605_4B50;
/// The signature of the raw stream of the tree, "AHKR".
const RAW: [u8; 4] = *b"AHKR";
const THE_VERSION_OF_THE_STREAM: u8 = 1;

/// The option of `ZipOptions`: the archive is a stream of gzip, with one
/// file in it.
pub const TZIP_OPTION_GZIP: u32 = 0x8000_0000;

/// The level of the compression when the script does not give one.
///
/// The fork starts with five (`globaldata.cpp:52`, `g_ZipCompressionLevel`),
/// and the tree starts with it: the page says that zero is the lowest and
/// nine the highest, and it does not say which one the fork starts with.
pub const THE_LEVEL_AT_THE_START: u8 = 5;

/// The flag of an entry whose name is in UTF-8.
const THE_NAME_IS_UTF8: u16 = 0x0800;
/// The flag of an entry that carries a password.
const THE_ENTRY_HAS_A_PASSWORD: u16 = 0x0001;
/// The flag of an entry whose sizes follow its bytes.
const THE_SIZES_FOLLOW: u16 = 0x0008;

/// A file of the archive while the archive is made.
struct Entry {
    name: String,
    /// The bytes as they are.
    data: Vec<u8>,
    /// The bytes the way the archive keeps them, the password around them.
    body: Vec<u8>,
    method: u16,
    encrypted: bool,
    /// The time and the date of the archive: the two-byte fields of DOS.
    time: u16,
    date: u16,
    attributes: u32,
}

/// An archive being made.
pub struct Archive {
    entries: Vec<Entry>,
    password: Option<String>,
    level: u8,
    /// Whether the archive is a stream of gzip.
    gzip: bool,
    /// The size the archive may not grow past, when the script gave one.
    max: Option<usize>,
    /// What the archive holds so far without its end: the headers of its
    /// files, their bytes and the entries of the directory among it.
    used: usize,
    /// What makes the header of the password different in every archive.
    seed: u32,
}

impl Archive {
    /// A new archive, with no file, no password and the level of the start.
    pub fn new() -> Archive {
        Archive {
            entries: Vec::new(),
            password: None,
            level: THE_LEVEL_AT_THE_START,
            gzip: false,
            max: None,
            used: 0,
            seed: 0,
        }
    }

    /// The password of every file of the archive: an empty text is none.
    pub fn set_password(&mut self, password: &str) {
        self.password = (!password.is_empty()).then(|| password.to_string());
    }

    /// The level of the compression, from 0 to 9.
    pub fn set_level(&mut self, level: u8) {
        self.level = level.min(9);
    }

    /// The size the archive may not grow past.
    pub fn set_max(&mut self, max: usize) {
        self.max = Some(max);
    }

    /// What makes the header of the password different in every archive.
    pub fn set_seed(&mut self, seed: u32) {
        self.seed = seed;
    }

    /// The option of the page. Only the stream of gzip is one, and it takes
    /// one file and no password: a stream of gzip has no place for a
    /// password, and an archive that took the option with one would keep
    /// its file in the clear while the script believes otherwise.
    pub fn set_options(&mut self, options: u32) -> Result<(), String> {
        match options {
            0 => Ok(()),
            TZIP_OPTION_GZIP if self.password.is_none() && self.entries.len() <= 1 => {
                self.gzip = true;
                Ok(())
            }
            TZIP_OPTION_GZIP => Err("a stream of gzip takes one file and no password".to_string()),
            other => Err(alloc::format!(
                "0x{other:08X} is not an option of the archive"
            )),
        }
    }

    /// Add a file: the name it has in the archive, its bytes, its time (the
    /// text `YYYYMMDDHHMMSS` of the tree) and its attributes.
    pub fn add(
        &mut self,
        name: &str,
        data: Vec<u8>,
        when: &str,
        attributes: u32,
    ) -> Result<(), String> {
        let name = the_name(name, false)?;
        self.add_with_the_fields(name, data, the_time(when), attributes)
    }

    /// Add a file by the two-byte fields of the time of the format.
    pub fn add_with_the_fields(
        &mut self,
        name: String,
        data: Vec<u8>,
        (date, time): (u16, u16),
        attributes: u32,
    ) -> Result<(), String> {
        if self.gzip && !self.entries.is_empty() {
            return Err("a stream of gzip takes one file".to_string());
        }
        // The name of an item is two bytes long in the format, and a name
        // that does not fit in them would be cut in the middle of it.
        if name.len() > 0xFFFF {
            return Err(
                "the name of an item of the archive is longer than the format counts".to_string(),
            );
        }
        if self.entries.len() >= u16::MAX as usize {
            return Err("the archive holds more files than the format counts".to_string());
        }
        // An empty folder has no bytes to put a password around, and it is
        // not marked as an entry that has one.
        let is_a_folder = data.is_empty() && attributes & 0x10 != 0;
        let (method, body) = if is_a_folder {
            (0, Vec::new())
        } else {
            self.the_body(&data, time)
        };
        // The size is the one the archive has when it is finished: the
        // header of the file and its bytes, the entry of the directory, and
        // the end of the archive, which the first file brings with it. A
        // stream of gzip is not that: it is a header, the name of the file,
        // its bytes and the trailer, and it takes one file only.
        let used = if self.gzip {
            10 + name.len() + 1 + body.len() + 8
        } else {
            self.used + 30 + name.len() + body.len() + 46 + name.len() + 22
        };
        if let Some(max) = self.max
            && used > max
        {
            return Err("the archive grew past the size the script gave it".to_string());
        }
        // The end of the archive is not counted until it is written.
        self.used = if self.gzip { used } else { used - 22 };
        self.entries.push(Entry {
            name,
            data,
            body,
            method,
            encrypted: self.password.is_some() && !is_a_folder,
            time,
            date,
            attributes,
        });
        Ok(())
    }

    /// Add an empty folder, with the time of the first day the format
    /// knows.
    pub fn add_folder(&mut self, name: &str) -> Result<(), String> {
        self.add_folder_with_the_fields(name, the_time(""))
    }

    /// Add an empty folder by the two-byte fields of its time.
    pub fn add_folder_with_the_fields(
        &mut self,
        name: &str,
        (date, time): (u16, u16),
    ) -> Result<(), String> {
        let name = the_name(name, true)?;
        self.add_with_the_fields(name, Vec::new(), (date, time), 0x10)
    }

    /// The bytes of a file the way the archive keeps them: the method, and
    /// the body -- deflated when that makes it shorter, and inside the
    /// password when there is one.
    fn the_body(&self, data: &[u8], time: u16) -> (u16, Vec<u8>) {
        let (mut method, mut body) = if self.level == 0 || data.len() < 2 {
            (0, data.to_vec())
        } else {
            let deflated = deflate(data, self.level);
            if deflated.len() < data.len() {
                (8, deflated)
            } else {
                (0, data.to_vec())
            }
        };
        if let Some(password) = &self.password {
            // The header of the password comes before the bytes, and the two
            // of them go through the cipher together.
            let mut plain = Vec::with_capacity(12 + body.len());
            plain.extend_from_slice(&the_header_of_the_password(
                crc32(data),
                time,
                self.seed,
            ));
            plain.extend_from_slice(&body);
            body = Cipher::new(password.as_bytes()).encrypt(&plain);
        }
        if method == 8 && body.is_empty() {
            method = 0;
        }
        (method, body)
    }

    /// The archive finished: the file of zip, or the stream of gzip when
    /// the option gave it. An archive with no file is a file with no file.
    pub fn finish(self) -> Result<Vec<u8>, String> {
        if self.gzip {
            let (name, data): (&str, &[u8]) = match self.entries.first() {
                Some(entry) => (entry.name.as_str(), entry.data.as_slice()),
                None => ("", &[]),
            };
            let stream = the_stream_of_gzip(name, data, self.level);
            // The size the script gave is the size of the stream of gzip as
            // well: the archive is that stream when the option made it one.
            if let Some(max) = self.max
                && stream.len() > max
            {
                return Err("the archive grew past the size the script gave it".to_string());
            }
            return Ok(stream);
        }
        let mut out = Vec::with_capacity(self.used + 22);
        let mut directory = Vec::with_capacity(46 * self.entries.len() + 22);
        for entry in &self.entries {
            if out.len() > u32::MAX as usize {
                return Err("the archive is larger than the format counts".to_string());
            }
            let at = out.len();
            let flags = the_flags(entry.encrypted, &entry.name);
            let check = crc32(&entry.data);
            let compressed = entry.body.len() as u32;
            let size = entry.data.len() as u32;
            out.extend_from_slice(&LOCAL.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&flags.to_le_bytes());
            out.extend_from_slice(&entry.method.to_le_bytes());
            out.extend_from_slice(&entry.time.to_le_bytes());
            out.extend_from_slice(&entry.date.to_le_bytes());
            out.extend_from_slice(&check.to_le_bytes());
            out.extend_from_slice(&compressed.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(entry.name.as_bytes());
            out.extend_from_slice(&entry.body);

            directory.extend_from_slice(&CENTRAL.to_le_bytes());
            // Made by a machine of the format (zero) with the version two,
            // and read with the version that keeps a folder.
            directory.extend_from_slice(&0x0014u16.to_le_bytes());
            directory.extend_from_slice(&20u16.to_le_bytes());
            directory.extend_from_slice(&flags.to_le_bytes());
            directory.extend_from_slice(&entry.method.to_le_bytes());
            directory.extend_from_slice(&entry.time.to_le_bytes());
            directory.extend_from_slice(&entry.date.to_le_bytes());
            directory.extend_from_slice(&check.to_le_bytes());
            directory.extend_from_slice(&compressed.to_le_bytes());
            directory.extend_from_slice(&size.to_le_bytes());
            directory.extend_from_slice(&(entry.name.len() as u16).to_le_bytes());
            // No extra field, no comment, and the place of the disk is zero.
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&0u16.to_le_bytes());
            directory.extend_from_slice(&entry.attributes.to_le_bytes());
            directory.extend_from_slice(&(at as u32).to_le_bytes());
            directory.extend_from_slice(entry.name.as_bytes());
        }
        let at = out.len();
        if at.saturating_add(directory.len()) > u32::MAX as usize {
            return Err("the archive is larger than the format counts".to_string());
        }
        let count = self.entries.len() as u16;
        out.extend_from_slice(&directory);
        out.extend_from_slice(&THE_END.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        out.extend_from_slice(&(at as u32).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        Ok(out)
    }
}

impl Default for Archive {
    /// A new archive.
    fn default() -> Archive {
        Archive::new()
    }
}

/// The flags of an entry: the name is in UTF-8 when it has a character
/// outside the ASCII range, and the password is a flag of its own.
fn the_flags(encrypted: bool, name: &str) -> u16 {
    let mut flags = 0;
    if encrypted {
        flags |= THE_ENTRY_HAS_A_PASSWORD;
    }
    if !name.is_ascii() {
        flags |= THE_NAME_IS_UTF8;
    }
    flags
}

/// The twelve bytes that come before the bytes of a file inside the
/// password. The last two are the high ones of the check of the file, so
/// that a reader sees a wrong password before it reads the file; the ten
/// before them are what the seed makes of them.
fn the_header_of_the_password(check: u32, _time: u16, seed: u32) -> [u8; 12] {
    let mut header = [0u8; 12];
    let mut state = seed.wrapping_mul(0x9E37_79B9).wrapping_add(check) | 1;
    for byte in &mut header[..10] {
        state = state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        *byte = (state >> 24) as u8;
    }
    header[10] = (check >> 16) as u8;
    header[11] = (check >> 24) as u8;
    header
}

/// The name an item has in the archive: the separators are `/`, the folders
/// `.` are nothing, and a name that climbs out of the archive or names a
/// drive is refused. A folder keeps its separator at the end.
pub fn the_name(name: &str, folder: bool) -> Result<String, String> {
    let trimmed = name.trim();
    let ends_with_a_separator =
        trimmed.ends_with('/') || trimmed.ends_with('\\');
    let mut parts = Vec::new();
    for part in trimmed.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return Err(format!(
                "the name {name:?} does not name an item inside the archive"
            ));
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return Err("an item of the archive has a name".to_string());
    }
    let mut name = parts.join("/");
    if folder || ends_with_a_separator {
        name.push('/');
    }
    // The name of an item is two bytes long in the format, and a name that
    // does not fit in them would be cut in the middle of it: the archive
    // would name one thing and hold another.
    if name.len() > 0xFFFF {
        return Err(
            "the name of an item of the archive is longer than the format counts".to_string(),
        );
    }
    Ok(name)
}

/// The two-byte fields of the time of the format out of the time of the
/// tree, `YYYYMMDDHHMMSS`. A text that is not one is the first day the
/// format knows, 1980-01-01.
pub fn the_time(text: &str) -> (u16, u16) {
    let digits: Vec<u32> = text
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|byte| u32::from(byte - b'0'))
        .collect();
    if digits.len() < 14 {
        return (0x21, 0);
    }
    let number = |from: usize, count: usize| -> u32 {
        digits[from..from + count]
            .iter()
            .fold(0, |value, digit| value * 10 + digit)
    };
    let year = number(0, 4).clamp(1980, 2107);
    let date = ((year - 1980) as u16) << 9 | (number(4, 2).clamp(1, 12) as u16) << 5
        | number(6, 2).clamp(1, 31) as u16;
    let time = (number(8, 2).min(23) as u16) << 11 | (number(10, 2).min(59) as u16) << 5
        | (number(12, 2).min(59) / 2) as u16;
    (date, time)
}

/// The time of the tree, `YYYYMMDDHHMMSS`, out of the two-byte fields of
/// the format.
pub fn the_text_of_the_time(date: u16, time: u16) -> String {
    let year = 1980 + (date >> 9);
    let month = ((date >> 5) & 0x0F).max(1);
    let day = (date & 0x1F).max(1);
    let second = (time & 0x1F) * 2;
    alloc::format!(
        "{year:04}{month:02}{day:02}{:02}{:02}{second:02}",
        time >> 11,
        (time >> 5) & 0x3F
    )
}

/// The stream of gzip (RFC 1952) of the bytes: the name of the file is in
/// the header when there is one, the time is not given, and the trailer is
/// the check and the size of the plain bytes.
fn the_stream_of_gzip(name: &str, data: &[u8], level: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(18 + name.len() + data.len() / 2);
    out.extend_from_slice(&[0x1F, 0x8B, 8]);
    // The flag of the name is set when the name is there; the others are not.
    let name = name.trim_end_matches('/');
    out.push(u8::from(!name.is_empty()) * 0x08);
    out.extend_from_slice(&[0, 0, 0, 0]);
    // The extra flags: two say the compression is the highest, four the
    // fastest, zero the rest.
    out.push(match level {
        9 => 2,
        1 => 4,
        _ => 0,
    });
    // The system is not named.
    out.push(255);
    if !name.is_empty() {
        out.extend_from_slice(name.as_bytes());
        out.push(0);
    }
    out.extend_from_slice(&deflate(data, level));
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

/// A file of the archive as the reader keeps it.
pub struct TheItem {
    /// The name of the file in the archive: the folders are apart with `/`,
    /// and a folder ends with it.
    pub name: String,
    /// The attributes of the entry: the four bytes the format gives.
    pub attributes: u32,
    /// The size of the file as it is expanded.
    pub size: usize,
    /// The size of the file the way it is in the archive.
    pub compressed: usize,
    /// The time and the date of the file, the two-byte fields of the format.
    pub date: u16,
    pub time: u16,
    /// The check of the expanded bytes.
    pub crc: u32,
    /// Where the bytes are in the archive, and how they are kept.
    at: usize,
    method: u16,
    encrypted: bool,
    /// Whether the sizes follow the bytes instead of standing in the header.
    descriptor: bool,
}

/// The archive as the reader keeps it.
pub struct TheArchive {
    bytes: Vec<u8>,
    /// The files of the archive, in the order of its directory.
    pub items: Vec<TheItem>,
}

impl TheArchive {
    /// The item a parameter of the page names: a number is the zero-based
    /// place of the file, and anything else is its name -- with `\` and `/`
    /// the same separator, and without regard to the case.
    pub fn the_item(&self, wanted: &str) -> Option<usize> {
        let wanted = wanted.trim();
        if wanted.is_empty() {
            return None;
        }
        if let Ok(index) = wanted.parse::<usize>() {
            return (index < self.items.len()).then_some(index);
        }
        let key = the_key_of_a_name(wanted);
        self.items
            .iter()
            .position(|item| the_key_of_a_name(&item.name) == key)
    }

    /// Whether the item carries a password.
    pub fn has_a_password(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(|item| item.encrypted)
    }

    /// The expanded bytes of the item, and the reason when they cannot be
    /// had: the item is not there, the password is not the one of the
    /// archive, or the bytes are not what their check says.
    pub fn extract(&self, index: usize, password: Option<&str>) -> Result<Vec<u8>, String> {
        let Some(item) = self.items.get(index) else {
            return Err("the archive has no item at that place".to_string());
        };
        let Some(bytes) = self.bytes.get(item.at..item.at + item.compressed) else {
            return Err(format!(
                "the bytes of {:?} are not all in the archive",
                item.name
            ));
        };
        let mut bytes = bytes.to_vec();
        if item.method == 99 {
            return Err("the item is encrypted the way the tools do it, and the tree reads only the password of the format".to_string());
        }
        if item.method != 0 && item.method != 8 {
            return Err(format!(
                "the item is kept with the method {}, which the tree does not read",
                item.method
            ));
        }
        if item.encrypted {
            let check = if item.descriptor {
                u32::from(item.time >> 8)
            } else {
                item.crc >> 24
            };
            bytes = Cipher::new(
                password
                    .ok_or_else(|| "the item has a password and none was given".to_string())?
                    .as_bytes(),
            )
            .open(&bytes, check as u8)?;
        }
        let plain = match item.method {
            0 => bytes,
            _ => inflate_with_limit(
                &bytes,
                item.size.clamp(1, crate::deflate::DEFAULT_MAX_INFLATE),
            )
            .map_err(|reason| {
                format!(
                    "the bytes of {:?} are not a stream of deflate: {reason}",
                    item.name
                )
            })?
            .0,
        };
        if item.crc != crc32(&plain) || item.size != plain.len() {
            return Err(format!(
                "the bytes of {:?} are not the ones their check says",
                item.name
            ));
        }
        Ok(plain)
    }
}

/// The key of a name: the separators are one, and the case is not kept.
fn the_key_of_a_name(name: &str) -> String {
    name.trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// The two bytes at a place of the memory, or the reason when they are not
/// all there.
fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    let Some(slice) = bytes.get(at..at + 2) else {
        return Err("the archive ends before its fields do".to_string());
    };
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

/// The four bytes at a place of the memory, or the reason when they are not
/// all there.
fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    let Some(slice) = bytes.get(at..at + 4) else {
        return Err("the archive ends before its fields do".to_string());
    };
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// The name out of the bytes of the archive.
///
/// A name whose flag says that it is in UTF-8 is read as it is. A name
/// without the flag is in the code page of the format (APPNOTE 4.4.4), and
/// the one the format started with is the page of the PC of IBM, 437.
fn the_name_of_the_bytes(bytes: &[u8], flags: u16) -> String {
    if flags & THE_NAME_IS_UTF8 != 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    match core::str::from_utf8(bytes) {
        // A name in UTF-8 that forgot its flag is still a name in UTF-8.
        Ok(text) => text.to_string(),
        Err(_) => the_name_in_the_code_page(bytes),
    }
}

/// The name in the code page of the format: the bytes that are not ASCII
/// are the characters of the page of the PC of IBM (437).
fn the_name_in_the_code_page(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for byte in bytes {
        if *byte < 0x80 {
            text.push(*byte as char);
        } else {
            text.push(THE_PAGE_OF_THE_PC[*byte as usize - 0x80]);
        }
    }
    text
}

/// The page of the PC of IBM (437), the character set the format of the
/// archive started with: the bytes from 0x80 to 0xFF.
const THE_PAGE_OF_THE_PC: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ',
    'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ',
    'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩', '≡', '±',
    '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{a0}',
];

/// The archive read: the directory at the end of the bytes, or the header of
/// a stream of gzip.
pub fn read(bytes: &[u8]) -> Result<TheArchive, String> {
    if bytes.len() >= 3 && bytes[0] == 0x1F && bytes[1] == 0x8B && bytes[2] == 8 {
        return the_stream_of_gzip_read(bytes);
    }
    let end = the_end_of_the_archive(bytes)?;
    let count = u16_at(bytes, end + 10)? as usize;
    let size = u32_at(bytes, end + 12)? as usize;
    let at = u32_at(bytes, end + 16)? as usize;
    if size == 0xFFFF_FFFF || at == 0xFFFF_FFFF {
        return Err("the archive is a zip64 one, which the tree does not read".to_string());
    }
    let directory = bytes
        .get(at..at + size)
        .ok_or_else(|| "the directory of the archive is not all in it".to_string())?;
    let mut items = Vec::with_capacity(count.min(1 << 16));
    let mut place = 0;
    while place < directory.len() {
        if u32_at(directory, place)? != CENTRAL {
            return Err("an entry of the directory does not start where it says".to_string());
        }
        let flags = u16_at(directory, place + 8)?;
        let method = u16_at(directory, place + 10)?;
        let time = u16_at(directory, place + 12)?;
        let date = u16_at(directory, place + 14)?;
        let crc = u32_at(directory, place + 16)?;
        let compressed = u32_at(directory, place + 20)? as usize;
        let size = u32_at(directory, place + 24)? as usize;
        let name_len = u16_at(directory, place + 28)? as usize;
        let extra_len = u16_at(directory, place + 30)? as usize;
        let comment_len = u16_at(directory, place + 32)? as usize;
        let attributes = u32_at(directory, place + 38)?;
        let local = u32_at(directory, place + 42)? as usize;
        if compressed == 0xFFFF_FFFF || size == 0xFFFF_FFFF || local == 0xFFFF_FFFF {
            return Err("the archive is a zip64 one, which the tree does not read".to_string());
        }
        let name = the_name_of_the_bytes(
            directory
                .get(place + 46..place + 46 + name_len)
                .ok_or_else(|| "the name of an item is not all in the archive".to_string())?,
            flags,
        );
        // The bytes of the file follow the header of the file, after the
        // name and the extra field that the header carries -- which may be
        // longer than the ones the directory names.
        if u32_at(bytes, local)? != LOCAL {
            return Err("the header of a file is not where the directory says".to_string());
        }
        let data = local + 30 + u16_at(bytes, local + 26)? as usize + u16_at(bytes, local + 28)? as usize;
        if data + compressed > bytes.len() {
            return Err(format!("the bytes of {name:?} are not all in the archive"));
        }
        items.push(TheItem {
            name,
            attributes,
            size,
            compressed,
            date,
            time,
            crc,
            at: data,
            method,
            encrypted: flags & THE_ENTRY_HAS_A_PASSWORD != 0,
            descriptor: flags & THE_SIZES_FOLLOW != 0,
        });
        place += 46 + name_len + extra_len + comment_len;
    }
    if items.len() != count {
        return Err(format!(
            "the archive says it has {count} items and its directory names {}",
            items.len()
        ));
    }
    Ok(TheArchive {
        bytes: bytes.to_vec(),
        items,
    })
}

/// The place of the end of the archive: the last signature of the end in
/// the bytes, the comment of the archive being at most 65535 bytes.
fn the_end_of_the_archive(bytes: &[u8]) -> Result<usize, String> {
    if bytes.len() < 22 {
        return Err("the memory is too short to be an archive of zip".to_string());
    }
    let latest = bytes.len() - 22;
    let earliest = latest.saturating_sub(65_535);
    (earliest..=latest)
        .rev()
        .find(|&place| u32_at(bytes, place) == Ok(THE_END))
        .ok_or_else(|| "the memory is not an archive of zip: its end is not there".to_string())
}

/// The stream of gzip read: the one file of it is named in the header when
/// the header names it.
fn the_stream_of_gzip_read(bytes: &[u8]) -> Result<TheArchive, String> {
    let flags = *bytes
        .get(3)
        .ok_or_else(|| "the stream of gzip ends before its header does".to_string())?;
    // The fork writes the two fields of the time of the format there, and
    // not the seconds of a machine of Unix (`LiteZip.cpp:6968-6969`): the
    // low field is the time and the high one the date.
    let stamp = u32_at(bytes, 4)?;
    let mut at = 10;
    if flags & 0x04 != 0 {
        at += 2 + u16_at(bytes, at)? as usize;
    }
    let name = if flags & 0x08 != 0 {
        let rest = bytes
            .get(at..)
            .ok_or_else(|| "the name in the stream of gzip does not end".to_string())?;
        let len = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| "the name in the stream of gzip does not end".to_string())?;
        let name = the_name_of_the_bytes(&rest[..len], THE_NAME_IS_UTF8);
        at = at.saturating_add(len).saturating_add(1);
        name
    } else {
        String::new()
    };
    if flags & 0x10 != 0 {
        let rest = bytes
            .get(at..)
            .ok_or_else(|| "the comment in the stream of gzip does not end".to_string())?;
        let len = rest
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| "the comment in the stream of gzip does not end".to_string())?;
        at = at.saturating_add(len).saturating_add(1);
    }
    if flags & 0x02 != 0 {
        at += 2;
    }
    let (plain, used) = inflate(
        bytes
            .get(at..)
            .ok_or_else(|| "the stream of gzip ends before its body does".to_string())?,
    )
    .map_err(|reason| format!("the body of the stream of gzip is not read: {reason}"))?;
    let trailer = at + used;
    let check = u32_at(bytes, trailer)?;
    let size = u32_at(bytes, trailer + 4)? as usize;
    if check != crc32(&plain) || size != plain.len() {
        return Err("the bytes of the stream of gzip are not the ones their check says".to_string());
    }
    let (date, time) = ((stamp >> 16) as u16, (stamp & 0xFFFF) as u16);
    Ok(TheArchive {
        bytes: bytes.to_vec(),
        items: vec![TheItem {
            name,
            attributes: 0,
            size,
            compressed: used,
            date,
            time,
            crc: check,
            at,
            method: 8,
            encrypted: false,
            descriptor: false,
        }],
    })
}

/// Zip a memory the way the resources are zipped: the raw stream of the
/// tree, with the password around its body when there is one.
pub fn zip_the_memory(data: &[u8], level: u8, password: Option<&str>, seed: u32) -> Vec<u8> {
    let level = level.min(9);
    let (deflated, mut body) = if level == 0 || data.len() < 2 {
        (false, data.to_vec())
    } else {
        let deflated = deflate(data, level);
        if deflated.len() < data.len() {
            (true, deflated)
        } else {
            (false, data.to_vec())
        }
    };
    // The second bit says the body is a stream of deflate.
    let mut flags = u8::from(deflated) << 1;
    if let Some(password) = password {
        // The body is inside the password as the file of an archive is: a
        // header of twelve bytes goes through the cipher with it, and the
        // last byte of the header is the high one of the check.
        let check = crc32(data);
        let mut plain = Vec::with_capacity(12 + body.len());
        plain.extend_from_slice(&the_header_of_the_password(check, 0, seed));
        plain.extend_from_slice(&body);
        body = Cipher::new(password.as_bytes()).encrypt(&plain);
        flags |= 1;
    }
    let mut out = Vec::with_capacity(16 + body.len());
    out.extend_from_slice(&RAW);
    out.push(THE_VERSION_OF_THE_STREAM);
    out.push(flags);
    // Two bytes that nothing says yet, so that the size and the check of
    // the plain bytes start at the eighth byte of the stream.
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Unzip a memory that [`zip_the_memory`] zipped, or one the fork made.
///
/// The raw memory of the fork is a stream of deflate with nothing around it
/// (`LiteZip.cpp:2593-2597`, `TZIP_RAW`), and the header of the password of
/// the format in front of it when there is one.
pub fn unzip_the_memory(bytes: &[u8], password: Option<&str>) -> Result<Vec<u8>, String> {
    if bytes.get(..4) != Some(&RAW) {
        return unzip_the_raw_of_the_fork(bytes, password);
    }
    let Some(version) = bytes.get(4) else {
        return Err("the memory is not in the format ZipRawMemory makes".to_string());
    };
    if *version != THE_VERSION_OF_THE_STREAM {
        return Err(format!(
            "the memory is the version {version} of the raw stream, and the tree reads the version {THE_VERSION_OF_THE_STREAM}"
        ));
    }
    let flags = *bytes
        .get(5)
        .ok_or_else(|| "the memory ends before its header does".to_string())?;
    let size = u32_at(bytes, 8)? as usize;
    let check = u32_at(bytes, 12)?;
    let mut body = bytes
        .get(16..)
        .ok_or_else(|| "the memory ends before its body does".to_string())?
        .to_vec();
    if flags & 1 != 0 {
        let Some(password) = password else {
            return Err("the memory has a password and none was given".to_string());
        };
        body = Cipher::new(password.as_bytes())
            .open(&body, (check >> 24) as u8)
            .map_err(|_| "the password is not the one that zipped the memory".to_string())?;
    } else if password.is_some() {
        // A password for a memory that has none is not an error of the
        // script: the memory is read as it is.
    }
    let method = flags & 0x06;
    let plain = match method {
        0 => body,
        2 => inflate_with_limit(&body, size.clamp(1, crate::deflate::DEFAULT_MAX_INFLATE))
            .map_err(|reason| format!("the body of the memory is not a stream of deflate: {reason}"))?
            .0,
        _ => return Err("the memory is kept with a method the tree does not read".to_string()),
    };
    if plain.len() != size || crc32(&plain) != check {
        return Err(
            "the password is not the one that zipped the memory, or the memory was damaged"
                .to_string(),
        );
    }
    Ok(plain)
}

/// The raw memory of the fork: a stream of deflate, and the header of the
/// password of the format in front of it when there is one.
///
/// The header is twelve bytes, and the last of them is the high byte of the
/// check of the plain bytes, so that a reader sees a wrong password before
/// it reads the body.
fn unzip_the_raw_of_the_fork(bytes: &[u8], password: Option<&str>) -> Result<Vec<u8>, String> {
    let (body, check) = match password {
        Some(password) => {
            // The header of the password comes before the bytes, and the two
            // of them go through the cipher together.
            let mut cipher = Cipher::new(password.as_bytes());
            let plain = cipher.decrypt(bytes);
            if plain.len() < 12 {
                return Err("the memory has a password and no header of it".to_string());
            }
            (plain[12..].to_vec(), Some(plain[11]))
        }
        None => (bytes.to_vec(), None),
    };
    let plain = inflate(&body)
        .map_err(|reason| format!("the body of the memory is not a stream of deflate: {reason}"))?
        .0;
    if let Some(check) = check
        && check != (crc32(&plain) >> 24) as u8
    {
        return Err("the password is not the one that zipped the memory".to_string());
    }
    Ok(plain)
}

/// The cipher of the password of the format: three keys of four bytes that
/// every byte moves, and a byte of the stream out of the third.
///
/// Written from the description the format gives of it. The keys start at
/// the values it names, the password moves them a byte at a time before
/// anything is ciphered, and the check that moves the first and the third
/// key is the one of the archive run on the register as it stands.
pub struct Cipher {
    keys: [u32; 3],
}

impl Cipher {
    /// The cipher of a password.
    pub fn new(password: &[u8]) -> Cipher {
        let mut cipher = Cipher {
            keys: [0x1234_5678, 0x2345_6789, 0x3456_7890],
        };
        for byte in password {
            cipher.move_the_keys(*byte);
        }
        cipher
    }

    /// Move the keys with a byte.
    fn move_the_keys(&mut self, byte: u8) {
        self.keys[0] = crc32_update(self.keys[0], &[byte]);
        self.keys[1] = self.keys[1]
            .wrapping_add(self.keys[0] & 0xFF)
            .wrapping_mul(134_775_813)
            .wrapping_add(1);
        self.keys[2] = crc32_update(self.keys[2], &[(self.keys[1] >> 24) as u8]);
    }

    /// The next byte of the stream.
    fn the_stream_byte(&self) -> u8 {
        let temp = (self.keys[2] & 0xFFFF) | 2;
        ((temp.wrapping_mul(temp ^ 1)) >> 8) as u8
    }

    /// Put the bytes through the cipher, from the plain side.
    pub fn encrypt(&mut self, plain: &[u8]) -> Vec<u8> {
        plain
            .iter()
            .map(|byte| {
                let ciphered = byte ^ self.the_stream_byte();
                self.move_the_keys(*byte);
                ciphered
            })
            .collect()
    }

    /// Take the bytes back through the cipher: the keys move with the byte
    /// that comes out of it, which is the plain byte the keys moved with
    /// when the ciphered one was made.
    pub fn decrypt(&mut self, ciphered: &[u8]) -> Vec<u8> {
        ciphered
            .iter()
            .map(|byte| {
                let opened = byte ^ self.the_stream_byte();
                self.move_the_keys(opened);
                opened
            })
            .collect()
    }

    /// The header of the password and the bytes of a file taken back
    /// through the cipher. The answer is the bytes without the header, and
    /// the reason is the password when the last byte of the header is not
    /// the one the archive says.
    pub fn open(&mut self, ciphered: &[u8], check: u8) -> Result<Vec<u8>, String> {
        if ciphered.len() < 12 {
            return Err("the item has a password and no header of it".to_string());
        }
        let plain = self.decrypt(ciphered);
        if plain[11] != check {
            return Err("the password is not the one of the archive".to_string());
        }
        Ok(plain[12..].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::{Archive, TZIP_OPTION_GZIP, read, the_name, the_text_of_the_time, the_time};
    use super::{zip_the_memory, unzip_the_memory};
    use alloc::string::{String, ToString};
    use alloc::vec;
    use alloc::vec::Vec;

    /// An archive written by the `zipfile` of Python: a file kept as it is,
    /// a file deflated, and an empty folder -- each at 2024-01-02 03:04:06.
    const BY_PYTHON: &[u8] = &[
        0x50, 0x4B, 0x03, 0x04, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x83, 0x18, 0x22, 0x58, 0x86, 0xA6,
        0x10, 0x36, 0x05, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x61, 0x2E,
        0x74, 0x78, 0x74, 0x68, 0x65, 0x6C, 0x6C, 0x6F, 0x50, 0x4B, 0x03, 0x04, 0x14, 0x00, 0x00, 0x00,
        0x08, 0x00, 0x83, 0x18, 0x22, 0x58, 0x2E, 0xC2, 0x75, 0x2F, 0x10, 0x00, 0x00, 0x00, 0x0E, 0x01,
        0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x64, 0x2E, 0x74, 0x78, 0x74, 0x4B, 0x49, 0x4D, 0xCB, 0x49,
        0x2C, 0x49, 0x4D, 0x51, 0x48, 0x19, 0x65, 0xA4, 0x28, 0x00, 0x00, 0x50, 0x4B, 0x03, 0x04, 0x14,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x83, 0x18, 0x22, 0x58, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x73, 0x75, 0x62, 0x2F, 0x50, 0x4B, 0x01,
        0x02, 0x14, 0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x83, 0x18, 0x22, 0x58, 0x86, 0xA6, 0x10,
        0x36, 0x05, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x61, 0x2E, 0x74, 0x78, 0x74,
        0x50, 0x4B, 0x01, 0x02, 0x14, 0x00, 0x14, 0x00, 0x00, 0x00, 0x08, 0x00, 0x83, 0x18, 0x22, 0x58,
        0x2E, 0xC2, 0x75, 0x2F, 0x10, 0x00, 0x00, 0x00, 0x0E, 0x01, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x01, 0x28, 0x00, 0x00, 0x00, 0x64, 0x2E,
        0x74, 0x78, 0x74, 0x50, 0x4B, 0x01, 0x02, 0x14, 0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x83,
        0x18, 0x22, 0x58, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x01, 0x5B, 0x00, 0x00,
        0x00, 0x73, 0x75, 0x62, 0x2F, 0x50, 0x4B, 0x05, 0x06, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x03,
        0x00, 0x98, 0x00, 0x00, 0x00, 0x7D, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    /// A stream of gzip written by the `gzip` of Python: the name of the
    /// file is in the header, and the time is 2023-11-14 22:13:20.
    const BY_GZIP: &[u8] = &[
        0x1F, 0x8B, 0x08, 0x08, 0x00, 0xF1, 0x53, 0x65, 0x00, 0xFF, 0x6E, 0x6F, 0x74, 0x65, 0x73,
        0x2E, 0x74, 0x78, 0x74, 0x00, 0x4B, 0xAF, 0xCA, 0x2C, 0x28, 0x48, 0x4D, 0x51, 0x48, 0x1F,
        0xA5, 0x0B, 0xC8, 0xA1, 0x01, 0x17, 0x49, 0x5A, 0x88, 0x40, 0x01, 0x00, 0x00,
    ];

    /// The names of the items of an archive, in the order of its directory.
    fn the_names(archive: &super::TheArchive) -> Vec<&str> {
        archive.items.iter().map(|item| item.name.as_str()).collect()
    }

    /// The archive of a file, at the level the script gave, or at the level
    /// of the start when it gave none.
    fn the_archive_at(level: Option<u8>, text: &[u8]) -> Vec<u8> {
        let mut archive = Archive::new();
        if let Some(level) = level {
            archive.set_level(level);
        }
        archive
            .add("a.txt", text.to_vec(), "20240102030406", 0)
            .expect("added");
        archive.finish().expect("finished")
    }

    /// Bytes that match nothing: the compression does not make them smaller.
    fn the_irregular(count: usize) -> Vec<u8> {
        let mut state = 0x1234_5678u32;
        (0..count)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect()
    }

    /// The place of the bytes in the memory, from the place given.
    fn the_bytes_of(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
        bytes
            .windows(wanted.len())
            .position(|window| window == wanted)
    }

    /// The cipher is the one of the format: what the `zipfile` of Python
    /// takes out of zeros with the same passwords.
    #[test]
    fn the_cipher_is_the_one_of_the_format() {
        use super::Cipher;
        assert_eq!(
            Cipher::new(b"").decrypt(&[0; 8]),
            [0xAB, 0xDB, 0x04, 0x4B, 0x12, 0xCE, 0x7C, 0x66]
        );
        assert_eq!(
            Cipher::new(b"pw").decrypt(&[0; 8]),
            [0xE3, 0xE0, 0x05, 0x8A, 0x22, 0xA3, 0x55, 0xC2]
        );
        // From the plain side the keys move with the plain byte, which is
        // zero here, so the stream is another one after the first byte.
        assert_eq!(Cipher::new(b"").encrypt(&[0; 4]), [0xAB, 0x1A, 0xBF, 0xC5]);
        let mut cipher = Cipher::new(b"pw");
        let plain = b"the bytes of a file";
        let ciphered = cipher.encrypt(plain);
        assert_eq!(Cipher::new(b"pw").decrypt(&ciphered), plain);
    }

    /// The archive of another tool is read: the names, the bytes of each
    /// file -- kept as it is and deflated --, the folder, the time, and the
    /// item found by its name through the other separator and without
    /// regard to the case.
    #[test]
    fn an_archive_of_another_tool_is_read() {
        let archive = read(BY_PYTHON).expect("the archive is read");
        assert_eq!(the_names(&archive), ["a.txt", "d.txt", "sub/"]);
        assert_eq!(archive.extract(0, None).expect("kept as it is"), b"hello");
        let deflated: Vec<u8> = b"deflated ".iter().copied().cycle().take(270).collect();
        assert_eq!(archive.extract(1, None).expect("deflated"), deflated);
        assert_eq!(archive.extract(2, None).expect("a folder"), Vec::<u8>::new());
        assert_eq!(archive.items[1].size, 270);
        assert_eq!(archive.items[1].compressed, 16);
        assert_eq!(
            the_text_of_the_time(archive.items[0].date, archive.items[0].time),
            "20240102030406"
        );
        // The attributes are the four bytes the entry carries, as they are:
        // the zipfile writes the permissions of a file of Unix in them.
        assert_eq!(archive.items[0].attributes, 0o600 << 16);
        assert_eq!(archive.items[2].attributes, 0o600 << 16);
        assert!(!archive.has_a_password(0));
        assert_eq!(archive.the_item("D.TXT"), Some(1));
        assert_eq!(archive.the_item("2"), Some(2));
        assert_eq!(archive.the_item("3"), None);
        assert_eq!(archive.the_item("no.txt"), None);
        assert_eq!(archive.the_item(""), None);
    }

    /// A stream of gzip of another tool is read as an archive of one file.
    #[test]
    fn a_stream_of_gzip_of_another_tool_is_read() {
        let archive = read(BY_GZIP).expect("the stream is read");
        assert_eq!(the_names(&archive), ["notes.txt"]);
        assert_eq!(archive.items[0].size, 320);
        let text: Vec<u8> = b"gzipped ".iter().copied().cycle().take(320).collect();
        assert_eq!(archive.extract(0, None).expect("the bytes"), text);
        // The time of a stream of gzip is the pair of the format, the way
        // the fork writes it (`LiteZip.cpp:6968-6969`), and not the seconds
        // of a machine of Unix: the seconds of another tool are read as the
        // pair, and they are not one.
        assert_eq!(
            the_text_of_the_time(archive.items[0].date, archive.items[0].time),
            "20301019300800"
        );
    }

    /// An archive is made and read back at every level of the compression:
    /// the names -- with the separator of Windows made the one of the
    /// archive --, the bytes, the sizes and the folder.
    #[test]
    fn an_archive_is_made_and_read_back() {
        for level in [0u8, 1, 6, 9] {
            let mut archive = Archive::new();
            archive.set_level(level);
            archive
                .add("hello.txt", b"hello, world".to_vec(), "20240102030406", 0x20)
                .expect("added");
            archive.add_folder("scripts").expect("the folder is added");
            let script: Vec<u8> = b"the text of a script, over and over again. "
                .iter()
                .copied()
                .cycle()
                .take(2100)
                .collect();
            archive
                .add("scripts\\MyScript.ahk", script.clone(), "20240102030406", 0)
                .expect("added");
            let bytes = archive.finish().expect("the archive is finished");
            let back = read(&bytes).expect("the archive is read");
            assert_eq!(
                the_names(&back),
                ["hello.txt", "scripts/", "scripts/MyScript.ahk"],
                "at the level {level}"
            );
            assert_eq!(back.extract(0, None).expect("the bytes"), b"hello, world");
            assert_eq!(back.extract(1, None).expect("the folder"), Vec::<u8>::new());
            assert_eq!(back.extract(2, None).expect("the script"), script);
            assert_eq!(back.items[2].size, 2100);
            let kept = level == 0;
            assert_eq!(back.items[2].compressed == 2100, kept, "at the level {level}");
            assert_eq!(back.items[1].attributes, 0x10);
            assert_eq!(back.the_item("scripts/MyScript.ahk"), Some(2));
            assert_eq!(back.the_item("SCRIPTS\\MYSCRIPT.AHK"), Some(2));
        }
    }

    /// An archive with no file is a file with no file, and it is read.
    #[test]
    fn an_archive_with_no_file_is_read() {
        let bytes = Archive::new().finish().expect("finished");
        assert_eq!(bytes.len(), 22);
        assert!(read(&bytes).expect("read").items.is_empty());
    }

    /// The password keeps the files: none given, a wrong one, and the right
    /// one.
    #[test]
    fn the_password_keeps_the_files() {
        let mut archive = Archive::new();
        archive.set_password("pw");
        archive
            .add("secret.txt", b"the secret".to_vec(), "20240102030406", 0)
            .expect("added");
        let bytes = archive.finish().expect("finished");
        let back = read(&bytes).expect("read");
        assert!(back.has_a_password(0));
        assert_eq!(
            back.extract(0, None),
            Err("the item has a password and none was given".to_string())
        );
        assert_eq!(
            back.extract(0, Some("wrong")),
            Err("the password is not the one of the archive".to_string())
        );
        assert_eq!(
            back.extract(0, Some("pw")).expect("the right password"),
            b"the secret"
        );
        // An empty password is no password.
        let mut archive = Archive::new();
        archive.set_password("");
        archive
            .add("plain.txt", b"the plain".to_vec(), "20240102030406", 0)
            .expect("added");
        let back = read(&archive.finish().expect("finished")).expect("read");
        assert!(!back.has_a_password(0));
        assert_eq!(back.extract(0, None).expect("the bytes"), b"the plain");
    }

    /// The option makes the archive a stream of gzip with one file in it:
    /// the stream is read back, a second file is refused, and so is the
    /// option with a password or with another value.
    #[test]
    fn the_option_makes_a_stream_of_gzip() {
        let mut archive = Archive::new();
        archive
            .set_options(TZIP_OPTION_GZIP)
            .expect("the option is taken");
        archive
            .add("MyScript.ahk", b"MsgBox Hello World!".to_vec(), "20240102030406", 0)
            .expect("added");
        assert!(archive.add("b.ahk", Vec::new(), "20240102030406", 0).is_err());
        let bytes = archive.finish().expect("finished");
        assert_eq!(&bytes[..3], &[0x1F, 0x8B, 8]);
        let back = read(&bytes).expect("the stream is read");
        assert_eq!(the_names(&back), ["MyScript.ahk"]);
        assert_eq!(
            back.extract(0, None).expect("the bytes"),
            b"MsgBox Hello World!"
        );

        let mut archive = Archive::new();
        archive.set_password("pw");
        assert!(archive.set_options(TZIP_OPTION_GZIP).is_err());
        assert!(Archive::new().set_options(0x8000_0001).is_err());
        assert!(Archive::new().set_options(0).is_ok());
    }

    /// The raw memory round-trips: with no password and with one, at every
    /// level, and the wrong password and another format are refused.
    #[test]
    fn the_raw_memory_round_trips() {
        let text: Vec<u8> = b"raw memory, over and over. ".iter().copied().cycle().take(1500).collect();
        for level in [0u8, 6, 9] {
            let zipped = zip_the_memory(&text, level, None, 7);
            assert_eq!(unzip_the_memory(&zipped, None).expect("unzipped"), text);
            let zipped = zip_the_memory(&text, level, Some("password"), 7);
            assert!(zipped.len() > 12, "the header of the password is in it");
            assert_eq!(
                unzip_the_memory(&zipped, None),
                Err("the memory has a password and none was given".to_string())
            );
            assert!(unzip_the_memory(&zipped, Some("wrong")).is_err());
            assert_eq!(
                unzip_the_memory(&zipped, Some("password")).expect("unzipped"),
                text
            );
        }
        // The empty memory, and one byte.
        for data in [&b""[..], &b"x"[..]] {
            assert_eq!(unzip_the_memory(&zip_the_memory(data, 6, None, 0), None).expect(""), data);
        }
        // A memory that is not the format of the tree is read as the raw
        // memory of the fork, and a memory that is not that either is
        // refused.
        assert!(unzip_the_memory(b"not the format", None).is_err());
        assert!(unzip_the_memory(&[], None).is_err());
        // A damaged body is refused, and not read as something.
        let mut damaged = zip_the_memory(&text, 6, None, 0);
        let last = damaged.len() - 1;
        damaged[last] ^= 0xFF;
        assert!(unzip_the_memory(&damaged, None).is_err());
    }

    /// A name that climbs out of the archive or names a drive is refused;
    /// the separators are made one, and a folder keeps the last.
    #[test]
    fn the_names_of_the_items_are_kept_inside() {
        assert_eq!(the_name("a\\b/c.txt", false).expect("a name"), "a/b/c.txt");
        assert_eq!(the_name("/a/./b", false).expect("a name"), "a/b");
        assert_eq!(the_name("scripts", true).expect("a folder"), "scripts/");
        assert_eq!(the_name("scripts\\", true).expect("a folder"), "scripts/");
        assert_eq!(the_name("scripts/", false).expect("a folder"), "scripts/");
        for name in ["../x", "a/../../x", "C:\\x", "  ", "a:b"] {
            assert!(the_name(name, false).is_err(), "{name:?} is refused");
        }
    }

    /// The size the script gave is kept: a file that grows the archive past
    /// it is refused, and the archive still finishes with what it has.
    #[test]
    fn the_size_of_the_archive_is_kept() {
        let mut archive = Archive::new();
        archive.set_level(0);
        // The end of the archive (22), the header of the file and its bytes
        // (30 + 5 + 10), and the entry of the directory (46 + 5).
        archive.set_max(118);
        archive
            .add("a.txt", b"0123456789".to_vec(), "20240102030406", 0)
            .expect("added: 22 + 30 + 5 + 10 + 46 + 5 bytes");
        let reason = archive
            .add("b.txt", vec![b'x'; 20], "20240102030406", 0)
            .expect_err("the second file grows the archive past 118 bytes");
        assert!(reason.contains("past the size"));
        let finished = archive.finish().expect("finished");
        assert_eq!(finished.len(), 118, "the count of the archive is the size of it");
        let back = read(&finished).expect("read");
        assert_eq!(the_names(&back), ["a.txt"]);
    }

    /// A memory that is not an archive is refused: too short, no end, a
    /// truncated one, and one whose directory is not where it says.
    #[test]
    fn a_memory_that_is_not_an_archive_is_refused() {
        assert!(read(&[]).is_err());
        assert!(read(b"hello, world, this is not an archive at all").is_err());
        assert!(read(&BY_PYTHON[..BY_PYTHON.len() - 1]).is_err());
        let mut damaged = BY_PYTHON.to_vec();
        let end = damaged.len() - 6;
        damaged[end] = 0xFF;
        assert!(read(&damaged).is_err(), "the directory is not where the end says");
        assert_eq!(
            read(&[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255]).err().as_deref(),
            Some("the body of the stream of gzip is not read: the stream ends before its blocks do")
        );
    }

    /// The time of the tree is the time of the format and back: the fields
    /// are the ones the archive of Python carries, and a text that is not a
    /// time is the first day the format knows.
    #[test]
    fn the_time_of_the_tree_is_the_time_of_the_format() {
        assert_eq!(the_time("20240102030406"), (0x5822, 0x1883));
        assert_eq!(the_text_of_the_time(0x5822, 0x1883), "20240102030406");
        assert_eq!(the_time(""), (0x21, 0));
        assert_eq!(the_text_of_the_time(0x21, 0), "19800101000000");
        // The last second of a day is the even one before it: the format
        // counts the seconds by two.
        assert_eq!(the_time("20240229235959"), (0x585D, 0xBF7D));
        assert_eq!(the_text_of_the_time(0x585D, 0xBF7D), "20240229235958");
    }

    /// The level of the compression when the script does not give one is the
    /// one of the fork: five (`globaldata.cpp:52`, `g_ZipCompressionLevel`).
    #[test]
    fn the_level_of_the_start_is_the_one_of_the_fork() {
        assert_eq!(super::THE_LEVEL_AT_THE_START, 5);
        // A text whose matches are found by visiting many places: the levels
        // are told apart by the bytes they make of it.
        let mut text = the_irregular(600);
        for _ in 0..400 {
            // A match of forty bytes at a distance that changes every time,
            // among bytes that match nothing.
            let at = text.len() % 500;
            let found = text[at..at + 40].to_vec();
            text.extend_from_slice(&found);
            text.extend_from_slice(&the_irregular(3));
        }
        assert_eq!(
            the_archive_at(None, &text),
            the_archive_at(Some(5), &text),
            "the archive of the start is the one of the level five"
        );
        assert_ne!(
            the_archive_at(Some(5), &text),
            the_archive_at(Some(6), &text),
            "the levels five and six are told apart by the bytes"
        );
    }

    /// A name longer than the format counts is refused: the name of an item
    /// is two bytes long, and a longer one would be cut in the middle of it.
    #[test]
    fn a_name_longer_than_the_format_counts_is_refused() {
        let name = "a".repeat(0xFFFF);
        assert!(the_name(&name, false).is_ok(), "the longest name the format has");
        let name = "a".repeat(0x1_0000);
        assert!(the_name(&name, false).is_err(), "a name that does not fit");
        // The count is of the bytes of the name as it is in the archive, and
        // a folder keeps its separator.
        let name = "a".repeat(0xFFFF);
        assert!(
            the_name(&name, true).is_err(),
            "the separator is a byte of the name"
        );
    }

    /// The raw memory of the fork is a stream of deflate with nothing around
    /// it (`LiteZip.cpp:2593-2597`, `TZIP_RAW`), and the header of the
    /// password of the format in front of it when there is one.
    #[test]
    fn the_raw_memory_of_the_fork_is_read() {
        let text: Vec<u8> = b"the raw memory of the fork, over and over. "
            .iter()
            .copied()
            .cycle()
            .take(1500)
            .collect();
        let stream = super::deflate(&text, 6);
        assert_eq!(
            unzip_the_memory(&stream, None).expect("the raw memory is read"),
            text
        );
        // With a password, the header of the password comes before the bytes,
        // and the two of them go through the cipher together.
        let mut plain = Vec::new();
        plain.extend_from_slice(&super::the_header_of_the_password(
            super::crc32(&text),
            0,
            7,
        ));
        plain.extend_from_slice(&stream);
        let ciphered = super::Cipher::new(b"password").encrypt(&plain);
        assert_eq!(
            unzip_the_memory(&ciphered, Some("password")).expect("the raw memory is read"),
            text
        );
        assert!(
            unzip_the_memory(&ciphered, Some("wrong")).is_err(),
            "the password is not the one that zipped the memory"
        );
        // Bytes that are not a stream of deflate are refused.
        assert!(unzip_the_memory(b"not a stream of deflate", None).is_err());
    }

    /// The time of a stream of gzip is the pair of the format, the way the
    /// fork writes it (`LiteZip.cpp:6968-6969`).
    #[test]
    fn the_time_of_a_stream_of_gzip_is_the_one_of_the_format() {
        let mut archive = Archive::new();
        archive
            .set_options(TZIP_OPTION_GZIP)
            .expect("the option is taken");
        archive
            .add("a.txt", b"hello".to_vec(), "20240102030406", 0)
            .expect("added");
        let mut bytes = archive.finish().expect("finished");
        // The fork writes the time of the format and the date of it there:
        // the low field is the time and the high one the date.
        bytes[4..8].copy_from_slice(&[0x83, 0x18, 0x22, 0x58]);
        let back = read(&bytes).expect("the stream is read");
        assert_eq!(
            the_text_of_the_time(back.items[0].date, back.items[0].time),
            "20240102030406"
        );
    }

    /// The size the script gave is the size of the stream of gzip as well.
    #[test]
    fn the_size_of_a_stream_of_gzip_is_kept() {
        let text = the_irregular(200);
        // The stream of gzip as it is made.
        let mut archive = Archive::new();
        archive
            .set_options(TZIP_OPTION_GZIP)
            .expect("the option is taken");
        archive
            .add("a.txt", text.clone(), "20240102030406", 0)
            .expect("added");
        let stream = archive.finish().expect("finished");
        // The size the archive counts when the file is added is the size of
        // the file as it is kept, and the stream of gzip is longer than it.
        let counted = 10 + "a.txt".len() + 1 + text.len() + 8;
        assert!(
            stream.len() > counted,
            "the stream of gzip is {} bytes and the count is {counted}",
            stream.len()
        );
        // A stream that grows past the size the script gave is refused when
        // the archive is finished.
        let mut archive = Archive::new();
        archive
            .set_options(TZIP_OPTION_GZIP)
            .expect("the option is taken");
        archive.set_max(counted);
        archive
            .add("a.txt", text.clone(), "20240102030406", 0)
            .expect("added");
        let reason = archive
            .finish()
            .expect_err("the stream of gzip grows past the size");
        assert!(reason.contains("past the size"));
        // And a stream that fits in the size the script gave is made.
        let mut archive = Archive::new();
        archive
            .set_options(TZIP_OPTION_GZIP)
            .expect("the option is taken");
        archive.set_max(stream.len());
        archive
            .add("a.txt", text.clone(), "20240102030406", 0)
            .expect("added");
        assert_eq!(archive.finish().expect("finished").len(), stream.len());
    }

    /// A name without the flag of UTF-8 is in the code page of the format
    /// (APPNOTE 4.4.4), and the page of the format is the one of the PC of
    /// IBM.
    #[test]
    fn a_name_without_the_flag_is_read_in_the_code_page() {
        // The bytes of "café.txt" in the page of the PC of IBM.
        let bytes = [b'c', b'a', b'f', 0x82, b'.', b't', b'x', b't'];
        assert_eq!(super::the_name_of_the_bytes(&bytes, 0), "café.txt");
        // With the flag, the name is UTF-8.
        let utf8 = "café.txt".as_bytes();
        assert_eq!(
            super::the_name_of_the_bytes(utf8, super::THE_NAME_IS_UTF8),
            "café.txt"
        );
        // A name in UTF-8 that forgot its flag is still read as UTF-8.
        assert_eq!(super::the_name_of_the_bytes(utf8, 0), "café.txt");
    }

    /// The archive of another tool whose name is not in UTF-8 and did not
    /// say so: the name is read in the code page of the format.
    #[test]
    fn a_name_of_the_code_page_is_read_in_the_archive() {
        let mut archive = Archive::new();
        archive
            .add("cafe.txt", b"hello".to_vec(), "20240102030406", 0)
            .expect("added");
        let mut bytes = archive.finish().expect("finished");
        // The name is in the header of the file and in the entry of the
        // directory, and it is the same length in both.
        let mut at = 0;
        while let Some(found) = the_bytes_of(&bytes[at..], b"cafe.txt") {
            let place = at + found;
            bytes[place..place + 8].copy_from_slice(&[b'c', b'a', b'f', 0x82, b'.', b't', b'x', b't']);
            at = place + 8;
        }
        let back = read(&bytes).expect("the archive is read");
        assert_eq!(the_names(&back), ["café.txt"]);
    }

    /// A file of the archive may have no name: the page of the h2 says the
    /// name of the file is optional, and the format allows a name of no
    /// bytes.
    #[test]
    fn a_file_of_the_archive_may_have_no_name() {
        let mut archive = Archive::new();
        archive
            .add_with_the_fields(
                String::new(),
                b"hello".to_vec(),
                the_time("20240102030406"),
                0,
            )
            .expect("added");
        let bytes = archive.finish().expect("finished");
        let back = read(&bytes).expect("the archive is read");
        assert_eq!(the_names(&back), [""]);
        assert_eq!(back.extract(0, None).expect("the bytes"), b"hello");
    }
}
