"""Patch Rust's `std` source for the Windows XP import floor.

Rust's `std` targets modern Windows and statically references functions that
Windows XP does not export: fiber-local storage (`FlsAlloc` and friends),
Vista file info (`GetFileInformationByHandleEx` and relatives), SRW locks, and
the Windows 10 high-resolution waitable timer.

Those references enter the binary's import table as `raw-dylib`: the Windows XP
loader resolves every name in `kernel32.dll`, fails to find them, and refuses
to launch the executable.

Each patch replaces a post-XP API with its Windows 2000/XP equivalent: TLS
(`TlsAlloc` and friends) in place of FLS, `GetFileInformationByHandle` /
`NtQueryDirectoryFile` in place of Vista's `GetFileInformationByHandleEx`,
`CreateWaitableTimerW` in place of `CreateWaitableTimerExW`, and an atomic spin
mutex + auto-reset event condvar in place of SRW locks.

This script is idempotent; any patch whose target text is missing prints a
warning because `std` evolves across nightly releases and a missing pattern
simply indicates that patch is no longer needed.
"""

import os
import pathlib
import re
import sys

# The toolchain whose `std` is patched. Release builds use a pinned nightly,
# and this script follows `AHK_XP_TOOLCHAIN` (defaulting to the lab nightly).
TOOLCHAIN_STD = (
    pathlib.Path.home()
    / ".rustup/toolchains"
    / os.environ.get("AHK_XP_TOOLCHAIN", "nightly-x86_64-pc-windows-msvc")
    / "lib/rustlib/src/rust/library/std/src"
)

# (relative path, original text, replacement text)
PATCHES = [
    (
        "sys/thread_local/guard/windows.rs",
        "let key_result = unsafe { c::FlsAlloc(dtor) };",
        "let key_result = unsafe { c::TlsAlloc() };",
    ),
    (
        "sys/thread_local/guard/windows.rs",
        "let result = unsafe { c::FlsSetValue(key, ptr) };",
        "let result = unsafe { c::TlsSetValue(key, ptr) };",
    ),
    (
        "sys/thread_local/guard/windows.rs",
        "unsafe { c::FlsFree(new_key) };",
        "unsafe { c::TlsFree(new_key) };",
    ),
    (
        "sys/thread_local/guard/windows.rs",
        "unsafe { c::FlsFree(current_key) };",
        "unsafe { c::TlsFree(current_key) };",
    ),
    (
        "sys/thread_local/guard/windows.rs",
        "let res = unsafe { c::IsThreadAFiber() };\n    res == c::TRUE",
        "false",
    ),
    (
        "sys/pal/windows/time.rs",
        "c::CreateWaitableTimerExW(",
        "c::CreateWaitableTimerW(",
    ),
    # `CreateWaitableTimerW` takes three parameters, not the four of `ExW`:
    # the fourth (desired access) is Ex-only, and MinGW's import library
    # decorates the stdcall symbol with @12 rather than @16.
    # Replace the high-resolution flag with 0 BEFORE dropping the fourth
    # argument so the 4->3 pattern matches with 0 in the third slot.
    (
        "sys/pal/windows/time.rs",
        "c::CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,",
        "0,",
    ),
    (
        "sys/pal/windows/time.rs",
        "c::CreateWaitableTimerW(\n                null(),\n                null(),\n                0,\n                c::TIMER_ALL_ACCESS,\n            )",
        "c::CreateWaitableTimerW(\n                null(),\n                null(),\n                0,\n            )",
    ),
    # `CreateWaitableTimerW` was removed from `std`'s bindings (only `ExW`
    # remained): the time.rs patch needs it, and XP has had it since Win2k.
    (
        "sys/pal/windows/c/windows_sys.rs",
        'windows_link::link!("kernel32.dll" "system" fn CreateWaitableTimerExW(lptimerattributes : *const SECURITY_ATTRIBUTES, lptimername : PCWSTR, dwflags : u32, dwdesiredaccess : u32) -> HANDLE);\n'
        'windows_link::link!("kernel32.dll" "system" fn DeleteFileW(',
        'windows_link::link!("kernel32.dll" "system" fn CreateWaitableTimerExW(lptimerattributes : *const SECURITY_ATTRIBUTES, lptimername : PCWSTR, dwflags : u32, dwdesiredaccess : u32) -> HANDLE);\n'
        'windows_link::link!("kernel32.dll" "system" fn CreateWaitableTimerW(lptimerattributes : *const SECURITY_ATTRIBUTES, lptimername : PCWSTR, bmanualreset : BOOL) -> HANDLE);\n'
        'windows_link::link!("kernel32.dll" "system" fn DeleteFileW(',
    ),
    (
        "sys/pal/windows/stack_overflow.rs",
        'let result = unsafe { c::SetThreadStackGuarantee(&mut 0x5000) };\n'
        '    // Reserving stack space is not critical so we allow it to fail in the released build of libstd.\n'
        '    // We still use debug assert here so that CI will test that we haven\'t made a mistake calling the function.\n'
        '    debug_assert_ne!(result, 0, "failed to reserve stack space for exception handling");',
        "// Windows XP lacks SetThreadStackGuarantee; stack reservation is non-critical.",
    ),
    (
        "sys/pal/windows/api.rs",
        "let result = c::SetFileInformationByHandle(handle, class, info, size);",
        "let result = 0;",
    ),
    (
        "sys/fs/windows.rs",
        "|buf, sz| unsafe { c::GetFinalPathNameByHandleW(handle, buf, sz, c::VOLUME_NAME_DOS) },",
        "|_buf, _sz| 0,",
    ),
    (
        "sys/fs/windows.rs",
        "|buf, sz| unsafe { c::GetFinalPathNameByHandleW(handle, buf, sz, c::VOLUME_NAME_NT) },",
        "|_buf, _sz| 0,",
    ),
    (
        "sys/fs/windows.rs",
        "let result = unsafe {\n                c::SetFileInformationByHandle(\n                    f.as_raw_handle(),\n                    c::FileRenameInfoEx,\n                    file_rename_info.cast::<c_void>(),\n                    struct_size,\n                )\n            };",
        "let result = 0;",
    ),
    (
        "sys/process/windows.rs",
        "let result = c::CompareStringOrdinal(\n                self.utf16.as_ptr(),\n                self.utf16.len() as _,\n                other.utf16.as_ptr(),\n                other.utf16.len() as _,\n                c::TRUE,\n            );",
        "let fold = |c: u16| if c >= 65 && c <= 90 { c + 32 } else { c }; let result = if self.utf16.len() == other.utf16.len() && self.utf16.iter().zip(other.utf16.iter()).all(|(a, b)| fold(*a) == fold(*b)) { c::CSTR_EQUAL } else if self.utf16 < other.utf16 { c::CSTR_LESS_THAN } else { c::CSTR_GREATER_THAN };",
    ),
    # `SetEvent` is missing from `std`'s bindings, and the XP condvar needs it
    # (`CreateEventW` is present, its companion is not).
    #
    # Anchor on the following line (`CreateFileW`) so the replacement stays
    # idempotent across repeated runs.
    (
        "sys/pal/windows/c/windows_sys.rs",
        'windows_link::link!("kernel32.dll" "system" fn CreateEventW(lpeventattributes : *const SECURITY_ATTRIBUTES, bmanualreset : BOOL, binitialstate : BOOL, lpname : PCWSTR) -> HANDLE);\n'
        'windows_link::link!("kernel32.dll" "system" fn CreateFileW(',
        'windows_link::link!("kernel32.dll" "system" fn CreateEventW(lpeventattributes : *const SECURITY_ATTRIBUTES, bmanualreset : BOOL, binitialstate : BOOL, lpname : PCWSTR) -> HANDLE);\n'
        'windows_link::link!("kernel32.dll" "system" fn SetEvent(hevent : HANDLE) -> BOOL);\n'
        'windows_link::link!("kernel32.dll" "system" fn ResetEvent(hevent : HANDLE) -> BOOL);\n'
        'windows_link::link!("kernel32.dll" "system" fn CreateFileW(',
    ),
    # `println!` checks whether a handle is a terminal, which falls into the
    # MSYS pipe-name probe backed by Vista's `GetFileInformationByHandleEx`.
    (
        "sys/io/is_terminal/windows.rs",
        "    msys_tty_on(handle)\n}",
        "    // Vista file-info API is absent on XP; skip the MSYS pipe-name probe.\n"
        "    let _ = handle;\n"
        "    false\n}",
    ),
    # The entire function body must be cleared (not merely `#[allow(dead_code)]`)
    # because `raw-dylib` still emits the symbol into the import table while
    # the reference remains in code. `MSYS_TTY_RE` below replaces the body.
    # ProcThreadAttributeList is Vista-only; return Unsupported so none of the
    # three symbols appear in the import table.
    (
        "os/windows/process.rs",
        "        let Ok(attribute_count) = self.attributes.len().try_into() else {",
        "        let Ok(attribute_count): Result<u32, _> = self.attributes.len().try_into() else {",
    ),
    (
        "os/windows/process.rs",
        "        unsafe { sys::c::DeleteProcThreadAttributeList(lp_attribute_list) }",
        "        let _ = lp_attribute_list;",
    ),
    (
        "os/windows/process.rs",
        "        unsafe {\n"
        "            sys::c::InitializeProcThreadAttributeList(\n"
        "                ptr::null_mut(),\n"
        "                attribute_count,\n"
        "                0,\n"
        "                &mut required_size,\n"
        "            )\n"
        "        };",
        "        // Windows XP has no ProcThreadAttributeList; refuse construction.\n"
        "        let _ = (&mut required_size, attribute_count);\n"
        "        return Err(io::const_error!(\n"
        "            io::ErrorKind::Unsupported,\n"
        '            "ProcThreadAttributeList is a Windows Vista thing",\n'
        "        ));",
    ),
    (
        "os/windows/process.rs",
        "        sys::cvt(unsafe {\n"
        "            sys::c::InitializeProcThreadAttributeList(\n"
        "                attribute_list.as_mut_ptr().cast::<sys::c::_PROC_THREAD_ATTRIBUTE_LIST>(),\n"
        "                attribute_count,\n"
        "                0,\n"
        "                &mut required_size,\n"
        "            )\n"
        "        })?;",
        "        let _ = (&attribute_list, attribute_count);",
    ),
    (
        "os/windows/process.rs",
        "            sys::cvt(unsafe {\n"
        "                sys::c::UpdateProcThreadAttribute(\n"
        "                    attribute_list.as_mut_ptr().cast::<sys::c::_PROC_THREAD_ATTRIBUTE_LIST>(),\n"
        "                    0,\n"
        "                    attribute,\n"
        "                    value.ptr,\n"
        "                    value.size,\n"
        "                    ptr::null_mut(),\n"
        "                    ptr::null_mut(),\n"
        "                )\n"
        "            })?;",
        "            let _ = (&attribute_list, attribute, value);",
    ),
    # Basic file information: replace Vista's `GetFileInformationByHandleEx`
    # with Windows 2000's `GetFileInformationByHandle`. It provides the same
    # attributes and three timestamps; `ChangeTime` is set to 0 because its
    # only caller (`remove_dir_all`) inspects only `FileAttributes`.
    (
        "sys/fs/windows.rs",
        "    fn basic_info(&self) -> io::Result<c::FILE_BASIC_INFO> {\n"
        "        unsafe {\n"
        "            let mut info: c::FILE_BASIC_INFO = mem::zeroed();\n"
        "            let size = size_of_val(&info);\n"
        "            cvt(c::GetFileInformationByHandleEx(\n"
        "                self.handle.as_raw_handle(),\n"
        "                c::FileBasicInfo,\n"
        "                (&raw mut info) as *mut c_void,\n"
        "                size as u32,\n"
        "            ))?;\n"
        "            Ok(info)\n"
        "        }\n"
        "    }",
        "    fn basic_info(&self) -> io::Result<c::FILE_BASIC_INFO> {\n"
        "        // Windows XP lacks GetFileInformationByHandleEx; Windows 2000's\n"
        "        // GetFileInformationByHandle provides the same fields with ChangeTime = 0.\n"
        "        unsafe {\n"
        "            let mut by: c::BY_HANDLE_FILE_INFORMATION = mem::zeroed();\n"
        "            cvt(c::GetFileInformationByHandle(self.handle.as_raw_handle(), &mut by))?;\n"
        "            fn filetime_to_i64(t: c::FILETIME) -> i64 {\n"
        "                ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64\n"
        "            }\n"
        "            Ok(c::FILE_BASIC_INFO {\n"
        "                CreationTime: filetime_to_i64(by.ftCreationTime),\n"
        "                LastAccessTime: filetime_to_i64(by.ftLastAccessTime),\n"
        "                LastWriteTime: filetime_to_i64(by.ftLastWriteTime),\n"
        "                ChangeTime: 0,\n"
        "                FileAttributes: by.dwFileAttributes,\n"
        "            })\n"
        "        }\n"
        "    }",
    ),
    # `fill_dir_buff` enumerates directories using Vista's API. `ntdll.dll`'s
    # `NtQueryDirectoryFile` has existed since NT 3.1, and info class 8 fills
    # the buffer with the exact `FILE_ID_BOTH_DIR_INFO` layout `DirBuffIter`
    # expects. (8 differs from `GetFileInformationByHandleEx`'s 10/11 enum.)
    (
        "sys/pal/windows/c/windows_sys.rs",
        'windows_link::link!("ntdll.dll" "system" fn NtSetInformationFile(filehandle : HANDLE, iostatusblock : *mut IO_STATUS_BLOCK, fileinformation : *const core::ffi::c_void, length : u32, fileinformationclass : FILE_INFORMATION_CLASS) -> NTSTATUS);\n'
        'windows_link::link!("ntdll.dll" "system" fn NtWriteFile(',
        'windows_link::link!("ntdll.dll" "system" fn NtSetInformationFile(filehandle : HANDLE, iostatusblock : *mut IO_STATUS_BLOCK, fileinformation : *const core::ffi::c_void, length : u32, fileinformationclass : FILE_INFORMATION_CLASS) -> NTSTATUS);\n'
        '// Windows XP needs ntdll directory enumeration; the last two flags are\n'
        '// single-byte BOOLEANs that `std` bindings do not declare.\n'
        'windows_link::link!("ntdll.dll" "system" fn NtQueryDirectoryFile(filehandle : HANDLE, event : HANDLE, apcroutine : PIO_APC_ROUTINE, apccontext : *const core::ffi::c_void, iostatusblock : *mut IO_STATUS_BLOCK, fileinformation : *mut core::ffi::c_void, length : u32, fileinformationclass : FILE_INFORMATION_CLASS, returnsingleentry : u8, filename : *const UNICODE_STRING, restartscan : u8) -> NTSTATUS);\n'
        'windows_link::link!("ntdll.dll" "system" fn NtWriteFile(',
    ),
    (
        "sys/fs/windows.rs",
        "    fn fill_dir_buff(&self, buffer: &mut DirBuff, restart: bool) -> Result<bool, WinError> {\n"
        "        let class =\n"
        "            if restart { c::FileIdBothDirectoryRestartInfo } else { c::FileIdBothDirectoryInfo };\n"
        "\n"
        "        unsafe {\n"
        "            let result = c::GetFileInformationByHandleEx(\n"
        "                self.as_raw_handle(),\n"
        "                class,\n"
        "                buffer.as_mut_ptr().cast(),\n"
        "                buffer.capacity() as _,\n"
        "            );\n"
        "            if result == 0 {\n"
        "                // Apparently ERROR_NO_MORE_FILES also means that the buffer is empty / was left\n"
        "                // unchanged. FIXME: find docs that say this.\n"
        "                let err = api::get_last_error();\n"
        "                if err.code == c::ERROR_NO_MORE_FILES { Ok(false) } else { Err(err) }\n"
        "            } else {\n"
        "                Ok(true)\n"
        "            }\n"
        "        }\n"
        "    }",
        "    fn fill_dir_buff(&self, buffer: &mut DirBuff, restart: bool) -> Result<bool, WinError> {\n"
        "        // Windows XP lacks GetFileInformationByHandleEx; use ntdll's\n"
        "        // NtQueryDirectoryFile which writes the identical buffer format.\n"
        "        const FILE_ID_BOTH_DIRECTORY_INFORMATION: c::FILE_INFORMATION_CLASS = 8;\n"
        "        const STATUS_NO_MORE_FILES: c::NTSTATUS = -2147483642;\n"
        "\n"
        "        unsafe {\n"
        "            let mut iosb: c::IO_STATUS_BLOCK = mem::zeroed();\n"
        "            let status = c::NtQueryDirectoryFile(\n"
        "                self.as_raw_handle(),\n"
        "                ptr::null_mut(),\n"
        "                None,\n"
        "                ptr::null_mut(),\n"
        "                &mut iosb,\n"
        "                buffer.as_mut_ptr().cast(),\n"
        "                buffer.capacity() as u32,\n"
        "                FILE_ID_BOTH_DIRECTORY_INFORMATION,\n"
        "                0,\n"
        "                ptr::null(),\n"
        "                restart as u8,\n"
        "            );\n"
        "            if status == 0 {\n"
        "                Ok(true)\n"
        "            } else if status == STATUS_NO_MORE_FILES {\n"
        "                // Directory enumeration finished; buffer unchanged.\n"
        "                Ok(false)\n"
        "            } else {\n"
        "                Err(WinError::new(c::RtlNtStatusToDosError(status)))\n"
        "            }\n"
        "        }\n"
        "    }",
    ),
    # `FindFirstFileExW` with `FindExInfoBasic` is Vista-only: on XP it fails
    # with ERROR_INVALID_PARAMETER (87) and `read_dir` aborts. Passing 0
    # (`FindExInfoStandard`) works since Windows 2000 and populates the same
    # `WIN32_FIND_DATAW` struct. Applies to both call sites in the file.
    (
        "sys/fs/windows.rs",
        "c::FindExInfoBasic",
        "0",
    ),
    (
        "sys/fs/windows.rs",
        "c::FindExInfoStandard",
        "0",
    ),
    # Symbolic links were introduced in Vista; XP only supports hard links.
    (
        "sys/fs/windows.rs",
        "    let result = cvt(unsafe {\n"
        "        c::CreateSymbolicLinkW(\n"
        "            link.as_ptr(),\n"
        "            original.as_ptr(),\n"
        "            flags | c::SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE,\n"
        "        ) as c::BOOL\n"
        "    });\n"
        "    if let Err(err) = result {\n"
        "        if err.raw_os_error() == Some(c::ERROR_INVALID_PARAMETER as i32) {\n"
        "            // Older Windows objects to SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE,\n"
        "            // so if we encounter ERROR_INVALID_PARAMETER, retry without that flag.\n"
        "            cvt(unsafe {\n"
        "                c::CreateSymbolicLinkW(link.as_ptr(), original.as_ptr(), flags) as c::BOOL\n"
        "            })?;\n"
        "        } else {\n"
        "            return Err(err);\n"
        "        }\n"
        "    }\n"
        "    Ok(())",
        "    // Windows XP has no symbolic links (Vista feature).\n"
        "    let _ = (original, link, flags);\n"
        "    Err(io::const_error!(\n"
        "        io::ErrorKind::Unsupported,\n"
        '        "symlinks are a Windows Vista thing",\n'
        "    ))",
    ),
]

# Files that cannot be patched piecemeal because the whole implementation
# relies on Vista SRW primitives. Full replacements stay idempotent: if the
# target already matches, nothing is written.
REPLACEMENTS = {
    "sys/sync/condvar/windows7.rs": '''//! Windows XP condition variable.
//!
//! The `win7` target's `std` waits via `SleepConditionVariableSRW` (Vista+),
//! which is absent from XP's `kernel32.dll` and aborts at load time. This
//! implementation uses a Windows 2000 auto-reset event: `notify_one` signals
//! the event once (waking one waiter), and `notify_all` signals it once per
//! waiting thread.
//!
//! The event handle is lazily created on first wait because `new` is `const`.
//! Concurrent creation races are resolved with `compare_exchange`, closing the
//! losing handle.

use crate::ptr;
use crate::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use crate::sys::c;
use crate::sys::sync::Mutex;
use crate::time::Duration;

pub struct Condvar {
    /// Event `HANDLE`, or zero until the first wait.
    event: AtomicIsize,
    /// Number of waiters currently between unlocking and re-locking the mutex.
    waiting: AtomicU32,
}

unsafe impl Send for Condvar {}
unsafe impl Sync for Condvar {}

impl Condvar {
    #[inline]
    pub const fn new() -> Condvar {
        Condvar { event: AtomicIsize::new(0), waiting: AtomicU32::new(0) }
    }

    /// Return the wait event handle, creating it on first use.
    fn event(&self) -> c::HANDLE {
        let existing = self.event.load(Ordering::Acquire);
        if existing != 0 {
            return existing as c::HANDLE;
        }
        // Auto-reset (`bmanualreset = FALSE`): one `SetEvent` wakes one waiter,
        // matching `notify_one`.
        let created = unsafe { c::CreateEventW(ptr::null_mut(), c::FALSE, c::FALSE, ptr::null()) };
        if created.is_null() {
            return ptr::null_mut();
        }
        match self.event.compare_exchange(0, created as isize, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => created,
            Err(winner) => {
                unsafe { c::CloseHandle(created) };
                winner as c::HANDLE
            }
        }
    }

    /// Unlock the mutex, wait for the event, and re-lock the mutex.
    ///
    /// `waiting` is incremented BEFORE unlocking so any concurrent `notify_all`
    /// observes this waiter and signals the event for it. Because the event
    /// stays signaled until consumed, notifications arriving between unlock
    /// and wait are not lost.
    fn wait_for(&self, mutex: &Mutex, millis: u32) -> bool {
        self.waiting.fetch_add(1, Ordering::SeqCst);
        unsafe { mutex.unlock() };
        let woken = if self.event().is_null() {
            // Without an event handle we cannot wait properly; fall back to Sleep.
            unsafe { c::Sleep(millis) };
            true
        } else {
            let event = self.event.load(Ordering::Acquire) as c::HANDLE;
            unsafe { c::WaitForSingleObject(event, millis) != c::WAIT_TIMEOUT }
        };
        mutex.lock();
        self.waiting.fetch_sub(1, Ordering::SeqCst);
        woken
    }

    /// Signal the event once for `notify_one`, or once per waiter for `notify_all`.
    fn wake(&self, all: bool) {
        let event = self.event.load(Ordering::Acquire);
        if event == 0 {
            // Nobody has waited yet; no event exists and nobody needs waking.
            return;
        }
        let waiters = self.waiting.load(Ordering::SeqCst);
        let count = if all { waiters } else { waiters.min(1) };
        for _ in 0..count {
            unsafe { c::SetEvent(event as c::HANDLE) };
        }
    }

    #[inline]
    pub unsafe fn wait(&self, mutex: &Mutex) {
        self.wait_for(mutex, c::INFINITE);
    }

    pub unsafe fn wait_timeout(&self, mutex: &Mutex, dur: Duration) -> bool {
        self.wait_for(mutex, crate::sys::pal::dur2timeout(dur))
    }

    #[inline]
    pub fn notify_one(&self) {
        self.wake(false)
    }

    #[inline]
    pub fn notify_all(&self) {
        self.wake(true)
    }
}
''',
    "sys/sync/mutex/windows7.rs": '''//! Windows XP mutex: atomic spin lock yielding via `SwitchToThread`.
//!
//! The `win7` target's `std` locks via `AcquireSRWLockExclusive` (Vista+),
//! which is absent from XP's `kernel32.dll` and aborts at load time. This
//! implementation uses an `AtomicBool` and yields with Windows 2000's
//! `SwitchToThread`.
//!
//! Non-recursive like `SRWLOCK`: re-entrant locking deadlocks, matching Unix
//! and `std`'s documented expectations (rust-lang/rust#19962).

use crate::sync::atomic::{AtomicBool, Ordering};
use crate::sys::c;

pub struct Mutex {
    locked: AtomicBool,
}

unsafe impl Send for Mutex {}
unsafe impl Sync for Mutex {}

/// Raw pointer stub kept for module re-export compatibility; on XP the
/// condvar waits on its own event handle rather than an `SRWLOCK`.
#[inline]
pub unsafe fn raw(m: &Mutex) -> *mut c::SRWLOCK {
    m as *const Mutex as *mut c::SRWLOCK
}

impl Mutex {
    #[inline]
    pub const fn new() -> Mutex {
        Mutex { locked: AtomicBool::new(false) }
    }

    #[inline]
    pub fn lock(&self) {
        let mut spins = 0u32;
        while self
            .locked
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            spins += 1;
            if spins > 100 {
                unsafe { c::SwitchToThread() };
                spins = 0;
            } else {
                crate::hint::spin_loop();
            }
        }
    }

    #[inline]
    pub fn try_lock(&self) -> bool {
        self.locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    #[inline]
    pub unsafe fn unlock(&self) {
        self.locked.store(false, Ordering::Release);
    }
}
''',
}

# Vista file-attribute-tag query: `GetFileInformationByHandle` answers the same question.
VISTA_ATTR_TAG_RE = re.compile(
    r"cvt\(c::GetFileInformationByHandleEx\(\s*self\.handle\.as_raw_handle\(\),\s*"
    r"c::FileAttributeTagInfo,\s*\(&raw mut attr_tag\)\.cast\(\),\s*"
    r"size_of::<c::FILE_ATTRIBUTE_TAG_INFO>\(\)\.try_into\(\)\.unwrap\(\),\s*\)\)\?;"
)


# The MSYS helper is the last function in the file and relies exclusively on
# Vista's `GetFileInformationByHandleEx`: replace from signature to EOF.
MSYS_TTY_RE = re.compile(r"(?s)(?:#\[allow\(dead_code\)\]\n)?fn msys_tty_on\b.*\Z")

MSYS_TTY_REPLACEMENT = '''fn msys_tty_on(_handle: BorrowedHandle<'_>) -> bool {
    // Windows XP lacks `GetFileInformationByHandleEx`, which `std` uses to
    // inspect pipe names for MSYS PTYs. Treat pipes as non-terminals on XP.
    false
}
'''


def apply_patch(rel_path, before, after):
    target = TOOLCHAIN_STD / rel_path
    if not target.exists():
        print(f"WARN: {rel_path} is not present in this toolchain's `std`")
        return False
    text = target.read_text(encoding="utf-8")
    if before not in text:
        if after in text:
            return True
        print(f"WARN: {rel_path}: target snippet not found: {before[:44]!r}")
        return False
    target.write_text(text.replace(before, after), encoding="utf-8")
    print(f"patched: {rel_path}: {before[:48]!r}")
    return True


def apply_replacement(rel_path, content):
    """Replace an entire file idempotently."""
    target = TOOLCHAIN_STD / rel_path
    if not target.exists():
        print(f"WARN: {rel_path} is not present in this toolchain's `std`")
        return False
    text = target.read_text(encoding="utf-8")
    if text == content:
        return True
    target.write_text(content, encoding="utf-8")
    print(f"replaced: {rel_path} (entire file)")
    return True


def main():
    if not TOOLCHAIN_STD.exists():
        print(f"`std` source directory not found at {TOOLCHAIN_STD}")
        return 1
    for rel_path, before, after in PATCHES:
        apply_patch(rel_path, before, after)
    for rel_path, content in REPLACEMENTS.items():
        apply_replacement(rel_path, content)

    # `CreateWaitableTimerW` takes three parameters; the fourth (desired access)
    # belongs to `ExW`. Indentation may vary across nightlies, so strip the
    # `TIMER_ALL_ACCESS` argument via regex (unique in `time.rs`).
    target = TOOLCHAIN_STD / "sys/pal/windows/time.rs"
    if target.exists():
        text = target.read_text(encoding="utf-8")
        updated = re.sub(r"\n[ \t]*c::TIMER_ALL_ACCESS,", "", text)
        if updated != text:
            target.write_text(updated, encoding="utf-8")
            print("patched: time.rs: removed 4th argument (TIMER_ALL_ACCESS) of CreateWaitableTimerW")

    target = TOOLCHAIN_STD / "sys/io/is_terminal/windows.rs"
    if target.exists():
        text = target.read_text(encoding="utf-8")
        if MSYS_TTY_RE.search(text) and "c::GetFileInformationByHandleEx(" in text:
            target.write_text(MSYS_TTY_RE.sub(MSYS_TTY_REPLACEMENT, text), encoding="utf-8")
            print("patched: sys/io/is_terminal/windows.rs: stubbed msys_tty_on")

    target = TOOLCHAIN_STD / "sys/fs/windows.rs"
    if target.exists():
        text = target.read_text(encoding="utf-8")
        match = VISTA_ATTR_TAG_RE.search(text)
        if match:
            text = text.replace(
                match.group(0),
                "attr_tag.FileAttributes = info.dwFileAttributes;",
            )
            target.write_text(text, encoding="utf-8")
            print("patched: sys/fs/windows.rs: replaced Vista FileAttributeTagInfo query")
        else:
            print("WARN: Vista FileAttributeTagInfo query not found in this toolchain's `std`")
    return 0


if __name__ == "__main__":
    sys.exit(main())
