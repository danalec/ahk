//! The Windows APIs the box answers by itself.
//!
//! A library of Windows is called by the guest of the box (the raven, or
//! Wine), and the guest answers with what its Windows has. Some of those
//! APIs the box answers itself: the answer is a fact of the Linux machine
//! (the disks, the processors, the groups, the session, the route of the
//! network) or a computation (the format of a duration). Such a call never
//! reaches the guest, so a box without a guest answers it too.
//!
//! The shape of the answer is the one of the machine of Windows, measured
//! on the machine of the tree: the statuses, the lengths, the sizes of the
//! structures and the values of the examples are the cases of this module.
//! What Linux has no fact for is not invented: a field of a structure that
//! has no counterpart on Linux is zero, and a call whose arguments are not
//! the ones that were measured is left to the guest.

use ahk::dll::{NativeArg, NativeCall, NativeFailure, NativeResult, NativeType, NativeValue};

/// `STATUS_SUCCESS` of `NtQuerySystemInformation`.
pub const STATUS_SUCCESS: u32 = 0x0000_0000;
/// `STATUS_INFO_LENGTH_MISMATCH` of `NtQuerySystemInformation`.
pub const STATUS_INFO_LENGTH_MISMATCH: u32 = 0xC000_0004;
/// `NERR_SUCCESS` of the functions of the groups.
const NERR_SUCCESS: u32 = 0;
/// `NERR_GROUP_NOT_FOUND` of the functions of the groups.
const NERR_GROUP_NOT_FOUND: u32 = 2220;
/// `ERROR_MORE_DATA`, the answer of an enumeration whose buffer is too small.
const ERROR_MORE_DATA: u32 = 234;
/// `WTSIsRemoteSession`, the class of the information of a session.
const WTS_IS_REMOTE_SESSION: i64 = 29;
/// The size of `SYSTEM_DEVICE_INFORMATION`.
const THE_SIZE_OF_THE_DEVICES: usize = 24;
/// The size of an entry of `SYSTEM_PROCESSOR_POWER_INFORMATION`.
const THE_SIZE_OF_A_PROCESSOR: usize = 80;
/// The size of `SYSTEM_SECUREBOOT_INFORMATION`.
const THE_SIZE_OF_THE_SECURE_BOOT: usize = 2;
/// The classes of `NtQuerySystemInformation` the box answers.
const SYSTEM_DEVICE_INFORMATION: i64 = 7;
const SYSTEM_PROCESSOR_POWER_INFORMATION: i64 = 0x3D;
const SYSTEM_SECUREBOOT_INFORMATION: i64 = 0x91;
/// The levels of the connectivity of the network.
const CONNECTIVITY_UNKNOWN: u32 = 0;
const CONNECTIVITY_NONE: u32 = 1;
const CONNECTIVITY_LOCAL_ACCESS: u32 = 2;
const CONNECTIVITY_INTERNET_ACCESS: u32 = 3;

// -- the values of the arguments ------------------------------------------------

/// The whole number of an argument.
fn the_number(argument: &NativeArg) -> i64 {
    match &argument.value {
        NativeValue::Integer(number) => *number,
        NativeValue::Float(number) => *number as i64,
        NativeValue::Bytes(_) => 0,
    }
}

/// The text of an argument that carries its bytes.
fn the_text(argument: &NativeArg) -> String {
    match &argument.value {
        NativeValue::Bytes(bytes) => ahk::dll::decode(bytes, argument.kind),
        _ => String::new(),
    }
}

/// The answer of a call: a whole number of the kind the script asked for.
fn the_answer(kind: NativeType, number: i64) -> NativeResult {
    NativeResult {
        kind,
        value: NativeValue::Integer(number),
    }
}

/// The bytes an argument that is the address of a value comes back with.
fn the_output_is_written(argument: &mut NativeArg, number: i64) {
    if argument.address {
        argument.value =
            NativeValue::Bytes(ahk::dll::the_room_of_an_output(number as f64, argument.kind));
    }
}

/// The length an argument that is the address of a value comes back with.
pub fn the_length_is_written(argument: &mut NativeArg, number: i64) {
    the_output_is_written(argument, number);
}

// The blocks the box made for the functions that answer a pointer: the
// tables of the groups and the block of the session. A `free` of one of
// them is answered here, and a `free` of anything else goes to the guest,
// which is the one that made it.
thread_local! {
    static THE_BLOCKS_OF_THE_BOX: std::cell::RefCell<Vec<(usize, Box<[u8]>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A block of the box that lives until the script frees it.
fn the_block_of_the_box(bytes: Vec<u8>) -> i64 {
    let block: Box<[u8]> = bytes.into_boxed_slice();
    let address = block.as_ptr() as i64;
    THE_BLOCKS_OF_THE_BOX.with(|blocks| blocks.borrow_mut().push((address as usize, block)));
    address
}

/// Whether the pointer is a block the box made: the block is let go of, and
/// the answer is `true`. A pointer that the box did not make is not one of
/// them, and the call goes to the guest.
fn the_block_of_the_box_is_freed(pointer: i64) -> bool {
    if pointer <= 0 {
        return false;
    }
    THE_BLOCKS_OF_THE_BOX.with(|blocks| {
        let mut blocks = blocks.borrow_mut();
        let Some(place) = blocks
            .iter()
            .position(|(address, _)| *address == pointer as usize)
        else {
            return false;
        };
        blocks.remove(place);
        true
    })
}

/// The bytes of a text of two bytes a character, in a block of the machine
/// that lives as long as the run: the address of the block is what the
/// functions of Windows answer to a script.
fn the_block_of_a_text(text: &str) -> i64 {
    let bytes = ahk::dll::encode(text, NativeType::WStr);
    let block: &'static mut [u8] = Box::leak(bytes.into_boxed_slice());
    block.as_ptr() as i64
}

/// The wide text at an address of the machine of the script.
///
/// The address comes from `StrPtr`, and the text lives in the memory of the
/// process. The read is the one of the machine of the box, and it answers
/// nothing when the memory cannot be read: a text that is not there is no
/// format, and not a fault of the run.
fn the_wide_text_at(address: i64) -> Option<String> {
    if address <= 0 {
        return None;
    }
    let mut size = 2048usize;
    while size >= 32 {
        if let Some(bytes) = crate::native::memory::read(address as u64, size) {
            let (pairs, _) = bytes.as_chunks::<2>();
            let mut units: Vec<u16> = Vec::new();
            for pair in pairs {
                let unit = u16::from_le_bytes(*pair);
                if unit == 0 {
                    return Some(String::from_utf16_lossy(&units));
                }
                units.push(unit);
            }
            return Some(String::from_utf16_lossy(&units));
        }
        size /= 2;
    }
    None
}

/// Write bytes into the memory of the script at an address.
///
/// A `Buffer` of the script is a mirror of the table of the runtime, and the
/// mirror takes the bytes; an address that is not a mirror is written
/// through the memory of the process.
fn the_memory_is_written(address: i64, bytes: &[u8]) {
    if address <= 0 || bytes.is_empty() {
        return;
    }
    if ahk::memory::the_mirror_at(address).is_some() {
        ahk::memory::write_back_mirror_slice(address, bytes);
        return;
    }
    crate::native::memory::write(address as u64, bytes);
}

/// Write a table into the memory of the script at an address.
pub fn the_table_is_written(address: i64, bytes: &[u8]) {
    the_memory_is_written(address, bytes);
}

// -- the format of a duration ---------------------------------------------------

/// The text of a duration, in the format of `GetDurationFormat`.
///
/// The duration is in units of a hundred nanoseconds. The tokens are the
/// ones of the machine of Windows: `h` and `hh` (the hours, the second with
/// the padding of two), `m` and `mm`, `s` and `ss`, `f`, `ff`, `fff` and
/// more `f`s (the fraction of a second), and a text between single quotes is
/// a literal. The hours are not wrapped: a duration of twenty-five hours
/// answers `25:00:00` (measured on the machine of the tree).
///
/// A format that is not there is the format of the user locale of the
/// machine of the tree: `h:mm:ss` (measured: `817000` milliseconds answer
/// `0:13:37`). The formats of the other locales are not carried.
pub fn the_duration_text(duration: u64, format: Option<&str>) -> String {
    let hours = duration / 36_000_000_000;
    let minutes = (duration / 600_000_000) % 60;
    let seconds = (duration / 10_000_000) % 60;
    let fraction = duration % 10_000_000;
    let Some(format) = format else {
        return format!("{hours}:{minutes:02}:{seconds:02}");
    };
    let letters: Vec<char> = format.chars().collect();
    let mut text = String::new();
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at];
        if letter == '\'' {
            at += 1;
            while at < letters.len() && letters[at] != '\'' {
                text.push(letters[at]);
                at += 1;
            }
            at += 1;
            continue;
        }
        let token = letter.to_ascii_lowercase();
        if matches!(token, 'h' | 'm' | 's' | 'f') {
            let mut count = 0usize;
            while at < letters.len() && letters[at].to_ascii_lowercase() == token {
                count += 1;
                at += 1;
            }
            let (value, width) = match token {
                'h' => (hours, count),
                'm' => (minutes, count),
                's' => (seconds, count),
                _ => {
                    // The fraction of a second: as many digits as the token
                    // asks for, out of the seven of a hundred nanoseconds.
                    let digits = count.clamp(1, 7);
                    let scale = 10u64.pow(7 - digits as u32);
                    (fraction / scale, digits)
                }
            };
            text.push_str(&format!("{value:0width$}"));
            continue;
        }
        text.push(letter);
        at += 1;
    }
    text
}

/// `GetDurationFormat` and `GetDurationFormatEx`.
///
/// The call has seven arguments: the locale (a number for the first, a text
/// for the `Ex`), the flags, the format of the duration, the duration in
/// units of a hundred nanoseconds, the format of the text, the buffer and
/// the room of the buffer. Both calls answer the characters of the text and
/// the terminator (measured: eight for `0:13:37`, thirteen for
/// `00:07:01.337`), and the second call of a script writes the text into
/// the buffer of a variable.
fn the_duration_is_formatted(
    call: &mut NativeCall,
    is_the_ex: bool,
) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() != 7 {
        return None;
    }
    // The locale is a number for `GetDurationFormat` and a text for the
    // `Ex`: the kind of the first argument says which of the two it is.
    if is_the_ex != call.arguments[0].kind.is_text() {
        return None;
    }
    let duration = match &call.arguments[3].value {
        NativeValue::Integer(number) if *number >= 0 => *number as u64,
        _ => return None,
    };
    let format = match &call.arguments[4].value {
        NativeValue::Integer(address) if *address > 0 => the_wide_text_at(*address),
        _ => None,
    };
    let text = the_duration_text(duration, format.as_deref());
    let size = text.encode_utf16().count() + 1;
    // A room that is given and is too small for the text is a failure: the
    // machine of Windows writes nothing and answers zero.
    let room = the_number(&call.arguments[6]);
    if room > 0 && size as i64 > room {
        return Some(Ok(the_answer(call.returns, 0)));
    }
    let buffer = &mut call.arguments[5];
    if buffer.address && buffer.kind.is_text() {
        // The buffer of a variable: the text comes back in the argument.
        buffer.value = NativeValue::Bytes(ahk::dll::encode(&text, buffer.kind));
    } else if let NativeValue::Integer(address) = buffer.value
        && address > 0
    {
        // A pointer to a block of the script: the text is written there.
        the_memory_is_written(address, &ahk::dll::encode(&text, NativeType::WStr));
    }
    Some(Ok(the_answer(call.returns, size as i64)))
}

// -- the facts of the machine ---------------------------------------------------

/// The groups of the machine, and the members of each one.
///
/// The lines of `/etc/group` are `name:password:id:members`, and the
/// members of a group are the ones the line names and the users whose
/// primary group it is (the fourth field of `/etc/passwd`).
pub fn the_groups_of(groups: &str, users: &str) -> Vec<(String, Vec<String>)> {
    let mut primary: Vec<(u32, String)> = Vec::new();
    for line in users.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 5 {
            continue;
        }
        let Ok(id) = fields[3].parse::<u32>() else {
            continue;
        };
        primary.push((id, fields[0].to_string()));
    }
    let mut all: Vec<(String, Vec<String>)> = Vec::new();
    for line in groups.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 4 {
            continue;
        }
        let Ok(id) = fields[2].parse::<u32>() else {
            continue;
        };
        let mut members: Vec<String> = fields[3]
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(ToString::to_string)
            .collect();
        for (group, user) in &primary {
            if *group == id && !members.contains(user) {
                members.push(user.clone());
            }
        }
        all.push((fields[0].to_string(), members));
    }
    all
}

/// The groups of the machine, read from the files of it.
fn the_groups() -> Vec<(String, Vec<String>)> {
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let users = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    the_groups_of(&groups, &users)
}

/// The number of the disks of the machine.
///
/// The block devices of `/sys/block` are the disks, and the ones that are
/// not a disk are left out: the loop devices, the ram disks, the cdroms
/// (counted apart), the logical volumes and the arrays.
fn the_number_of_disks() -> u32 {
    let Ok(entries) = std::fs::read_dir("/sys/block") else {
        return 0;
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_a_disk = !name.starts_with("loop")
            && !name.starts_with("ram")
            && !name.starts_with("sr")
            && !name.starts_with("dm-")
            && !name.starts_with("md")
            && !name.starts_with("zram");
        if is_a_disk {
            count += 1;
        }
    }
    count
}

/// The number of the cdroms of the machine: the `sr` devices of
/// `/sys/block`.
fn the_number_of_cdroms() -> u32 {
    let Ok(entries) = std::fs::read_dir("/sys/block") else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("sr"))
        .count() as u32
}

/// The number of the devices of a name in `/dev`: the serial ports are
/// `ttyS` and the parallel ports are `lp`.
fn the_number_of_devices(prefix: &str) -> u32 {
    let Ok(entries) = std::fs::read_dir("/dev") else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name.strip_prefix(prefix)
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
        })
        .count() as u32
}

/// The number of the processors of the machine.
fn the_number_of_processors() -> u32 {
    let text = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let count = text
        .lines()
        .filter(|line| line.starts_with("processor"))
        .count();
    if count > 0 {
        return count as u32;
    }
    std::thread::available_parallelism()
        .map(|number| number.get() as u32)
        .unwrap_or(1)
}

/// The frequencies of the processors, in megahertz: the greatest and the
/// current.
///
/// `cpufreq` answers both in kilohertz; a machine without it answers the
/// megahertz of `/proc/cpuinfo` for the current one, and the same for the
/// greatest.
fn the_frequencies() -> (u32, u32) {
    let from_cpufreq = |name: &str| {
        std::fs::read_to_string(format!(
            "/sys/devices/system/cpu/cpu0/cpufreq/{name}"
        ))
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .map(|kilohertz| (kilohertz / 1000) as u32)
    };
    let current = from_cpufreq("scaling_cur_freq");
    let greatest = from_cpufreq("cpuinfo_max_freq").or(from_cpufreq("scaling_max_freq"));
    let from_cpuinfo = std::fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .find(|line| line.starts_with("cpu MHz"))
        .and_then(|line| line.split(':').nth(1))
        .and_then(|text| text.trim().parse::<f64>().ok())
        .map(|megahertz| megahertz as u32);
    let current = current.or(from_cpuinfo).unwrap_or(0);
    (greatest.unwrap_or(current), current)
}

/// The state of the secure boot: whether it is on, and whether the machine
/// can have it.
///
/// The machine can when `/sys/firmware/efi` is there, and it is on when
/// the variable of the firmware `SecureBoot` says so: the last byte of the
/// variable is the value, after the four bytes of its attributes.
fn the_secure_boot() -> (u8, u8) {
    let capable = std::path::Path::new("/sys/firmware/efi").is_dir();
    let enabled = std::fs::read(
        "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
    )
    .ok()
    .and_then(|bytes| bytes.last().copied())
    .is_some_and(|value| value != 0);
    (u8::from(enabled), u8::from(capable))
}

/// The level of the connectivity of the network.
///
/// The machine of Windows answers `InternetAccess` when the route of
/// default is there and a name server answers; `LocalAccess` when the route
/// is there and no name server is; `None` when no route of default is there;
/// and `Unknown` when the routes cannot be read.
fn the_connectivity_level() -> u32 {
    let Ok(routes) = std::fs::read_to_string("/proc/net/route") else {
        return CONNECTIVITY_UNKNOWN;
    };
    let has_a_default_route = routes.lines().skip(1).any(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        fields.len() > 1 && fields[1] == "00000000"
    });
    if !has_a_default_route {
        return CONNECTIVITY_NONE;
    }
    let has_a_name_server = std::fs::read_to_string("/etc/resolv.conf")
        .unwrap_or_default()
        .lines()
        .any(|line| line.trim_start().starts_with("nameserver"));
    if has_a_name_server {
        CONNECTIVITY_INTERNET_ACCESS
    } else {
        CONNECTIVITY_LOCAL_ACCESS
    }
}

// -- the structures --------------------------------------------------------------

/// The bytes of `SYSTEM_DEVICE_INFORMATION`: the number of the disks, of
/// the floppies, of the cdroms, of the tapes, of the serial ports and of
/// the parallel ports, four bytes each.
///
/// The floppies and the tapes have no counterpart on Linux, and they are
/// zero; the machine of the tree answered zero for both.
fn the_bytes_of_the_devices() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(THE_SIZE_OF_THE_DEVICES);
    for number in [
        the_number_of_disks(),
        0,
        the_number_of_cdroms(),
        0,
        the_number_of_devices("ttyS"),
        the_number_of_devices("lp"),
    ] {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes
}

/// The bytes of an entry of `SYSTEM_PROCESSOR_POWER_INFORMATION`: the
/// number of the processor, the greatest frequency, the current one, the
/// limit, and the states and the limits of the idle and of the throttle.
///
/// The entry is of eighty bytes, and the box fills the four first fields:
/// the number of the processor and the two frequencies. The limits and the
/// states have no counterpart on Linux, and they are zero.
fn the_bytes_of_a_processor(number: u32, greatest: u32, current: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(THE_SIZE_OF_A_PROCESSOR);
    for field in [number, greatest, current, 0] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    bytes.resize(THE_SIZE_OF_A_PROCESSOR, 0);
    bytes
}

/// The bytes of `SYSTEM_SECUREBOOT_INFORMATION`: whether the secure boot is
/// on, and whether the machine can have it.
fn the_bytes_of_the_secure_boot() -> Vec<u8> {
    let (enabled, capable) = the_secure_boot();
    let mut bytes = Vec::with_capacity(THE_SIZE_OF_THE_SECURE_BOOT);
    bytes.push(enabled);
    bytes.push(capable);
    bytes
}

// -- the calls -------------------------------------------------------------------

/// The name of the library of a call, in the shape the table of the box
/// uses: the name without the extension, and `kernel32` for a call that
/// names no library.
fn the_name_of_the_library(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return "kernel32".to_string();
    }
    let without_extension = name
        .strip_suffix(".dll")
        .or_else(|| name.strip_suffix(".DLL"))
        .unwrap_or(name);
    without_extension.to_ascii_lowercase()
}

/// Whether the library is one the box answers by itself, so that `#DllLoad`
/// of it does not need a guest.
pub fn the_library_is_carried(name: &str) -> bool {
    matches!(
        the_name_of_the_library(name).as_str(),
        "kernel32" | "ntdll" | "netapi32" | "wtsapi32" | "iphlpapi"
    )
}

/// The answer of the box to a call of a library of Windows, when the call
/// is one of the APIs the box carries. `None` leaves the call to the guest.
pub fn the_call_is_answered(
    call: &mut NativeCall,
) -> Option<Result<NativeResult, NativeFailure>> {
    let library = the_name_of_the_library(&call.library);
    let function = call.function.to_ascii_lowercase();
    match (library.as_str(), function.as_str()) {
        ("kernel32", "getdurationformat") => the_duration_is_formatted(call, false),
        ("kernel32", "getdurationformatex") => the_duration_is_formatted(call, true),
        ("ntdll", "ntquerysysteminformation") => the_system_information_is_answered(call),
        ("wtsapi32", "wtsquerysessioninformation") => the_session_is_asked(call),
        // A block the box made is let go of here; a block the guest made is
        // let go of by the guest, and so is a call that names no pointer.
        ("wtsapi32", "wtsfreememory") => the_block_is_freed(call, 0),
        ("netapi32", "netgroupenum") => the_groups_are_enumerated(call),
        ("netapi32", "netgroupgetinfo") => the_group_is_asked(call),
        ("netapi32", "netgroupgetusers") => the_members_are_asked(call),
        ("netapi32", "netapibufferfree") => the_block_is_freed(call, NERR_SUCCESS as i64),
        ("iphlpapi", "getnetworkconnectivityhint") => the_connectivity_hint_is_answered(call),
        _ => None,
    }
}

/// Whether the call is one of the two tables of handles of
/// `NtQuerySystemInformation`, which the box answers with the table of the
/// guest.
///
/// The guest answers the length it needs as zero when the buffer is too
/// small, and a script that grows its buffer by that length never leaves
/// its loop (measured with the two scripts of the corpus of the box).
pub fn the_call_is_a_table_of_handles(call: &NativeCall) -> bool {
    the_name_of_the_library(&call.library) == "ntdll"
        && call.function.eq_ignore_ascii_case("NtQuerySystemInformation")
        && call.arguments.len() >= 4
        && matches!(the_number(&call.arguments[0]), 0x10 | 0x40)
}

/// A `free` of a pointer: the block of the box is let go of here, and a
/// pointer that the box did not make -- or a call that names none -- is left
/// to the guest, which is the one that made it.
fn the_block_is_freed(
    call: &mut NativeCall,
    answer: i64,
) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.is_empty() {
        return None;
    }
    the_block_of_the_box_is_freed(the_number(&call.arguments[0]))
        .then(|| Ok(the_answer(call.returns, answer)))
}

/// `NtQuerySystemInformation` of the three classes the box carries.
///
/// The rules are the ones measured on the machine of the tree: the class of
/// the devices answers only when the buffer is of exactly twenty-four
/// bytes; the class of the processors answers when the buffer holds the
/// table; and the class of the secure boot answers when the buffer holds
/// two bytes. A buffer that is too small is `STATUS_INFO_LENGTH_MISMATCH`
/// with the length the class needs, and nothing is written in it.
fn the_system_information_is_answered(
    call: &mut NativeCall,
) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() < 4 {
        return None;
    }
    let class = the_number(&call.arguments[0]);
    let address = match &call.arguments[1].value {
        NativeValue::Integer(address) => *address,
        _ => return None,
    };
    let length = the_number(&call.arguments[2]).max(0) as usize;
    let (bytes, exact) = match class {
        SYSTEM_DEVICE_INFORMATION => (the_bytes_of_the_devices(), true),
        SYSTEM_SECUREBOOT_INFORMATION => (the_bytes_of_the_secure_boot(), false),
        SYSTEM_PROCESSOR_POWER_INFORMATION => {
            let (greatest, current) = the_frequencies();
            let table: Vec<u8> = (0..the_number_of_processors())
                .flat_map(|number| the_bytes_of_a_processor(number, greatest, current))
                .collect();
            (table, false)
        }
        _ => return None,
    };
    let need = bytes.len();
    let fits = if exact {
        length == need
    } else {
        length >= need
    };
    let status = if fits {
        the_memory_is_written(address, &bytes);
        STATUS_SUCCESS
    } else {
        STATUS_INFO_LENGTH_MISMATCH
    };
    the_output_is_written(&mut call.arguments[3], need as i64);
    Some(Ok(the_answer(call.returns, status as i64)))
}

/// `WTSQuerySessionInformation` of the class `WTSIsRemoteSession`.
///
/// The session of the box is the session of the machine: it is not a
/// session of a remote desktop, and the value is zero. The size is the one
/// the machine of the tree answered, one, and the block holds a whole
/// number of four bytes, because a script reads the value as one.
fn the_session_is_asked(call: &mut NativeCall) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() < 5 || the_number(&call.arguments[2]) != WTS_IS_REMOTE_SESSION {
        return None;
    }
    let address = the_block_of_the_box(vec![0u8; 8]);
    the_output_is_written(&mut call.arguments[3], address);
    the_output_is_written(&mut call.arguments[4], 1);
    Some(Ok(the_answer(call.returns, 1)))
}

/// The block of an enumeration of the groups: the entries of the level, and
/// the texts they name.
///
/// The block of the entries is let go of when the script frees it; the texts
/// it names are not, because the script reads them after the call.
fn the_block_of_the_entries(names: &[String], with_a_comment: bool) -> i64 {
    let mut bytes: Vec<u8> = Vec::new();
    let mut addresses: Vec<i64> = Vec::new();
    for name in names {
        addresses.push(the_block_of_a_text(name));
        if with_a_comment {
            addresses.push(the_block_of_a_text(""));
        }
    }
    for address in addresses {
        bytes.extend_from_slice(&(address as u64).to_le_bytes());
    }
    the_block_of_the_box(bytes)
}

/// The members of a group of the machine, by the name of the group. The
/// names of Linux are compared without the case, the way the names of the
/// groups of Windows are.
fn the_members_of(group: &str) -> Option<Vec<String>> {
    the_groups()
        .into_iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(group))
        .map(|(_, members)| members)
}

/// `NetGroupEnum`: the groups of the machine.
///
/// The level `0` names the group alone and the level `1` names the group
/// and its comment; a comment of a group of Linux does not exist, and it is
/// an empty text. A buffer that is not `MAX_PREFERRED_LENGTH` and is too
/// small for the table is `ERROR_MORE_DATA`.
fn the_groups_are_enumerated(
    call: &mut NativeCall,
) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() < 7 {
        return None;
    }
    let level = the_number(&call.arguments[1]);
    if level != 0 && level != 1 {
        return None;
    }
    let groups = the_groups();
    let names: Vec<String> = groups.into_iter().map(|(name, _)| name).collect();
    let count = names.len() as i64;
    let wanted = (count * if level == 1 { 16 } else { 8 }) + 8;
    let room = the_number(&call.arguments[3]);
    let status = if room >= 0 && room < wanted {
        ERROR_MORE_DATA
    } else {
        let address = the_block_of_the_entries(&names, level == 1);
        the_output_is_written(&mut call.arguments[2], address);
        NERR_SUCCESS
    };
    for place in [4, 5] {
        the_output_is_written(&mut call.arguments[place], count);
    }
    Some(Ok(the_answer(call.returns, status as i64)))
}

/// `NetGroupGetInfo`: a group of the machine, by its name.
///
/// A group that the machine does not have is `NERR_GROUP_NOT_FOUND`.
fn the_group_is_asked(call: &mut NativeCall) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() < 4 {
        return None;
    }
    let level = the_number(&call.arguments[2]);
    if level != 0 && level != 1 {
        return None;
    }
    let group = the_text(&call.arguments[1]);
    if the_members_of(&group).is_none() {
        return Some(Ok(the_answer(call.returns, NERR_GROUP_NOT_FOUND as i64)));
    }
    let address = the_block_of_the_entries(&[group], level == 1);
    the_output_is_written(&mut call.arguments[3], address);
    Some(Ok(the_answer(call.returns, NERR_SUCCESS as i64)))
}

/// `NetGroupGetUsers`: the members of a group of the machine.
///
/// The level `0` names a member alone. A group that the machine does not
/// have is `NERR_GROUP_NOT_FOUND`.
fn the_members_are_asked(call: &mut NativeCall) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.len() < 7 {
        return None;
    }
    if the_number(&call.arguments[2]) != 0 {
        return None;
    }
    let group = the_text(&call.arguments[1]);
    let Some(members) = the_members_of(&group) else {
        return Some(Ok(the_answer(call.returns, NERR_GROUP_NOT_FOUND as i64)));
    };
    let count = members.len() as i64;
    let room = the_number(&call.arguments[4]);
    let status = if room >= 0 && room < count * 8 + 8 {
        ERROR_MORE_DATA
    } else {
        let address = the_block_of_the_entries(&members, false);
        the_output_is_written(&mut call.arguments[3], address);
        NERR_SUCCESS
    };
    for place in [5, 6] {
        the_output_is_written(&mut call.arguments[place], count);
    }
    Some(Ok(the_answer(call.returns, status as i64)))
}

/// `GetNetworkConnectivityHint`: the level and the cost of the connectivity
/// of the network.
///
/// The level comes from the route of default and from the name server of
/// the machine. The cost is not a fact a Linux machine carries, and it is
/// `Unknown`; the limits of the data and the roaming are not facts either,
/// and they are zero.
fn the_connectivity_hint_is_answered(
    call: &mut NativeCall,
) -> Option<Result<NativeResult, NativeFailure>> {
    if call.arguments.is_empty() {
        return None;
    }
    let address = match &call.arguments[0].value {
        NativeValue::Integer(address) => *address,
        _ => return None,
    };
    let mut bytes = Vec::with_capacity(20);
    for field in [the_connectivity_level(), CONNECTIVITY_UNKNOWN, 0, 0, 0] {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
    the_memory_is_written(address, &bytes);
    Some(Ok(the_answer(call.returns, 0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahk::dll::Convention;

    fn the_argument(kind: NativeType, value: i64, address: bool) -> NativeArg {
        NativeArg {
            kind,
            address,
            value: NativeValue::Integer(value),
        }
    }

    fn the_call(function: &str, arguments: Vec<NativeArg>) -> NativeCall {
        NativeCall {
            library: "kernel32".to_string(),
            function: function.to_string(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments,
        }
    }

    #[test]
    fn the_duration_of_the_machine_is_the_text_of_the_examples() {
        // The four examples of the corpus, and the duration of more than a
        // day: measured on the machine of the tree.
        assert_eq!(the_duration_text(817000 * 10000, None), "0:13:37");
        assert_eq!(
            the_duration_text(421337 * 10000, Some("hh:mm:ss.fff")),
            "00:07:01.337"
        );
        assert_eq!(
            the_duration_text(2520000 * 10000, Some("mm' Minutes")),
            "42 Minutes"
        );
        assert_eq!(
            the_duration_text(43140000 * 10000, Some("hh' Hours and 'mm' Minutes")),
            "11 Hours and 59 Minutes"
        );
        assert_eq!(the_duration_text(90000000 * 10000, None), "25:00:00");
        // The fractions of a second are the digits of a hundred nanoseconds.
        assert_eq!(the_duration_text(1500 * 10000, Some("s.f")), "1.5");
        assert_eq!(the_duration_text(1500 * 10000, Some("s.ff")), "1.50");
    }

    #[test]
    fn the_size_of_a_duration_is_the_characters_and_the_terminator() {
        // Both calls of a script answer the same number: eight for
        // `0:13:37` and thirteen for `00:07:01.337` (measured).
        let mut call = the_call(
            "GetDurationFormat",
            vec![
                the_argument(NativeType::UInt, 0x0400, false),
                the_argument(NativeType::UInt, 0, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Int64, 817000 * 10000, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Int, 0, false),
            ],
        );
        let answer = the_call_is_answered(&mut call).expect("the box answers").expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(8));
        // The `Ex` takes a text for the locale: the first call is not its
        // shape, and it is left to the guest.
        let mut call = the_call(
            "GetDurationFormatEx",
            vec![
                the_argument(NativeType::UInt, 0x0400, false),
                the_argument(NativeType::UInt, 0, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Int64, 817000 * 10000, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::Int, 0, false),
            ],
        );
        assert!(the_call_is_answered(&mut call).is_none());
    }

    #[test]
    fn the_classes_of_the_system_answer_the_lengths_that_were_measured() {
        // The class of the devices answers only a buffer of exactly
        // twenty-four bytes; the class of the secure boot answers a buffer
        // of two or more bytes; and a class the box does not carry is left
        // to the guest.
        let mut call = the_call(
            "NtQuerySystemInformation",
            vec![
                the_argument(NativeType::Int, SYSTEM_DEVICE_INFORMATION, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::UInt, 24, false),
                the_argument(NativeType::UInt, 0, true),
            ],
        );
        call.library = "ntdll".to_string();
        let answer = the_call_is_answered(&mut call).expect("the box answers").expect("the answer");
        assert_eq!(answer.value, NativeValue::Integer(STATUS_SUCCESS as i64));
        let NativeValue::Bytes(bytes) = &call.arguments[3].value else {
            panic!("the length comes back in the argument");
        };
        assert_eq!(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), 24);

        let mut call = the_call(
            "NtQuerySystemInformation",
            vec![
                the_argument(NativeType::Int, SYSTEM_DEVICE_INFORMATION, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::UInt, 4096, false),
                the_argument(NativeType::UInt, 0, true),
            ],
        );
        call.library = "ntdll".to_string();
        let answer = the_call_is_answered(&mut call).expect("the box answers").expect("the answer");
        assert_eq!(
            answer.value,
            NativeValue::Integer(STATUS_INFO_LENGTH_MISMATCH as i64)
        );

        let mut call = the_call(
            "NtQuerySystemInformation",
            vec![
                the_argument(NativeType::Int, SYSTEM_SECUREBOOT_INFORMATION, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::UInt, 1, false),
                the_argument(NativeType::UInt, 0, true),
            ],
        );
        call.library = "ntdll".to_string();
        let answer = the_call_is_answered(&mut call).expect("the box answers").expect("the answer");
        assert_eq!(
            answer.value,
            NativeValue::Integer(STATUS_INFO_LENGTH_MISMATCH as i64)
        );

        let mut call = the_call(
            "NtQuerySystemInformation",
            vec![
                the_argument(NativeType::Int, 0x10, false),
                the_argument(NativeType::Ptr, 0, false),
                the_argument(NativeType::UInt, 4096, false),
                the_argument(NativeType::UInt, 0, true),
            ],
        );
        call.library = "ntdll".to_string();
        assert!(the_call_is_answered(&mut call).is_none());
    }

    #[test]
    fn the_groups_of_the_machine_are_the_lines_of_the_files() {
        // The members of a group are the ones its line names and the users
        // whose primary group it is.
        let groups = "root:x:0:\nusers:x:100:alice,bob\nwheel:x:10:carol\n";
        let users = "root:x:0:0:root:/root:/bin/sh\nalice:x:1000:100::/home/alice:/bin/sh\ndave:x:1001:10::/home/dave:/bin/sh\n";
        let all = the_groups_of(groups, users);
        assert_eq!(all.len(), 3);
        // The user whose primary group is `root` is a member of it.
        assert_eq!(all[0], ("root".to_string(), vec!["root".to_string()]));
        assert_eq!(
            all[1],
            (
                "users".to_string(),
                vec!["alice".to_string(), "bob".to_string()]
            )
        );
        assert_eq!(
            all[2],
            ("wheel".to_string(), vec!["carol".to_string(), "dave".to_string()])
        );
    }

    #[test]
    fn an_entry_of_a_processor_is_of_eighty_bytes() {
        let bytes = the_bytes_of_a_processor(3, 4000, 2500);
        assert_eq!(bytes.len(), THE_SIZE_OF_A_PROCESSOR);
        assert_eq!(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), 3);
        assert_eq!(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]), 4000);
        assert_eq!(u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]), 2500);
        assert!(bytes[16..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn a_block_the_box_did_not_make_is_not_freed_by_the_box() {
        // The blocks of the box are the ones it made: a pointer it does not
        // hold is left to the guest, which is the one that made it. A `free`
        // of the buffer of a function the box does not carry -- the
        // `NetLocalGroupEnum` of the guest -- has to reach the guest.
        let block = the_block_of_the_box(vec![0u8; 8]);
        assert!(the_block_of_the_box_is_freed(block));
        assert!(!the_block_of_the_box_is_freed(block));
        assert!(!the_block_of_the_box_is_freed(0x1234));
        assert!(!the_block_of_the_box_is_freed(0));
    }

    #[test]
    fn a_free_that_names_no_pointer_is_left_to_the_guest() {
        // A call that names no pointer is not one the box answers: the box
        // did not make the block, and the guest is the one that answers.
        let mut call = the_call("NetApiBufferFree", Vec::new());
        call.library = "netapi32".to_string();
        assert!(the_call_is_answered(&mut call).is_none());
        let mut call = the_call("WTSFreeMemory", Vec::new());
        call.library = "wtsapi32".to_string();
        assert!(the_call_is_answered(&mut call).is_none());
    }

    #[test]
    fn the_libraries_the_box_carries_are_the_ones_it_answers() {
        assert!(the_library_is_carried("netapi32.dll"));
        assert!(the_library_is_carried("NTDLL"));
        assert!(the_library_is_carried("wtsapi32"));
        assert!(the_library_is_carried("iphlpapi.dll"));
        assert!(!the_library_is_carried("user32.dll"));
        assert!(!the_library_is_carried("libc.so.6"));
    }
}
