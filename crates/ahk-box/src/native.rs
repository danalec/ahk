//! A call into a library of the machine.
//!
//! The `DllCall` of v2 is a call into a library: the library is
//! loaded, the function is found in it, and the arguments go in the
//! registers that the convention of the machine asks for. The shape of
//! the call is only known at the time of the call -- how many arguments
//! there are, and which of them are floats -- so the call goes through
//! a trampoline: the assembly fills the registers, and the answer comes
//! back in one of them.
//!
//! The trampoline was proved before it came here. The prototype in
//! `ahk_init/native_proto` answered thirteen cases on Windows and on the
//! lab box, and it is ported here as it is.
//!
//! Four things the prototype paid for once, and that are worth keeping:
//!
//! * The `asm!` of Rust does not take a name in the operand of an
//!   explicit register: `inout("r9") x => _` is a syntax error, and
//!   `inout("r9") _ => x` is what it wants.
//! * The block has to give the stack back -- `mov rsp, rbx` and `pop
//!   rbx` at the end -- or the epilogue of the function walks into the
//!   wrong stack.
//! * The stack that is saved has to live in a register the callee does
//!   not touch (`rbx`): a volatile one (`r10`) does not survive the call.
//! * `rbx` may not be an operand of the block on Linux -- the LLVM
//!   reserves it -- so it may only be used inside the text of the
//!   assembly.

use ahk::dll::{NativeCall, NativeFailure, NativeResult, NativeType, NativeValue};

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{GetLastError, SetLastError};

// -- the error of the machine ---------------------------------------------------

/// The error that the machine has.
///
/// The error of the machine is the error of the script: the script sees it
/// through the `A_LastError`, and the calls that the tree makes to find the
/// library and the function must not leave their own error behind.
///
/// On Windows the machine keeps the error in the place of the system, and
/// the tree asks the system for it -- the same place that the desktop asks
/// when it tells the error of the machine to the script.
#[cfg(target_os = "windows")]
fn the_last_error() -> u32 {
    unsafe { GetLastError() }
}

/// The error of the machine is the code that is given.
///
/// The system takes the error, and the next native call of the script sees
/// it: a call that does not touch the error leaves it alone.
#[cfg(target_os = "windows")]
fn the_last_error_is_set_to(code: u32) {
    unsafe { SetLastError(code) }
}

/// The error that the machine has on Unix (`errno` of the current thread).
#[cfg(unix)]
fn the_last_error() -> u32 {
    crate::errors::last_error() as u32
}

/// Write the `errno` of the current thread on Unix before calling into C.
#[cfg(unix)]
fn the_last_error_is_set_to(code: u32) {
    crate::errors::set_last_error(code as i64);
}

#[cfg(not(any(target_os = "windows", unix)))]
fn the_last_error() -> u32 {
    0
}

#[cfg(not(any(target_os = "windows", unix)))]
fn the_last_error_is_set_to(_code: u32) {}

// -- the machine ---------------------------------------------------------------

/// One argument of a native call, in the shape the machine wants.
///
/// The shape is the one of the x64 call, and it is compiled on every target
/// so that the fallback of a machine that has no trampoline still names the
/// same types. On such a machine the fields are read by nobody, and that is
/// the point of the `allow`.
#[cfg_attr(
    not(any(
        all(target_arch = "x86_64", target_os = "windows"),
        all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
        all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
    )),
    allow(dead_code)
)]
enum Slot {
    /// An integer or a pointer.
    Integer(u64),
    /// A float of eight bytes.
    Float(f64),
    /// A float of four bytes.
    Float32(f32),
    /// The address of a block of bytes.
    Address(u64),
}

/// The call, prepared for the machine.
#[cfg_attr(
    not(any(
        all(target_arch = "x86_64", target_os = "windows"),
        all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
        all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
    )),
    allow(dead_code)
)]
struct Call {
    /// The address of the function.
    target: u64,
    /// The arguments, in the order they are given.
    arguments: Vec<Slot>,
    /// Indirect struct-return buffer (`x8` on AAPCS64; unused on x86-64 where
    /// `sret` is passed as the first pointer argument).
    #[allow(dead_code)]
    sret: u64,
    /// The place of the cell that holds the state of the call.
    ///
    /// The guard of a call looks for the return of the callee when the call
    /// faults, and the return is the place of the stack that the callee
    /// comes back to: the assembly writes it in the cell, and the guard
    /// reads it. The place is zero where there is no guard, and the field
    /// is read only by the guard of a machine of Windows.
    #[allow(dead_code)]
    the_place_of_the_state: u64,
}

/// The answer of a native call.
#[cfg_attr(
    not(any(
        all(target_arch = "x86_64", target_os = "windows"),
        all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
        all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
    )),
    allow(dead_code)
)]
struct Answer {
    /// The bits the function left in the first integer register (`RAX` / `X0`).
    bits: u64,
    /// The bits the function left in the second integer register (`RDX`) for
    /// 9..=16 byte struct returns on System V x86-64.
    bits_hi: u64,
    /// The bits the function left in the float register (`XMM0` / `D0`).
    float_bits: u64,
}

// -- the trampoline ------------------------------------------------------------

/// The call, on Windows.
///
/// The register of an argument is the one of its position: the first
/// four arguments go in RCX, RDX, R8 and R9, and the float of a
/// position goes in the XMM of the same position.
#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
#[inline(never)]
fn trampoline(call: Call) -> Answer {
    let mut gpr = [0u64; 4];
    let mut xmm = [0u64; 4];
    let mut stack: Vec<u64> = Vec::new();
    for (index, argument) in call.arguments.iter().enumerate() {
        match argument {
            Slot::Integer(value) | Slot::Address(value) => {
                if index < 4 {
                    gpr[index] = *value;
                } else {
                    stack.push(*value);
                }
            }
            Slot::Float(value) => {
                if index < 4 {
                    xmm[index] = value.to_bits();
                    // A function that takes a variable number of arguments
                    // reads the float of a position in the register of the
                    // integers as well.
                    gpr[index] = value.to_bits();
                } else {
                    stack.push(value.to_bits());
                }
            }
            Slot::Float32(value) => {
                let bits = value.to_bits() as u64;
                if index < 4 {
                    xmm[index] = bits;
                    gpr[index] = bits;
                } else {
                    stack.push(bits);
                }
            }
        }
    }
    let mut bits = 0u64;
    let mut float_bits = 0u64;
    unsafe {
        core::arch::asm!(
            // The floats, by position. They go first: the register of the
            // pointers is free after this.
            "movq xmm0, [rdx]",
            "movq xmm1, [rdx + 8]",
            "movq xmm2, [rdx + 16]",
            "movq xmm3, [rdx + 24]",
            // The stack: the shadow of the four registers, and the
            // arguments that do not fit in a register. The pointer of the
            // stack is kept in a register the callee does not touch.
            "push rbx",
            "mov rbx, rsp",
            "mov rdx, r9",
            "add rdx, 1",
            "shr rdx, 1",
            "shl rdx, 4",
            "add rdx, 32",
            "sub rsp, rdx",
            "and rsp, -16",
            "xor eax, eax",
            "2:",
            "cmp rax, r9",
            "jae 3f",
            "mov rdx, [rcx + rax*8]",
            "mov [rsp + 32 + rax*8], rdx",
            "inc rax",
            "jmp 2b",
            "3:",
            // The integers, by position.
            "mov rax, r8",
            "mov rcx, [rax]",
            "mov rdx, [rax + 8]",
            "mov r8, [rax + 16]",
            "mov r9, [rax + 24]",
            // The state of the call: the return of it, and the registers
            // that the callee has to give back. The guard of the call reads
            // it when the call faults.
            "lea rax, [rip + 4f]",
            "mov [r13], rax",
            "mov [r13 + 8], rbx",
            "mov [r13 + 16], rbp",
            "mov [r13 + 24], rdi",
            "mov [r13 + 32], rsi",
            "mov [r13 + 40], r12",
            "mov [r13 + 48], r14",
            "mov [r13 + 56], r15",
            "movdqu [r13 + 64], xmm6",
            "movdqu [r13 + 80], xmm7",
            "movdqu [r13 + 96], xmm8",
            "movdqu [r13 + 112], xmm9",
            "movdqu [r13 + 128], xmm10",
            "movdqu [r13 + 144], xmm11",
            "movdqu [r13 + 160], xmm12",
            "movdqu [r13 + 176], xmm13",
            "movdqu [r13 + 192], xmm14",
            "movdqu [r13 + 208], xmm15",
            // The call.
            "call r11",
            "4:",
            // The float of the answer comes first: the registers are
            // volatile.
            "movq r10, xmm0",
            // The stack goes back where it was.
            "mov rsp, rbx",
            "pop rbx",
            inout("r9") stack.len() => _,
            inout("rcx") stack.as_ptr() => _,
            inout("rdx") xmm.as_ptr() => _,
            inout("r8") gpr.as_ptr() => _,
            inout("r13") call.the_place_of_the_state => _,
            inout("r11") call.target => _,
            lateout("rax") bits,
            lateout("r10") float_bits,
            clobber_abi("win64"),
        );
    }
    Answer {
        bits,
        bits_hi: 0,
        float_bits,
    }
}

/// The call, on Linux, on macOS and on FreeBSD.
///
/// The register of an argument is the one of its class: the integers go
/// in RDI, RSI, RDX, RCX, R8 and R9, and the floats go in XMM0 to
/// XMM7.
///
/// WHY the three systems share it: all of them speak the System V ABI of
/// the sixty-four bits of the Intel. macOS is the stricter of them about
/// the alignment of the stack -- its libraries use the instructions that
/// fault on a misaligned operand -- and the stack here is aligned to
/// sixteen bytes before every call.
#[cfg(all(
    target_arch = "x86_64",
    any(target_os = "linux", target_os = "macos", target_os = "freebsd")
))]
#[inline(never)]
fn trampoline(call: Call) -> Answer {
    let mut gpr = [0u64; 8];
    let mut xmm = [0u64; 8];
    let mut stack: Vec<u64> = Vec::new();
    let mut integers = 0usize;
    let mut floats = 0usize;
    for argument in &call.arguments {
        match argument {
            Slot::Integer(value) | Slot::Address(value) => {
                if integers < 6 {
                    gpr[integers] = *value;
                } else {
                    stack.push(*value);
                }
                integers += 1;
            }
            Slot::Float(value) => {
                if floats < 8 {
                    xmm[floats] = value.to_bits();
                } else {
                    stack.push(value.to_bits());
                }
                floats += 1;
            }
            Slot::Float32(value) => {
                let bits = value.to_bits() as u64;
                if floats < 8 {
                    xmm[floats] = bits;
                } else {
                    stack.push(bits);
                }
                floats += 1;
            }
        }
    }
    // The number of the float registers goes in AL: a function that
    // takes a variable number of arguments reads it to know how many of
    // them it has to save.
    gpr[6] = floats.min(8) as u64;
    let mut bits = 0u64;
    let mut bits_hi = 0u64;
    let mut float_bits = 0u64;
    unsafe {
        core::arch::asm!(
            // The floats, by class. They go first: the register of the
            // pointers is free after this.
            "movq xmm0, [rsi]",
            "movq xmm1, [rsi + 8]",
            "movq xmm2, [rsi + 16]",
            "movq xmm3, [rsi + 24]",
            "movq xmm4, [rsi + 32]",
            "movq xmm5, [rsi + 40]",
            "movq xmm6, [rsi + 48]",
            "movq xmm7, [rsi + 56]",
            // The stack: the arguments that do not fit in a register. The
            // pointer of the stack is kept in a register the callee does
            // not touch.
            "push rbx",
            "mov rbx, rsp",
            "mov rdx, r9",
            "add rdx, 1",
            "shr rdx, 1",
            "shl rdx, 4",
            "sub rsp, rdx",
            "and rsp, -16",
            "xor eax, eax",
            "2:",
            "cmp rax, r9",
            "jae 3f",
            "mov rdx, [rcx + rax*8]",
            "mov [rsp + rax*8], rdx",
            "inc rax",
            "jmp 2b",
            "3:",
            // The integers, by class.
            "mov rax, r8",
            "mov rdi, [rax]",
            "mov rsi, [rax + 8]",
            "mov rdx, [rax + 16]",
            "mov rcx, [rax + 24]",
            "mov r8, [rax + 32]",
            "mov r9, [rax + 40]",
            // The number of the float registers, for a function that
            // takes a variable number of arguments.
            "mov al, [rax + 48]",
            // The call.
            "call r11",
            // The float of the answer comes first: the registers are
            // volatile.
            "movq r10, xmm0",
            // The stack goes back where it was.
            "mov rsp, rbx",
            "pop rbx",
            inout("r9") stack.len() => _,
            inout("rcx") stack.as_ptr() => _,
            inout("rsi") xmm.as_ptr() => _,
            inout("r8") gpr.as_ptr() => _,
            inout("r11") call.target => _,
            lateout("rax") bits,
            lateout("rdx") bits_hi,
            lateout("r10") float_bits,
            clobber_abi("sysv64"),
        );
    }
    Answer {
        bits,
        bits_hi,
        float_bits,
    }
}

/// The call, on the ARM of Apple.
///
/// The register of an argument is the one of its class, as on the x64: the
/// integers go in X0 to X7, and the floats go in D0 to D7. The arguments
/// that do not fit a register go on the stack, in words of eight bytes, and
/// the stack is aligned to sixteen bytes at the call.
///
/// WHY macOS alone: the ABI of Apple for the arm64 is not the one of the
/// generic ARM. On Apple the arguments of a function that takes a variable
/// number of them go in the registers, the way the named ones do; on Linux
/// they go on the stack. One trampoline cannot answer both, and a call
/// made with the wrong convention is a wrong answer -- which the tree
/// refuses rather than gives. The Linux of the ARM keeps refusing.
///
/// WHY X19 and X30 are saved by hand: X30 is the register of the return,
/// and `blr` writes it; X19 is the one that keeps the place of the stack
/// while the callee runs. Both are callee-saved by the ABI, and both come
/// back as they were before the call returns.
#[cfg(all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux")))]
#[inline(never)]
fn trampoline(call: Call) -> Answer {
    let mut gpr = [0u64; 8];
    let mut xmm = [0u64; 8];
    let mut stack: Vec<u64> = Vec::new();
    let mut integers = 0usize;
    let mut floats = 0usize;
    for argument in call.arguments.iter() {
        match argument {
            Slot::Integer(value) | Slot::Address(value) => {
                if integers < 8 {
                    gpr[integers] = *value;
                } else {
                    stack.push(*value);
                }
                integers += 1;
            }
            Slot::Float(value) => {
                if floats < 8 {
                    xmm[floats] = value.to_bits();
                } else {
                    stack.push(value.to_bits());
                }
                floats += 1;
            }
            Slot::Float32(value) => {
                // The callee that takes a float of four bytes reads the four
                // low bytes of the register, and the bits are the ones of the
                // value.
                let bits = value.to_bits() as u64;
                if floats < 8 {
                    xmm[floats] = bits;
                } else {
                    stack.push(bits);
                }
                floats += 1;
            }
        }
    }
    let mut bits = 0u64;
    let mut bits_hi = 0u64;
    let mut float_bits = 0u64;
    unsafe {
        core::arch::asm!(
            // The frame of this call: X19 and X30 are put on the stack, and
            // the place of them is the place the stack comes back to.
            "stp x19, x30, [sp, #-16]!",
            "mov x19, sp",
            // Save the AAPCS64 indirect result pointer (`x8`) before the loop uses `x5..x7`.
            "mov x8, x5",
            // The room of the arguments that go on the stack: as many words
            // as there are of them, in a number of sixteen bytes.
            "add x5, x3, #1",
            "bic x5, x5, #1",
            "lsl x5, x5, #4",
            "sub sp, sp, x5",
            "mov x6, xzr",
            "2:",
            "cmp x6, x3",
            "b.hs 3f",
            "ldr x7, [x2, x6, lsl #3]",
            "str x7, [sp, x6, lsl #3]",
            "add x6, x6, #1",
            "b 2b",
            "3:",
            // The pointers are kept in registers the callee does not touch
            // before they are read: X10 and X11 are free, and X16 is the
            // one the branch reads.
            "mov x10, x0",
            "mov x11, x1",
            "mov x16, x4",
            // The integers, by class, and the address of the call.
            "ldp x0, x1, [x10]",
            "ldp x2, x3, [x10, #16]",
            "ldp x4, x5, [x10, #32]",
            "ldp x6, x7, [x10, #48]",
            // The floats, by class.
            "ldp d0, d1, [x11]",
            "ldp d2, d3, [x11, #16]",
            "ldp d4, d5, [x11, #32]",
            "ldp d6, d7, [x11, #48]",
            // The call.
            "blr x16",
            // The float of the answer comes first: the registers are
            // volatile.
            "fmov x9, d0",
            // The stack goes back where it was.
            "mov sp, x19",
            "ldp x19, x30, [sp], #16",
            in("x0") gpr.as_ptr(),
            inout("x1") xmm.as_ptr() => bits_hi,
            inout("x2") stack.as_ptr() => _,
            inout("x3") stack.len() => _,
            inout("x4") call.target => _,
            inout("x5") call.sret => _,
            lateout("x0") bits,
            lateout("x9") float_bits,
            out("x6") _,
            out("x7") _,
            out("x8") _,
            out("x10") _,
            out("x11") _,
            out("x12") _,
            out("x13") _,
            out("x14") _,
            out("x15") _,
            out("x16") _,
            out("x17") _,
            out("d0") _,
            out("d1") _,
            out("d2") _,
            out("d3") _,
            out("d4") _,
            out("d5") _,
            out("d6") _,
            out("d7") _,
            out("v8") _,
            out("v9") _,
            out("v10") _,
            out("v11") _,
            out("v12") _,
            out("v13") _,
            out("v14") _,
            out("v15") _,
            out("v16") _,
            out("v17") _,
            out("v18") _,
            out("v19") _,
            out("v20") _,
            out("v21") _,
            out("v22") _,
            out("v23") _,
            out("v24") _,
            out("v25") _,
            out("v26") _,
            out("v27") _,
            out("v28") _,
            out("v29") _,
            out("v30") _,
            out("v31") _,
        );
    }
    Answer {
        bits,
        bits_hi,
        float_bits,
    }
}

/// The call, on a machine the trampoline does not know.
#[cfg(not(any(
    all(target_arch = "x86_64", target_os = "windows"),
    all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
    all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
)))]
fn trampoline(_call: Call) -> Answer {
    Answer {
        bits: 0,
        bits_hi: 0,
        float_bits: 0,
    }
}

/// Whether the machine has a trampoline.
#[cfg(any(
    all(target_arch = "x86_64", target_os = "windows"),
    all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
    all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
))]
const SUPPORTED: bool = true;

/// Whether the machine has a trampoline.
#[cfg(not(any(
    all(target_arch = "x86_64", target_os = "windows"),
    all(target_arch = "x86_64", any(target_os = "linux", target_os = "macos", target_os = "freebsd")),
    all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux"))
)))]
const SUPPORTED: bool = false;

// -- the loader ----------------------------------------------------------------

/// The library, on Windows.
#[cfg(target_os = "windows")]
mod loader {
    use std::ffi::{CString, c_void};
    use std::os::raw::c_char;

    unsafe extern "system" {
        fn LoadLibraryW(path: *const u16) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
        fn GetModuleHandleW(module: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    /// The library, loaded.
    ///
    /// An empty name is the process itself, and the handle of it is
    /// what the loader answers for it.
    pub fn load(path: &str) -> Option<usize> {
        let handle = if path.is_empty() {
            unsafe { GetModuleHandleW(std::ptr::null()) }
        } else {
            let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
            unsafe { LoadLibraryW(wide.as_ptr()) }
        };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }

    /// The function, in the library.
    pub fn symbol(module: usize, name: &str) -> Option<u64> {
        let Ok(name) = CString::new(name) else {
            return None;
        };
        let address = unsafe { GetProcAddress(module as *mut c_void, name.as_ptr()) };
        if address.is_null() {
            None
        } else {
            Some(address as u64)
        }
    }

    /// The library that is in the process already, and that is not loaded
    /// anew.
    ///
    /// The `DynaCall` of the AHK_H asks the machine for the function of the
    /// library when it makes the object, and it does not load the library:
    /// measured on both binaries of the fork, a library that is on disk and
    /// not in the process is not found when the object is made, while a
    /// `DllCall` of the same function loads it and runs.
    pub fn the_module_in_the_process(path: &str) -> Option<usize> {
        let wide: Vec<u16> = if path.is_empty() {
            Vec::new()
        } else {
            path.encode_utf16().chain(Some(0)).collect()
        };
        let handle = unsafe {
            GetModuleHandleW(if path.is_empty() {
                std::ptr::null()
            } else {
                wide.as_ptr()
            })
        };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }

    /// The library, closed.
    ///
    /// A library that a call loaded is closed when the call is done: a
    /// library that `#DllLoad` pinned is not closed.
    pub fn unload(module: usize) {
        unsafe { FreeLibrary(module as *mut c_void) };
    }

    /// The function among the standard modules of the machine, the way
    /// the reference searches them when a call names no library
    /// (`lib/DllCall.cpp`): user32 first for performance, then kernel32,
    /// comctl32 and gdi32; and the name with an `A` at the end when the
    /// bare name is not there (`MessageBox` -> `MessageBoxA`). The modules
    /// are the ones already in the process, and not loaded anew.
    pub fn standard_symbol(name: &str) -> Option<u64> {
        const MODULES: [&str; 4] = ["user32", "kernel32", "comctl32", "gdi32"];
        // The name with the "W" and the name with the "A": the script is
        // of two bytes a character, and the function that it names is the
        // one of two bytes a character.
        //
        // Measured on the binary of v1.1.37.02: the
        // `DllCall("LoadLibrary", "str", "gdiplus")` of a script of the v1
        // loads the library of the GDI+, and the tree looked for the
        // function of one byte a character: the machine looked for a
        // library of the name of "g".
        for wanted in [
            name.to_string(),
            format!("{name}W"),
            format!("{name}A"),
        ] {
            for module in MODULES {
                let wide: Vec<u16> = module.encode_utf16().chain(Some(0)).collect();
                let handle = unsafe { GetModuleHandleW(wide.as_ptr()) };
                if handle.is_null() {
                    continue;
                }
                if let Some(address) = symbol(handle as usize, &wanted) {
                    return Some(address);
                }
            }
        }
        None
    }
}

/// The library, on Linux, on macOS and on FreeBSD.
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
mod loader {
    use std::ffi::{CString, c_void};
    use std::os::raw::c_char;

    unsafe extern "C" {
        fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
        fn dlsym(module: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlclose(module: *mut c_void) -> i32;
    }

    const RTLD_NOW: i32 = 2;

    /// The handle that makes the search of a symbol go through every image
    /// the process has loaded, on Linux, on macOS and on FreeBSD.
    ///
    /// WHY: a call that names no library has the C library of the system --
    /// the `malloc`, the `strlen`, the `printf` of the script -- which is
    /// in every process. The handle is the one the manual of `dlsym` names
    /// for "every image loaded".
    ///
    /// WHY the value is not the same on the three: the manual of each
    /// machine says it, and the wrong value takes the tree down. The
    /// `RTLD_DEFAULT` of a Linux is the `NULL` (the global scope of the
    /// process), and the one of a Mac and of a FreeBSD is the `-2`.
    #[cfg(target_os = "linux")]
    const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();
    #[cfg(any(target_os = "macos", target_os = "freebsd"))]
    const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

    /// The library, loaded.
    ///
    /// An empty name is the process itself, and the loader answers for
    /// it the handle of the program.
    pub fn load(path: &str) -> Option<usize> {
        let handle = if path.is_empty() {
            unsafe { dlopen(std::ptr::null(), RTLD_NOW) }
        } else {
            let Ok(path) = CString::new(path) else {
                return None;
            };
            unsafe { dlopen(path.as_ptr(), RTLD_NOW) }
        };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }

    /// The function, in the library.
    pub fn symbol(module: usize, name: &str) -> Option<u64> {
        let Ok(name) = CString::new(name) else {
            return None;
        };
        let address = unsafe { dlsym(module as *mut c_void, name.as_ptr()) };
        if address.is_null() {
            None
        } else {
            Some(address as u64)
        }
    }

    /// The library, closed.
    ///
    /// A library that a call loaded is closed when the call is done: a
    /// library that `#DllLoad` pinned is not closed.
    pub fn unload(module: usize) {
        unsafe { dlclose(module as *mut c_void) };
    }

    /// A call that names no library is searched in every image the process
    /// has loaded, on Linux, on macOS and on FreeBSD.
    ///
    /// WHY the Linux is here too: the C library of the machine is in every
    /// process -- the `malloc`, the `strlen`, the `printf` of the script --
    /// and `DllCall("getpid", "Int")` is the call of the machine itself.
    /// The handle is the one the manual of `dlsym` names for "every image
    /// loaded", and it is `-2` on the three.
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
    pub fn standard_symbol(name: &str) -> Option<u64> {
        let Ok(name) = CString::new(name) else {
            return None;
        };
        let address = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
        if address.is_null() {
            None
        } else {
            Some(address as u64)
        }
    }
}

/// The library, on a machine the loader does not know.
#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd"
)))]
mod loader {
    /// The library, loaded.
    pub fn load(_path: &str) -> Option<usize> {
        None
    }

    /// The function, in the library.
    pub fn symbol(_module: usize, _name: &str) -> Option<u64> {
        None
    }

    /// The library, closed.
    pub fn unload(_module: usize) {}

    /// The standard modules of a call that names no library: none here.
    pub fn standard_symbol(_name: &str) -> Option<u64> {
        None
    }
}

// -- the names of the libraries ---------------------------------------------------

/// The frameworks that a script may name, and the name of each.
///
/// WHY a table: the frameworks of macOS are not on the path of the loader
/// of the machine, and a script that says `DllCall("CoreFoundation\fn")`
/// has to find the framework by the name of it.
#[cfg(target_os = "macos")]
const THE_FRAMEWORKS: [&str; 8] = [
    "CoreFoundation",
    "CoreGraphics",
    "CoreServices",
    "AppKit",
    "Foundation",
    "IOKit",
    "Security",
    "SystemConfiguration",
];

/// The place of the framework that the name says, if it is one of the
/// table.
///
/// WHY the name is read without the case: a script may write the name of
/// a framework in any case, and the place of the framework is the one of
/// the table.
#[cfg(target_os = "macos")]
fn the_place_of_the_framework(library: &str) -> Option<String> {
    for framework in THE_FRAMEWORKS {
        if framework.eq_ignore_ascii_case(library) {
            return Some(format!(
                "/System/Library/Frameworks/{framework}.framework/{framework}"
            ));
        }
    }
    None
}

/// The names that a library may have, on Windows.
///
/// WHY only one: the loader of Windows appends the `.dll` itself, and the
/// name that the script writes is the name of the library.
#[cfg(target_os = "windows")]
fn the_shapes_of_the_library(library: &str) -> Vec<String> {
    vec![library.to_string()]
}

/// The names that a library may have, on macOS.
///
/// WHY the order: the loader of a Mac appends nothing to a name, does not
/// try the `lib<name>.dylib`, and the frameworks are not on its path.
#[cfg(target_os = "macos")]
fn the_shapes_of_the_library(library: &str) -> Vec<String> {
    let mut shapes: Vec<String> = Vec::new();
    // A framework of the table: the name of the script is the name of
    // the framework.
    if let Some(place) = the_place_of_the_framework(library) {
        shapes.push(place);
    }
    // A path is the path: the script says where the library is.
    if library.contains('/') {
        shapes.push(library.to_string());
    }
    // A name that already says the extension is the name of the library.
    if library.ends_with(".dylib") || library.ends_with(".so") || library.ends_with(".dll") {
        shapes.push(library.to_string());
    }
    shapes.push(library.to_string());
    shapes.push(format!("{library}.dylib"));
    shapes.push(format!("lib{library}.dylib"));
    shapes
}

/// The names that a library may have, on Linux and on FreeBSD.
///
/// WHY the order: the loader of these machines wants the name of the file,
/// and a script that writes the name of the library without the extension
/// means the library of the `lib<name>.so`.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn the_shapes_of_the_library(library: &str) -> Vec<String> {
    let mut shapes: Vec<String> = Vec::new();
    // A path is the path: the script says where the library is.
    if library.contains('/') {
        shapes.push(library.to_string());
    }
    // A name that already says the extension is the name of the library.
    if library.ends_with(".so") {
        shapes.push(library.to_string());
    }
    shapes.push(library.to_string());
    shapes.push(format!("{library}.so"));
    shapes.push(format!("lib{library}.so"));
    // The name with the version: a library of Unix has the version in the
    // name of the file, and the script that writes `libc` does not know it.
    for soname in the_sonames_of_the_library(library) {
        shapes.push(soname);
    }
    shapes
}

/// The names with the version that the machine has of a library.
///
/// WHY: the loader of a machine of Unix wants the exact name of the file,
/// and the name of a library carries the version: `libc.so.7` on a FreeBSD
/// and `libc.so.6` on a Linux. A script that writes `libc` does not know
/// the version, and the machine does.
///
/// WHY these folders: `/lib` and `/usr/lib` are the ones of a Unix, and
/// `/usr/local/lib` is the one of a portage -- the X11 libraries of a
/// FreeBSD are there.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn the_sonames_of_the_library(library: &str) -> Vec<String> {
    const THE_FOLDERS: [&str; 4] = ["/lib", "/usr/lib", "/usr/local/lib", "/usr/lib64"];
    if library.is_empty() || library.contains('/') || library.contains('.') {
        return Vec::new();
    }
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>,
    > = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(library)
    {
        return cached.clone();
    }
    let prefix = format!("lib{library}.so.");
    let plain = format!("{library}.so.");
    let mut found: Vec<String> = Vec::new();
    for folder in THE_FOLDERS {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(&prefix) || name.starts_with(&plain))
            .collect();
        names.sort();
        for name in names {
            let shape = format!("{folder}/{name}");
            if !found.contains(&shape) {
                found.push(shape);
            }
        }
    }
    if let Ok(mut guard) = cache.lock() {
        guard.insert(library.to_string(), found.clone());
    }
    found
}

/// The names that a library may have, on a machine that has no loader.
#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd"
)))]
fn the_shapes_of_the_library(library: &str) -> Vec<String> {
    vec![library.to_string()]
}

/// The names that a library may have, in the order they are tried.
///
/// WHY a list of names: the machine of macOS does not know the name that
/// the script writes, and the first name that loads is the one that the
/// call uses.
fn the_names_of_the_library(library: &str) -> Vec<String> {
    // An empty name is the process itself, and the loader answers for it
    // the handle of the program.
    if library.is_empty() {
        return vec![String::new()];
    }
    let mut names: Vec<String> = Vec::new();
    for shape in the_shapes_of_the_library(library) {
        if !names.contains(&shape) {
            names.push(shape);
        }
    }
    names
}

/// The library, loaded: the names of the script are tried in order.
///
/// WHY the names: the machine does not know the name that the script
/// writes, and the name that loads is the one that is kept.
fn load_the_library(library: &str) -> Option<usize> {
    for name in the_names_of_the_library(library) {
        if let Some(handle) = loader::load(&name) {
            return Some(handle);
        }
    }
    None
}

/// Whether the machine finds the function of the library among the modules
/// that are in the process, and without loading the library.
///
/// WHY only the desktop of Windows asks this: it is the question the
/// `DynaCall` of the AHK_H puts to the machine when it makes the object --
/// measured on both binaries of the fork, a library that is on disk and not
/// in the process is not found when the object is made, while a `DllCall` of
/// the same function loads it and runs. The backends of the other machines
/// refuse the question with their reason.
#[cfg(target_os = "windows")]
pub fn the_function_of_a_library_is_in_the_process(library: &str, function: &str) -> bool {
    let Some(handle) = loader::the_module_in_the_process(library) else {
        return false;
    };
    // Measured on the binary of v1.1.37.02: the function whose bare name is
    // not in the library is sought with a `W` and then an `A` at the end.
    for wanted in [
        function.to_string(),
        format!("{function}W"),
        format!("{function}A"),
    ] {
        if loader::symbol(handle, &wanted).is_some() {
            return true;
        }
    }
    false
}

// -- the libraries -------------------------------------------------------------

/// The libraries that are loaded.
///
/// A library is loaded once and kept: a script that calls the same
/// library twice does not load it twice. The handle of a library is a
/// number and not a pointer: a pointer is not `Send`, and the desktop
/// may have to cross a thread.
#[derive(Debug)]
pub struct Libraries {
    loaded: Vec<(String, usize)>,
    /// The addresses of the functions that were found, by the library they
    /// are in.
    ///
    /// The address of a function of a library does not change while the
    /// library is loaded, and a script that calls the same function a
    /// thousand times does not ask the machine for it a thousand times.
    symbols: std::collections::HashMap<usize, std::collections::HashMap<String, u64>>,
    /// The addresses of the functions that were found without a library.
    ///
    /// The answer of those is the one of the first library that has the
    /// function, and the libraries that are loaded are part of it: the
    /// cache of them is emptied when one of them is loaded.
    standard: std::collections::HashMap<String, u64>,
}

impl Default for Libraries {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Libraries {
    fn drop(&mut self) {
        for (_, handle) in self.loaded.drain(..) {
            loader::unload(handle);
        }
    }
}

/// What the caller does with the library of the function.
///
/// WHY: a call that names a library loads it, calls it and closes it, and
/// a library that `#DllLoad` pinned stays for the whole script.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TheLibrary {
    /// The library stays loaded.
    Kept,
    /// The library was loaded by the call, and the call closes it.
    Closed,
}

impl Libraries {
    /// A desktop that has not loaded anything yet.
    pub fn new() -> Self {
        Libraries {
            loaded: Vec::new(),
            symbols: std::collections::HashMap::new(),
            standard: std::collections::HashMap::new(),
        }
    }

    /// How many libraries are loaded.
    pub fn loaded(&self) -> usize {
        self.loaded.len()
    }

    /// Preload a library (`#DllLoad`): it is loaded now, and a call that
    /// names only the function may find it among the loaded libraries.
    pub fn preload(&mut self, library: &str) -> Result<(), NativeFailure> {
        if self.loaded.iter().any(|(name, _)| name == library) {
            return Ok(());
        }
        let handle =
            load_the_library(library).ok_or_else(|| NativeFailure::no_library("Failed to load DLL."))?;
        self.loaded.push((library.to_string(), handle));
        // The libraries that are loaded are part of the answer of a call
        // that names no library: the cache of those is emptied.
        self.standard.clear();
        Ok(())
    }

    /// The address of the function, in the library.
    ///
    /// The two failures are the ones v2.0.19 gives, measured on the
    /// binary: the library that does not load, and the
    /// function that is not in it. The kind of the failure says which of the
    /// two it is, and the v1 turns it into the code that it writes in the
    /// `ErrorLevel`.
    ///
    /// WHY the library is kept: the address of a function of a library
    /// that is closed is the address of nothing.
    pub fn symbol(&mut self, library: &str, function: &str) -> Result<u64, NativeFailure> {
        let (address, _) = self.the_address_of_the_function(library, function, TheLibrary::Kept)?;
        Ok(address)
    }

    /// The address of the function, in the library, and the handle of the
    /// library that the caller closes when the call is done.
    ///
    /// WHY the handle comes back: a library that the call loaded is closed
    /// when the call is done, and a library that `#DllLoad` pinned is not.
    /// The handle is `Some` when the call loaded the library.
    pub fn symbol_for_call(
        &mut self,
        library: &str,
        function: &str,
    ) -> Result<(u64, Option<usize>), NativeFailure> {
        self.the_address_of_the_function(library, function, TheLibrary::Closed)
    }

    /// The address of the function, in the library, and the handle of a
    /// library that the caller has to close.
    ///
    /// WHY the library is sometimes kept and sometimes not: a call that
    /// names a library loads it, calls it and closes it, and a caller that
    /// asks for the address alone wants the library to stay.
    fn the_address_of_the_function(
        &mut self,
        library: &str,
        function: &str,
        what: TheLibrary,
    ) -> Result<(u64, Option<usize>), NativeFailure> {
        // A call that names only the function searches the libraries that
        // `#DllLoad` preloaded, in the order they were loaded.
        if library.is_empty() {
            // The address of the function was found already: the libraries
            // that are loaded did not change since then.
            if let Some(address) = self.standard.get(function) {
                return Ok((*address, None));
            }
            for (_, handle) in &self.loaded {
                if let Some(address) = loader::symbol(*handle, function) {
                    self.standard.insert(function.to_string(), address);
                    return Ok((address, None));
                }
            }
            // The reference searches the standard modules of the machine
            // when a call names no library: user32, kernel32, comctl32,
            // gdi32, and the name with an `A` at the end.
            if let Some(address) = loader::standard_symbol(function) {
                self.standard.insert(function.to_string(), address);
                return Ok((address, None));
            }
            return Err(NativeFailure::no_function("Call to nonexistent function."));
        }
        // A library that `#DllLoad` pinned is kept, and the call does not
        // close it.
        if let Some((_, handle)) = self.loaded.iter().find(|(name, _)| {
            name.eq_ignore_ascii_case(library)
                || (!library.contains('\\')
                    && !library.contains('/')
                    && std::path::Path::new(name)
                        .file_name()
                        .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(library)))
        }) {
            let handle = *handle;
            let address = self.the_address_in_the_library(handle, function, TheLibrary::Kept)?;
            return Ok((address, None));
        }
        // If the library is already mapped in the process (such as kernel32,
        // user32, gdi32, gdiplus, qpvmain.dll, etc.), reuse its module handle
        // and cache resolved symbols without taking LoadLibrary/FreeLibrary
        // loader locks on every DllCall.
        #[cfg(target_os = "windows")]
        if what == TheLibrary::Closed
            && let Some(handle) = loader::the_module_in_the_process(library)
        {
            let address = self.the_address_in_the_library(handle, function, TheLibrary::Kept)?;
            return Ok((address, None));
        }
        // A library that is not loaded yet is loaded now.
        let handle =
            load_the_library(library).ok_or_else(|| NativeFailure::no_library("Failed to load DLL."))?;
        if what == TheLibrary::Kept {
            // The kept libraries participate in unqualified symbol lookups:
            // reset the standard cache so subsequent lookups see the new library.
            self.standard.clear();
            self.loaded.push((library.to_string(), handle));
            let address = self.the_address_in_the_library(handle, function, TheLibrary::Kept)?;
            return Ok((address, None));
        }
        // The library of the call is closed when the call is done, and it
        // is not one of the libraries of the desktop.
        match self.the_address_in_the_library(handle, function, TheLibrary::Closed) {
            Ok(address) => Ok((address, Some(handle))),
            Err(failure) => {
                // The caller never got the handle, and the library of the
                // call is closed here.
                loader::unload(handle);
                Err(failure)
            }
        }
    }

    /// The address of the function, in the library that is loaded.
    ///
    /// WHY the address is not always kept: the address of a function of a
    /// library that the call closes is the address of nothing after the
    /// call, and a cache of it would give it to a call that comes after.
    fn the_address_in_the_library(
        &mut self,
        handle: usize,
        function: &str,
        what: TheLibrary,
    ) -> Result<u64, NativeFailure> {
        // The address of the function is asked to the machine once: it does
        // not change while the library is loaded.
        if what == TheLibrary::Kept
            && let Some(address) = self
                .symbols
                .get(&handle)
                .and_then(|names| names.get(function))
            {
                return Ok(*address);
            }
        // Measured on the binary of v1.1.37.02: the function whose bare
        // name is not in the library is sought with a `W` and then an `A`
        // at the end: the `GetModuleHandle` is the `GetModuleHandleW`.
        for wanted in [
            function.to_string(),
            format!("{function}W"),
            format!("{function}A"),
        ] {
            if let Some(address) = loader::symbol(handle, &wanted) {
                if what == TheLibrary::Kept {
                    self.symbols
                        .entry(handle)
                        .or_default()
                        .insert(function.to_string(), address);
                }
                return Ok(address);
            }
        }
        Err(NativeFailure::no_function("Call to nonexistent function."))
    }
}

// -- the memory of the machine ------------------------------------------------------

/// The memory of the machine, read and written.
///
/// The `StrGet` and the `StrPut` of the v1 read and write the memory of
/// the machine: the text of a structure that a call of the machine filled,
/// the buffer that a call allocated.
///
/// The read stops at the end of the memory that can be read: the pages of
/// the machine that are not there are not read, and the answer holds the
/// bytes of the pages that are.
#[cfg(target_os = "windows")]
pub mod memory {
    use std::ffi::c_void;
    use std::mem::size_of;

    /// The state of a page that is committed.
    const MEM_COMMIT: u32 = 0x1000;
    /// The protection of a page that cannot be read.
    const PAGE_NOACCESS: u32 = 0x01;
    /// The protection of a page that is guarded.
    const PAGE_GUARD: u32 = 0x100;

    #[repr(C)]
    struct MemoryBasicInformation {
        base_address: *mut c_void,
        allocation_base: *mut c_void,
        allocation_protection: u32,
        region_size: usize,
        state: u32,
        protect: u32,
        type_: u32,
    }

    unsafe extern "system" {
        fn VirtualQuery(
            address: *const c_void,
            information: *mut MemoryBasicInformation,
            length: usize,
        ) -> usize;
    }

    /// The bytes of the memory of the machine at an address.
    pub fn read(address: u64, length: usize) -> Option<Vec<u8>> {
        let mut bytes: Vec<u8> = Vec::new();
        let mut at = address;
        let mut left = length;
        while left > 0 {
            let mut information: MemoryBasicInformation = unsafe { std::mem::zeroed() };
            let answered = unsafe {
                VirtualQuery(
                    at as *const c_void,
                    &mut information,
                    size_of::<MemoryBasicInformation>(),
                )
            };
            if answered == 0 {
                break;
            }
            // A page that is not committed, or that is guarded or closed,
            // is not read.
            let readable = information.state == MEM_COMMIT
                && (information.protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0;
            if !readable {
                break;
            }
            let start = information.base_address as u64;
            let end = start.saturating_add(information.region_size as u64);
            let from = at.max(start);
            let to = end.min(at.saturating_add(left as u64));
            if to <= from {
                break;
            }
            let count = (to - from) as usize;
            let mut chunk = vec![0u8; count];
            // SAFETY: the page is committed and is not closed, and the
            // bytes are inside it.
            unsafe {
                std::ptr::copy_nonoverlapping(from as *const u8, chunk.as_mut_ptr(), count);
            }
            bytes.extend_from_slice(&chunk);
            at = to;
            left -= count;
        }
        if bytes.is_empty() { None } else { Some(bytes) }
    }

    /// Write bytes into the memory of the machine at an address.
    pub fn write(address: u64, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        // The write goes page by page: the pages that cannot be written are
        // not written, and the answer says that the write was not whole.
        let mut at = address;
        let mut rest = bytes;
        let whole = true;
        while !rest.is_empty() {
            let mut information: MemoryBasicInformation = unsafe { std::mem::zeroed() };
            let answered = unsafe {
                VirtualQuery(
                    at as *const c_void,
                    &mut information,
                    size_of::<MemoryBasicInformation>(),
                )
            };
            if answered == 0 {
                return false;
            }
            let base_protect = information.protect & 0xFF;
            let writable = information.state == MEM_COMMIT
                && (information.protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0
                && matches!(base_protect, 0x04 | 0x08 | 0x40 | 0x80);
            if !writable {
                return false;
            }
            let start = information.base_address as u64;
            let end = start.saturating_add(information.region_size as u64);
            let to = end.min(at.saturating_add(rest.len() as u64));
            if to <= at {
                return false;
            }
            let count = (to - at) as usize;
            // SAFETY: the page is committed and is not closed, and the
            // bytes are inside it.
            unsafe {
                std::ptr::copy_nonoverlapping(rest.as_ptr(), at as *mut u8, count);
            }
            rest = &rest[count..];
            at = to;
        }
        whole
    }
}

/// The memory of the machine, on Linux and on FreeBSD.
///
/// The file of the memory of the process is the way the bytes of an
/// address are read on this box: the read is at an address and not from
/// a cursor, so that the answer does not depend on what was read before.
///
/// WHY FreeBSD is here too: the procfs of a FreeBSD is an optional mount,
/// and a machine that has it mounted reads the memory of the process the
/// same way a Linux does. A machine that has not it mounted answers that
/// the file is not there, and the reason of the box says so.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub mod memory {
    use std::os::unix::fs::FileExt;

    /// The bytes of the memory of the machine at an address.
    ///
    /// The read stops at the end of the memory that can be read: a page
    /// that is not there is not read, and the answer holds the bytes of
    /// the pages that are.
    fn mem_handle() -> Option<&'static std::fs::File> {
        static MEM_FILE: std::sync::OnceLock<Option<std::fs::File>> = std::sync::OnceLock::new();
        MEM_FILE
            .get_or_init(|| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open("/proc/self/mem")
                    .ok()
                    .or_else(|| std::fs::File::open("/proc/self/mem").ok())
            })
            .as_ref()
    }

    pub fn read(address: u64, length: usize) -> Option<Vec<u8>> {
        if length == 0 {
            return Some(Vec::new());
        }
        let file = mem_handle()?;
        let mut bytes: Vec<u8> = vec![0u8; length];
        let mut filled = 0usize;
        let mut at = address;
        while filled < length {
            let read = match file.read_at(&mut bytes[filled..], at) {
                Ok(read) => read,
                // A page that is not there cannot be read, and the bytes
                // that were read are the answer.
                Err(_) => break,
            };
            if read == 0 {
                break;
            }
            filled += read;
            at += read as u64;
        }
        if filled == 0 {
            None
        } else {
            bytes.truncate(filled);
            Some(bytes)
        }
    }

    /// Write bytes into the memory of the machine at an address.
    pub fn write(address: u64, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        let Some(file) = mem_handle() else {
            return false;
        };
        file.write_all_at(bytes, address).is_ok()
    }
}

/// The memory of the machine, on macOS.
///
/// The kernel of Mach reads and writes the memory of the task of the
/// process, and it says that an address that is not there is not read:
/// the address of a script must not take the process down.
#[cfg(target_os = "macos")]
pub mod memory {
    use crate::macos::ffi::{KERN_SUCCESS, MACH_TASK_SELF};

    /// The bytes of the memory of the machine at an address.
    pub fn read(address: u64, length: usize) -> Option<Vec<u8>> {
        if length == 0 {
            return Some(Vec::new());
        }
        let mut bytes = vec![0u8; length];
        let mut out_size: u64 = 0;
        let answer = unsafe {
            crate::macos::ffi::mach_vm_read_overwrite(
                MACH_TASK_SELF,
                address,
                length as u64,
                bytes.as_mut_ptr() as u64,
                &mut out_size,
            )
        };
        if answer != KERN_SUCCESS {
            return None;
        }
        // The kernel says how many bytes it wrote: a read that stops at
        // the end of a page gives fewer than were asked for.
        bytes.truncate(out_size as usize);
        Some(bytes)
    }

    /// Write bytes into the memory of the machine at an address.
    ///
    /// WHY the protection of the page is left alone: the pages a native
    /// call gives back are already writable, and the protection of a
    /// page is a thing of the whole process.
    pub fn write(address: u64, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        let answer = unsafe {
            crate::macos::ffi::mach_vm_write(
                MACH_TASK_SELF,
                address,
                bytes.as_ptr() as u64,
                bytes.len() as u32,
            )
        };
        answer == KERN_SUCCESS
    }
}

/// The memory of the machine, on a machine that has no memory to give.
#[cfg(not(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd"
)))]
pub mod memory {
    /// The bytes of the memory of the machine at an address.
    pub fn read(_address: u64, _length: usize) -> Option<Vec<u8>> {
        None
    }

    /// Write bytes into the memory of the machine at an address.
    pub fn write(_address: u64, _bytes: &[u8]) -> bool {
        false
    }
}

// -- the call ------------------------------------------------------------------

/// The guard of a call into the machine.
///
/// The guard catches the exception of a call that faults, and the call
/// becomes a failure of the script. It is the machine of Windows that has
/// the handler of the exceptions: on the other platforms there is none, and
/// a call that faults takes the process with it.
#[cfg(all(target_arch = "x86_64", target_os = "windows"))]
mod the_guard {
    /// What is to be done before the call.
    ///
    /// The answer is the state that was in flight: the call writes its own
    /// state in its place, and gives it back when it is done.
    pub fn before() -> crate::windows::guard::TheState {
        crate::windows::guard::the_guard_is_installed();
        crate::windows::guard::the_fault_is_forgotten();
        crate::windows::guard::the_state_of_the_call()
    }

    /// The place where the trampoline writes the state of the call.
    pub fn the_place_of_the_state() -> u64 {
        crate::windows::guard::the_place_of_the_state()
    }

    /// What is to be done after the call, and the fault of it, if it faulted.
    pub fn after(previous: crate::windows::guard::TheState) -> Option<u32> {
        crate::windows::guard::the_state_is_given_back(previous);
        crate::windows::guard::the_fault()
    }
}

/// Linux `SIGSEGV`/`SIGBUS` guard around native `DllCall` trampolines using
/// `sigaction` + `__sigsetjmp`/`siglongjmp` so invalid memory dereferences in
/// native calls become catchable script exceptions (`0xc0000005`) instead of
/// crashing the process.
#[cfg(target_os = "linux")]
mod linux_fault_guard {
    use std::cell::{Cell, UnsafeCell};
    use std::sync::Once;

    const SIGBUS: i32 = 7;
    const SIGSEGV: i32 = 11;
    const SA_NODEFER: i32 = 0x4000_0000;
    const ACCESS_VIOLATION: u32 = 0xC000_0005;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct SigAction {
        sa_handler: usize,
        sa_mask: [u64; 16],
        sa_flags: i32,
        _pad: i32,
        sa_restorer: usize,
    }

    impl SigAction {
        const fn zeroed() -> Self {
            Self {
                sa_handler: 0,
                sa_mask: [0; 16],
                sa_flags: 0,
                _pad: 0,
                sa_restorer: 0,
            }
        }
    }

    unsafe extern "C" {
        fn sigaction(signum: i32, act: *const SigAction, oldact: *mut SigAction) -> i32;
        fn __sigsetjmp(env: *mut u64, savemask: i32) -> i32;
        fn siglongjmp(env: *mut u64, val: i32) -> !;
        fn raise(sig: i32) -> i32;
    }

    static INSTALL_ONCE: Once = Once::new();
    static mut PREV_SIGSEGV: SigAction = SigAction::zeroed();
    static mut PREV_SIGBUS: SigAction = SigAction::zeroed();

    #[repr(C, align(16))]
    struct AlignedJmpBuf([u64; 64]);

    thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
        static FAULTED: Cell<u32> = const { Cell::new(0) };
        static JMP_BUF: UnsafeCell<AlignedJmpBuf> = const { UnsafeCell::new(AlignedJmpBuf([0u64; 64])) };
    }

    extern "C" fn fault_handler(sig: i32) {
        let was_active = ACTIVE.with(|flag| {
            if flag.get() {
                flag.set(false);
                true
            } else {
                false
            }
        });
        if was_active {
            FAULTED.with(|f| f.set(ACCESS_VIOLATION));
            JMP_BUF.with(|buf| unsafe {
                siglongjmp((*buf.get()).0.as_mut_ptr(), 1);
            });
        }
        // Not inside a guarded DllCall on this thread: restore previous handler and re-raise.
        unsafe {
            let prev = if sig == SIGBUS {
                &raw const PREV_SIGBUS
            } else {
                &raw const PREV_SIGSEGV
            };
            sigaction(sig, prev, std::ptr::null_mut());
            raise(sig);
        }
    }

    fn ensure_installed() {
        INSTALL_ONCE.call_once(|| unsafe {
            let mut act = SigAction::zeroed();
            act.sa_handler = fault_handler as *const () as usize;
            act.sa_flags = SA_NODEFER;
            sigaction(SIGSEGV, &act, &raw mut PREV_SIGSEGV);
            sigaction(SIGBUS, &act, &raw mut PREV_SIGBUS);
        });
    }

    #[inline(never)]
    pub fn run<F, R>(f: F) -> Result<R, u32>
    where
        F: FnOnce() -> R,
    {
        ensure_installed();
        struct RestoreGuard {
            prev_active: bool,
            prev_buf: Option<[u64; 64]>,
            prev_faulted: u32,
        }
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                if let Some(prev) = self.prev_buf {
                    JMP_BUF.with(|buf| unsafe {
                        (*buf.get()).0 = prev;
                    });
                }
                FAULTED.with(|fl| fl.set(self.prev_faulted));
                ACTIVE.with(|flag| flag.set(self.prev_active));
            }
        }
        let prev_active = ACTIVE.with(|flag| flag.replace(true));
        let prev_faulted = FAULTED.with(|fl| fl.replace(0));
        let prev_buf = if prev_active {
            Some(JMP_BUF.with(|buf| unsafe { (*buf.get()).0 }))
        } else {
            None
        };
        let _restore = RestoreGuard {
            prev_active,
            prev_buf,
            prev_faulted,
        };
        let buf_ptr = JMP_BUF.with(|buf| buf.get() as *mut u64);
        // `__sigsetjmp(..., 0)` skips saving/restoring the signal mask on every
        // call since the installed handler uses `SA_NODEFER`.
        let jumped = unsafe { __sigsetjmp(buf_ptr, 0) };
        if std::hint::black_box(jumped) != 0 {
            let code = FAULTED.with(|fl| fl.get());
            return Err(if code == 0 { ACCESS_VIOLATION } else { code });
        }
        Ok(f())
    }
}

/// The guard of a call into the machine, where the machine has no handler
/// of the exceptions.
#[cfg(not(all(target_arch = "x86_64", target_os = "windows")))]
mod the_guard {
    /// The state of a call that is in flight.
    ///
    /// The fields are the ones of the state of a call on a machine of
    /// Windows, and this twin keeps the shape of it: the machine that has
    /// no handler of the exceptions does not use them.
    #[derive(Clone, Copy)]
    #[allow(dead_code)]
    pub struct TheState {
        /// The return of the call.
        pub the_return: u64,
        /// The registers that the callee has to give back.
        pub the_registers: [u64; 7],
    }

    /// What is to be done before the call.
    #[allow(dead_code)]
    pub fn before() -> TheState {
        TheState {
            the_return: 0,
            the_registers: [0; 7],
        }
    }

    /// The place where the trampoline writes the state of the call.
    #[allow(dead_code)]
    pub fn the_place_of_the_state() -> u64 {
        0
    }

    /// What is to be done after the call, and the fault of it, if it faulted.
    pub fn after(_previous: TheState) -> Option<u32> {
        None
    }
}

/// The call, on the machine.
///
/// The library is loaded, the function is found in it, the arguments go
/// in the registers the machine wants, and the answer comes back.
pub fn prepare_call(
    libraries: &mut Libraries,
    native: &NativeCall,
) -> Result<ahk::desktop::NativeCallRunner, NativeFailure> {
    if !SUPPORTED {
        return Err(NativeFailure::invalid(
            "this desktop cannot make a native call on this machine.",
        ));
    }
    let before = the_last_error();
    let (target, to_close) = libraries.symbol_for_call(&native.library, &native.function)?;
    if native.function.eq_ignore_ascii_case("FreeLibrary") {
        libraries.symbols.clear();
    }
    the_last_error_is_set_to(before);
    Ok(Box::new(move |native: &mut NativeCall| {
        let answer = call_at(target, native);
        let after = the_last_error();
        if let Some(handle) = to_close {
            loader::unload(handle);
            the_last_error_is_set_to(after);
        }
        answer
    }))
}

pub fn call(
    libraries: &mut Libraries,
    native: &mut NativeCall,
) -> Result<NativeResult, NativeFailure> {
    if !SUPPORTED {
        return Err(NativeFailure::invalid(
            "this desktop cannot make a native call on this machine.",
        ));
    }
    // The error of the machine is the error of the script: the v2 tells the
    // machine what it was before the call, so that a call that does not
    // touch it leaves it alone.
    //
    // Measured on the binary of v2.0.33: the
    // `DllCall("kernel32\GetLastError")` of a script that called nothing
    // answers 0, and the tree answered 203: the calls that the tree makes
    // to find the library and the function left their own error behind.
    let before = the_last_error();
    let (target, to_close) = libraries.symbol_for_call(&native.library, &native.function)?;
    if native.function.eq_ignore_ascii_case("FreeLibrary") {
        libraries.symbols.clear();
    }
    the_last_error_is_set_to(before);
    let answer = call_at(target, native);
    // The library that the call loaded is closed when the call is done: a
    // library that `#DllLoad` pinned is not closed.
    //
    // WHY the error of the machine is kept: the close of a library is not
    // a call of the script, and it must not leave its own error behind.
    let after = the_last_error();
    if let Some(handle) = to_close {
        loader::unload(handle);
        the_last_error_is_set_to(after);
    }
    if native.function.eq_ignore_ascii_case("FreeLibrary") {
        libraries.symbols.clear();
    }
    answer
}

/// A call to an address of the machine.
///
/// A call of the COM is a call to an address: the method is the place of
/// it in the table of the object, and the object is the first argument of
/// the call.
pub fn call_at(target: u64, native: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
    if !SUPPORTED {
        return Err(NativeFailure::invalid(
            "this desktop cannot make a native call on this machine.",
        ));
    }
    // The error of the machine is the error of the script: the call is
    // made with the error that the machine had before it, so that a call
    // that does not touch it leaves it alone.
    let before = the_last_error();
    // The blocks have to stay alive during the call: the callee reads
    // the text of an argument, and it writes into the block of an
    // argument that is the address of a variable.
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut slots: Vec<Slot> = Vec::new();
    // Hidden `sret` return buffer for struct returns larger than register
    // return width (> 16 bytes on System V x86-64, > 8 bytes on Win64).
    let struct_return_size = match native.returns {
        NativeType::Struct(size) => Some(size),
        _ => None,
    };
    #[cfg(target_os = "windows")]
    let uses_sret =
        struct_return_size.is_some_and(|size| size > 0 && !matches!(size, 1 | 2 | 4 | 8));
    #[cfg(not(target_os = "windows"))]
    let uses_sret = struct_return_size.is_some_and(|size| size > 16);
    #[allow(unused_mut)]
    let mut sret_addr: u64 = 0;
    let mut sret_block: Option<Vec<u8>> = if uses_sret {
        let size = struct_return_size.unwrap();
        let mut buf = vec![0u8; size.max(1)];
        let addr = buf.as_mut_ptr() as u64;
        #[cfg(not(target_arch = "aarch64"))]
        {
            slots.push(Slot::Address(addr));
        }
        #[cfg(target_arch = "aarch64")]
        {
            sret_addr = addr;
        }
        Some(buf)
    } else {
        None
    };
    let _ = sret_addr;
    // The arguments that come back: the argument and the block it was
    // given.
    let mut writes: Vec<(usize, usize)> = Vec::new();
    for (index, argument) in native.arguments.iter().enumerate() {
        match &argument.value {
            // A text goes out by the address of its bytes.
            NativeValue::Bytes(bytes) => {
                let mut block = bytes.clone();
                if block.is_empty() {
                    // An empty text has at least one NUL unit in its encoding
                    // (`[0, 0]` for UTF-16 `Str`/`WStr`/`BStr`, `[0]` for
                    // narrow `AStr`), so a callee never reads past the allocation.
                    block.resize(argument.kind.character_width().max(1), 0);
                }
                blocks.push(block);
                let address = blocks[blocks.len() - 1].as_ptr() as u64;
                slots.push(Slot::Address(address));
                if argument.address {
                    // The callee may write into the text, and the
                    // language reads the text back into the variable of
                    // the script.
                    writes.push((index, blocks.len() - 1));
                }
            }
            NativeValue::Float(number) if !argument.address => {
                if argument.kind == NativeType::Float {
                    slots.push(Slot::Float32(*number as f32));
                } else {
                    slots.push(Slot::Float(*number));
                }
            }
            NativeValue::Float(number) => {
                // The address of a float is a block of its own: the
                // callee writes into it, and the language reads it back.
                // The room of the machine is the room of the place: a
                // `Float` is of four bytes, and the callee may write
                // eight into it.
                blocks.push(ahk::dll::the_room_of_an_output(*number, argument.kind));
                writes.push((index, blocks.len() - 1));
                let address = blocks[blocks.len() - 1].as_ptr() as u64;
                slots.push(Slot::Address(address));
            }
            NativeValue::Integer(number) if !argument.address => {
                slots.push(Slot::Integer(integer_bits(*number, argument.kind)));
            }
            NativeValue::Integer(number) => {
                // The room of the machine: the place of a value is a whole
                // number of the machine, and the callee may write eight
                // bytes into it even when the type of the argument asks for
                // four. The block is the room of the machine, and the type
                // says how many bytes of it are the value.
                blocks.push(ahk::dll::the_room_of_an_int_output(*number, argument.kind));
                writes.push((index, blocks.len() - 1));
                let address = blocks[blocks.len() - 1].as_ptr() as u64;
                slots.push(Slot::Address(address));
            }
        }
    }
    // The error of the script goes to the machine before the call.
    the_last_error_is_set_to(before);
    // The guard of the call: a call that faults is a failure of the script,
    // and not the death of the process.
    let previous_state = the_guard::before();
    let call_spec = Call {
        target,
        arguments: slots,
        sret: sret_addr,
        the_place_of_the_state: the_guard::the_place_of_the_state(),
    };
    #[cfg(target_os = "linux")]
    let answer = match linux_fault_guard::run(|| trampoline(call_spec)) {
        Ok(ans) => ans,
        Err(code) => {
            for (argument, block) in writes {
                native.arguments[argument].value = NativeValue::Bytes(blocks[block].clone());
            }
            return Err(NativeFailure::faulted(code));
        }
    };
    #[cfg(not(target_os = "linux"))]
    let answer = trampoline(call_spec);
    // The blocks come back into the arguments they belong to: the
    // argument is the way back to the variable of the script.
    for (argument, block) in writes {
        native.arguments[argument].value = NativeValue::Bytes(blocks[block].clone());
    }
    // The call faulted: the answer of it is lost, and the script is told
    // that the machine threw an exception.
    if let Some(code) = the_guard::after(previous_state) {
        return Err(NativeFailure::faulted(code));
    }
    let value = if let Some(buf) = sret_block.take() {
        NativeValue::Bytes(buf)
    } else if let Some(size) = struct_return_size {
        if size == 0 {
            NativeValue::Bytes(Vec::new())
        } else {
            let mut bytes = Vec::with_capacity(16);
            bytes.extend_from_slice(&answer.bits.to_le_bytes());
            bytes.extend_from_slice(&answer.bits_hi.to_le_bytes());
            bytes.truncate(size);
            NativeValue::Bytes(bytes)
        }
    } else if native.returns.is_text() {
        // The callee answers with the address of a text, and the bytes
        // of that text are the answer: the language decodes them.
        NativeValue::Bytes(read_text(answer.bits, native.returns))
    } else if native.returns.is_float() {
        let number = if native.returns == NativeType::Float {
            f32::from_bits(answer.float_bits as u32) as f64
        } else {
            f64::from_bits(answer.float_bits)
        };
        NativeValue::Float(number)
    } else {
        NativeValue::Integer(integer_answer(answer.bits, native.returns))
    };
    Ok(NativeResult {
        kind: native.returns,
        value,
    })
}

/// The bits of a whole number, in the register of the machine.
///
/// The register of the machine of x64 is of sixty-four bits, and the
/// callee reads the bits its own prototype asks for: a number of
/// thirty-two bits is read from the low bytes of the register. So the
/// value goes out whole, and a pointer that does not fit in the type of
/// the argument survives.
///
/// Measured on the binary of v1.1.37.02: the address of
/// the buffer of a variable is above the four gigabytes, and the
/// `DllCall("GetClientRect", "uint", hwnd, "uint", &rc)` of the Quick
/// A script of the v1 writes the rect into the buffer of the variable -- the
/// type of the argument is of thirty-two bits, and the pointer goes out
/// whole. The number that does not go in the type wraps into it, as the
/// manual of the v1 says: "when -1 is sent as a UInt, it would become
/// 0xFFFFFFFF".
fn integer_bits(number: i64, kind: NativeType) -> u64 {
    if number >= 0 {
        return number as u64;
    }
    match kind.width() {
        1 => number as u8 as u64,
        2 => number as u16 as u64,
        4 => number as u32 as u64,
        _ => number as u64,
    }
}

/// The answer of a function that answers a whole number.
///
/// The machine only defines the low bytes of the register for a narrow
/// answer: the rest of it is whatever the callee left there, and the
/// type says how to read it.
fn integer_answer(bits: u64, kind: NativeType) -> i64 {
    match kind {
        NativeType::Char => bits as u8 as i8 as i64,
        NativeType::UChar => bits as u8 as i64,
        NativeType::Short => bits as u16 as i16 as i64,
        NativeType::UShort => bits as u16 as i64,
        NativeType::Int => bits as u32 as i32 as i64,
        NativeType::UInt => bits as u32 as i64,
        _ => bits as i64,
    }
}

/// The bytes of the text at an address.
///
/// The text ends at the nul. The bound is a guard: a pointer that is
/// not a text at all would otherwise walk the whole memory of the
/// machine.
fn read_text(address: u64, kind: NativeType) -> Vec<u8> {
    if address == 0 {
        return Vec::new();
    }
    let width = kind.character_width();
    if width == 0 {
        return Vec::new();
    }
    let nul = vec![0u8; width];
    let mut bytes = Vec::new();
    let mut cursor = address;
    let max_bytes = 65_536 * width;
    let chunk_bytes = 256usize - (256usize % width);
    while bytes.len() < max_bytes {
        let ask = chunk_bytes.min(max_bytes - bytes.len());
        let Some(chunk) = memory::read(cursor, ask) else {
            break;
        };
        let usable = chunk.len() - (chunk.len() % width);
        if usable == 0 {
            break;
        }
        let mut found_nul = false;
        for unit in chunk[..usable].chunks_exact(width) {
            bytes.extend_from_slice(unit);
            if unit == nul.as_slice() {
                found_nul = true;
                break;
            }
        }
        if found_nul {
            break;
        }
        let Some(next) = cursor.checked_add(usable as u64) else {
            break;
        };
        cursor = next;
    }
    bytes
}

#[cfg(test)]
mod tests {
    //! The call, against the libraries of the machine.
    //!
    //! The trampoline is the part that fails silently: an argument in
    //! the wrong register is a wrong answer, and nothing complains
    //! about it. So the cases here make real calls, against the
    //! libraries of the machine, and they are the ones that say whether
    //! the shape of the call is right.

    use super::{Libraries, NativeType, call};
    // The cases below make real calls through the trampoline of x64, and a
    // machine that has no trampoline has no cases to compile: the value of
    // the answer is named only where an answer is asked for.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    use super::NativeValue;
    use ahk::dll::{Convention, NativeArg, NativeCall, NativeFailure, NativeResult};

    /// A library that is on the machine, whatever the machine is.
    #[cfg(target_os = "windows")]
    const A_LIBRARY: &str = "kernel32";

    /// A library that is on the machine, whatever the machine is.
    #[cfg(target_os = "linux")]
    const A_LIBRARY: &str = "libc.so.6";

    /// A library that is on the machine, whatever the machine is.
    ///
    /// WHY the name of the file and not the name of the library: macOS has
    /// no `libc.so.6`, and the C library of the machine is the
    /// `libSystem.B.dylib` of `/usr/lib/system`.
    #[cfg(target_os = "macos")]
    const A_LIBRARY: &str = "libSystem.B.dylib";

    /// A library that is on the machine, whatever the machine is.
    ///
    /// WHY the name of the file: the C library of a FreeBSD is the
    /// `libc.so.7` of the system.
    #[cfg(target_os = "freebsd")]
    const A_LIBRARY: &str = "libc.so.7";

    /// A function that is in the library of the machine.
    #[cfg(target_os = "windows")]
    const A_FUNCTION: &str = "GetTickCount";

    /// A function that is in the library of the machine.
    #[cfg(target_os = "linux")]
    const A_FUNCTION: &str = "getpid";

    /// A function that is in the library of the machine.
    #[cfg(target_os = "macos")]
    const A_FUNCTION: &str = "getpid";

    /// A function that is in the library of the machine.
    #[cfg(target_os = "freebsd")]
    const A_FUNCTION: &str = "getpid";

    /// The call, with the libraries of one desktop.
    fn run(
        library: &str,
        function: &str,
        returns: NativeType,
        arguments: Vec<NativeArg>,
    ) -> Result<NativeResult, NativeFailure> {
        let mut libraries = Libraries::new();
        let mut native = NativeCall {
            library: library.to_string(),
            function: function.to_string(),
            convention: Convention::Standard,
            returns,
            arguments,
        };
        call(&mut libraries, &mut native)
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn the_tick_count_of_the_machine_is_not_zero() {
        let answer =
            run("kernel32", "GetTickCount", NativeType::Int, Vec::new()).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    /// A call that faults is a failure of the call, and not the death of
    /// the process.
    ///
    /// Measured on the binary of v2.0.33: the `DllCall` of an address that
    /// faults is refused with "An exception was thrown.", and the script
    /// takes the refusal in a `try`. The code of the access violation goes
    /// in the `Extra` of the failure: "0xc0000005".
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    #[test]
    fn a_call_that_faults_is_a_failure_of_the_call() {
        let mut native = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: Vec::new(),
        };
        // The address one is not a place of the machine: the call faults
        // there, and the guard of the call catches it.
        let error = super::call_at(1, &mut native).expect_err("the call faults");
        assert_eq!(error.reason, "An exception was thrown.");
        assert_eq!(error.code, Some(0xc0000005));
    }

    /// A callee that writes to an address that is not there.
    ///
    /// The fault of this one is deeper than the one of the address that is
    /// not there at all: the callee has a frame of its own, and the return
    /// of it is not at the top of the stack.
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    unsafe extern "system" fn the_callee_that_writes_nowhere(place: u64) -> u64 {
        // The write is a raw one: the checks of the language would turn it
        // into a panic, and the fault of the machine is the thing that the
        // case is about.
        unsafe {
            core::arch::asm!(
                "mov [rcx], rax",
                in("rcx") place,
                in("rax") 1u64,
                options(nostack, preserves_flags),
            );
        }
        0
    }

    /// A call whose callee faults is a failure of the call, and not the
    /// death of the process.
    #[cfg(all(target_arch = "x86_64", target_os = "windows"))]
    #[test]
    fn a_call_whose_callee_faults_is_a_failure_of_the_call() {
        let mut native = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: vec![NativeArg {
                kind: NativeType::Ptr,
                address: false,
                value: NativeValue::Integer(1),
            }],
        };
        let callee = the_callee_that_writes_nowhere as *const () as usize as u64;
        let error = super::call_at(callee, &mut native).expect_err("the call faults");
        assert_eq!(error.reason, "An exception was thrown.");
        assert_eq!(error.code, Some(0xc0000005));
    }

    /// A pointer goes out whole, even when the type of the argument is
    /// of thirty-two bits.
    ///
    /// Measured on the binary of v1.1.37.02: the address
    /// of the buffer of a variable is above the four gigabytes, and the
    /// `DllCall("GetClientRect", "uint", hwnd, "uint", &rc)` of the Quick
    /// A script of the v1 writes the rect into the buffer of the variable: the
    /// type of the argument is of thirty-two bits, and the pointer goes
    /// out whole.
    #[test]
    fn a_pointer_goes_out_whole() {
        const ADDRESS: i64 = 2_415_715_838_832;
        assert_eq!(super::integer_bits(ADDRESS, NativeType::UInt), ADDRESS as u64);
        assert_eq!(super::integer_bits(ADDRESS, NativeType::Int), ADDRESS as u64);
    }

    /// A number that does not go in its type wraps into it.
    ///
    /// Measured on the binary of v1.1.37.02: the manual
    /// of the v1 says that "-1 is sent as a UInt, it would become
    /// 0xFFFFFFFF".
    #[test]
    fn a_negative_number_wraps_into_its_type() {
        assert_eq!(super::integer_bits(-1, NativeType::UInt), 0xFFFF_FFFF);
        assert_eq!(super::integer_bits(-1, NativeType::UShort), 0xFFFF);
        assert_eq!(super::integer_bits(-1, NativeType::UChar), 0xFF);
    }

    #[test]
    fn empty_wide_string_argument_gets_two_byte_nul() {
        let arg = NativeArg {
            kind: NativeType::WStr,
            address: false,
            value: NativeValue::Bytes(Vec::new()),
        };
        assert_eq!(arg.kind.character_width(), 2);
        let block = vec![0u8; arg.kind.character_width().max(1)];
        assert_eq!(block, [0u8, 0u8]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_sigaction_struct_matches_64bit_abi_size() {
        assert_eq!(
            std::mem::size_of::<super::linux_fault_guard::SigAction>(),
            152
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_pid_of_the_process_is_not_zero() {
        let answer = run("libc.so.6", "getpid", NativeType::Int, Vec::new()).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_length_of_a_text_is_the_length_of_the_text() {
        let text = NativeArg {
            kind: NativeType::AStr,
            address: false,
            value: NativeValue::Bytes(ahk::dll::encode("hello", NativeType::AStr)),
        };
        let answer = run("libc.so.6", "strlen", NativeType::Int64, vec![text]).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_eq!(number, 5);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_power_of_two_numbers_is_the_number() {
        // `pow` is not in the C library: it is in the one of the
        // mathematics, which glibc keeps as a library of its own.
        let arguments = vec![
            NativeArg {
                kind: NativeType::Double,
                address: false,
                value: NativeValue::Float(2.0),
            },
            NativeArg {
                kind: NativeType::Double,
                address: false,
                value: NativeValue::Float(10.0),
            },
        ];
        let answer = run("libm.so.6", "pow", NativeType::Double, arguments).expect("the call");
        let NativeValue::Float(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_eq!(number, 1024.0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_text_that_is_the_address_of_a_variable_comes_back() {
        // The callee writes into the text, and the bytes it left there
        // come back into the argument: the argument is the way back to
        // the variable of the script.
        // `sprintf` writes into its first argument, and reads the shape
        // of the text from its second one.
        let text = NativeArg {
            kind: NativeType::AStr,
            address: true,
            value: NativeValue::Bytes(ahk::dll::encode("0000000000", NativeType::AStr)),
        };
        let format = NativeArg {
            kind: NativeType::AStr,
            address: false,
            value: NativeValue::Bytes(ahk::dll::encode("%d", NativeType::AStr)),
        };
        let number = NativeArg {
            kind: NativeType::Int,
            address: false,
            value: NativeValue::Integer(42),
        };
        let mut libraries = Libraries::new();
        let mut native = NativeCall {
            library: "libc.so.6".to_string(),
            function: "sprintf".to_string(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: vec![text, format, number],
        };
        call(&mut libraries, &mut native).expect("the call");
        let NativeValue::Bytes(bytes) = &native.arguments[0].value else {
            panic!("the bytes come back");
        };
        assert_eq!(ahk::dll::decode(bytes, NativeType::AStr), "42");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_call_to_a_function_that_takes_a_variable_number_of_arguments_carries_the_float() {
        // The number of the float registers travels in AL, and the callee
        // reads it to know how many of them it has to save.
        let format = ahk::dll::encode("%f", NativeType::AStr);
        let arguments = vec![
            NativeArg {
                kind: NativeType::AStr,
                address: false,
                value: NativeValue::Bytes(format),
            },
            NativeArg {
                kind: NativeType::Double,
                address: false,
                value: NativeValue::Float(1.5),
            },
        ];
        let answer = run("libc.so.6", "printf", NativeType::Int, arguments).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_eq!(number, 8);
    }

    // -- the calls of a Mac ---------------------------------------------------------

    /// The process of the tree has a number, and the number is not zero.
    ///
    /// WHY this case is on macOS: the trampoline of the ARM of a Mac is
    /// assembly written by hand for the ABI of the AArch64, and the only
    /// proof that it is right is a call that goes through it. This is the
    /// call that says the registers of the machine carry the arguments the
    /// way the ABI of the machine wants them.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_pid_of_the_process_is_not_zero() {
        let answer = run(A_LIBRARY, A_FUNCTION, NativeType::Int, Vec::new()).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    /// The length of a text is the length of the text.
    ///
    /// The argument of the call is the address of the bytes of the text, and
    /// the callee reads them: a pointer that does not go out whole reads
    /// something else.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_length_of_a_text_is_the_length_of_the_text() {
        let text = NativeArg {
            kind: NativeType::AStr,
            address: false,
            value: NativeValue::Bytes(ahk::dll::encode("hello", NativeType::AStr)),
        };
        let answer = run(A_LIBRARY, "strlen", NativeType::Int64, vec![text]).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_eq!(number, 5);
    }

    /// The power of two numbers is the number.
    ///
    /// The two arguments are of the float class, and they go out in the
    /// registers of the floats: the answer says that they went out whole.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_power_of_two_numbers_is_the_number() {
        let arguments = vec![
            NativeArg {
                kind: NativeType::Double,
                address: false,
                value: NativeValue::Float(2.0),
            },
            NativeArg {
                kind: NativeType::Double,
                address: false,
                value: NativeValue::Float(10.0),
            },
        ];
        let answer = run(A_LIBRARY, "pow", NativeType::Double, arguments).expect("the call");
        let NativeValue::Float(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_eq!(number, 1024.0);
    }

    /// A call that names no library finds the function in the images that the
    /// process has loaded.
    ///
    /// WHY: the answer of a call that names no library is the search of every
    /// image of the process, and that search is the `RTLD_DEFAULT` of the
    /// manual of `dlsym`. It is a branch that only macOS has: on Linux a
    /// call that names no library searches the libraries that `#DllLoad`
    /// preloaded, and nothing else.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_call_that_names_no_library_finds_the_function() {
        let answer = run("", A_FUNCTION, NativeType::Int, Vec::new()).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    /// A library is found by the name of it, with and without the extension.
    ///
    /// WHY: the loader of a Mac appends nothing to a name and does not try
    /// the `lib<name>.dylib`, and the name that the script writes is the
    /// name of the library.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_library_is_found_without_its_extension() {
        for library in ["libSystem", "libSystem.dylib"] {
            let answer = run(library, "getpid", NativeType::Int, Vec::new()).expect("the call");
            let NativeValue::Integer(number) = answer.value else {
                panic!("the answer is a number");
            };
            assert_ne!(number, 0);
        }
    }

    /// A framework is found by the name of it.
    ///
    /// WHY: the frameworks are not on the path of the loader of a Mac, and
    /// the tree knows where they are.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_framework_is_found_by_its_name() {
        let answer = run(
            "CoreFoundation",
            "CFStringGetTypeID",
            NativeType::Int64,
            Vec::new(),
        )
        .expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    /// The bytes of an address are read.
    ///
    /// WHY: the `NumGet` and the `StrGet` of a script read the memory of
    /// the machine at an address that a native call gave, and the answer
    /// has to be the bytes that are there.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn a_number_is_read_at_an_address() {
        let bytes: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let address = bytes.as_ptr() as u64;
        let read = super::memory::read(address, bytes.len()).expect("the memory is read");
        assert_eq!(read, bytes);
    }

    /// The bytes of an address are written.
    ///
    /// WHY: the `NumPut` and the `StrPut` of a script write the memory of
    /// the machine at an address that a native call gave.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn a_number_is_written_at_an_address() {
        let mut bytes: Vec<u8> = vec![0u8; 8];
        let address = bytes.as_mut_ptr() as u64;
        assert!(super::memory::write(address, &[9, 8, 7, 6, 5, 4, 3, 2]));
        assert_eq!(bytes, vec![9, 8, 7, 6, 5, 4, 3, 2]);
    }

    /// An address that is not there is not read.
    ///
    /// WHY: the address of a script must not take the process down, and
    /// the answer of the read of it is that there is nothing there.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_address_that_is_not_there_is_not_read() {
        assert!(super::memory::read(0xdead_0000_0000, 8).is_none());
        // The process is still here: the read of an address that is not
        // there did not fault.
        let bytes: Vec<u8> = vec![1, 2, 3];
        let address = bytes.as_ptr() as u64;
        assert!(super::memory::read(address, bytes.len()).is_some());
    }

    /// The machine of a FreeBSD has the trampoline and the loader.
    ///
    /// WHY: the trampoline of the x86-64 of a FreeBSD is the one of the
    /// System V, the same as the one of Linux, and the loader of the
    /// machine is the one of the C library.
    #[cfg(target_os = "freebsd")]
    #[test]
    fn the_machine_of_a_freebsd_makes_a_native_call() {
        // The trampoline of the machine is there: the crate does not
        // compile without it.
        const { assert!(super::SUPPORTED) };
        let answer = run(A_LIBRARY, A_FUNCTION, NativeType::Int, Vec::new()).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        assert_ne!(number, 0);
    }

    /// The callee of ten arguments, for the case that walks the stack.
    ///
    /// WHY a callee of the tree and not one of the machine: the ABI of the
    /// AArch64 keeps the eight first arguments in the registers and puts the
    /// ninth and the tenth on the stack, and the way to prove that the
    /// trampoline puts them there is a callee that says which argument it
    /// got. The libraries of the machine have none that takes ten arguments
    /// and adds them up.
    #[cfg(any(
        all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux")),
        all(
            target_arch = "x86_64",
            any(target_os = "windows", target_os = "linux", target_os = "macos", target_os = "freebsd")
        )
    ))]
    unsafe extern "C" fn the_callee_of_ten_arguments(
        first: u64,
        second: u64,
        third: u64,
        fourth: u64,
        fifth: u64,
        sixth: u64,
        seventh: u64,
        eighth: u64,
        ninth: u64,
        tenth: u64,
    ) -> u64 {
        first
            + second * 2
            + third * 4
            + fourth * 8
            + fifth * 16
            + sixth * 32
            + seventh * 64
            + eighth * 128
            + ninth * 256
            + tenth * 512
    }

    /// The arguments that do not fit in a register go out whole.
    ///
    /// The callee adds the ten arguments up, and each one has a weight of its
    /// own: a number that went out in the wrong place, or a number that did
    /// not go out at all, changes the sum.
    ///
    /// WHY it is on every machine of sixty-four bits: the three ABIs of them
    /// disagree about how many arguments fit in a register -- four on the
    /// Windows of Microsoft, eight on the System V of the x86-64 and on the
    /// AArch64 -- and the trampoline of each one has to put the arguments
    /// that do not fit where the ABI of its machine wants them.
    #[cfg(any(
        all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux")),
        all(
            target_arch = "x86_64",
            any(target_os = "windows", target_os = "linux", target_os = "macos", target_os = "freebsd")
        )
    ))]
    #[test]
    fn the_arguments_that_do_not_fit_in_a_register_go_out_whole() {
        let mut native = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: Convention::Standard,
            returns: NativeType::Int64,
            arguments: (1..=10)
                .map(|number| NativeArg {
                    kind: NativeType::Int64,
                    address: false,
                    value: NativeValue::Integer(number),
                })
                .collect(),
        };
        let callee = the_callee_of_ten_arguments as *const () as usize as u64;
        let answer = super::call_at(callee, &mut native).expect("the call");
        let NativeValue::Integer(number) = answer.value else {
            panic!("the answer is a number");
        };
        // 1 + 2*2 + 3*4 + 4*8 + 5*16 + 6*32 + 7*64 + 8*128 + 9*256 + 10*512
        assert_eq!(number, 9217);
    }

    // The loader is the one of the platform, and a platform with no
    // trampoline has none: the call is refused before a library is asked for,
    // which is the answer of the machine and not of a missing file.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_library_that_is_not_there_fails() {
        let error = run(
            "ahk-no-such-library",
            "anything",
            NativeType::Int,
            Vec::new(),
        )
        .expect_err("it fails");
        assert_eq!(error.reason, "Failed to load DLL.");
        assert_eq!(error.kind, ahk::dll::NativeFailureKind::NoLibrary);
    }

    /// A machine that has no trampoline says so, and not that a file is
    /// missing: the answer is the reason of the machine.
    #[cfg(not(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    )))]
    #[test]
    fn a_machine_that_cannot_make_a_native_call_says_so() {
        let error = run(
            "ahk-no-such-library",
            "anything",
            NativeType::Int,
            Vec::new(),
        )
        .expect_err("it fails");
        assert!(
            error.reason.contains("cannot make a native call"),
            "the reason is {:?}",
            error.reason
        );
    }

    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_function_that_is_not_in_the_library_fails() {
        let error = run(
            A_LIBRARY,
            "ahk_no_such_function",
            NativeType::Int,
            Vec::new(),
        )
        .expect_err("it fails");
        assert_eq!(error.reason, "Call to nonexistent function.");
        assert_eq!(error.kind, ahk::dll::NativeFailureKind::NoFunction);
    }

    /// A library that is called twice is loaded once.
    ///
    /// WHY the preload: a library that `#DllLoad` pinned is loaded once,
    /// and the calls that name it use the handle of it. A library that a
    /// call loaded is closed when the call is done, and the next call
    /// loads it again.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_library_that_is_called_twice_is_loaded_once() {
        let mut libraries = Libraries::new();
        libraries.preload(A_LIBRARY).expect("the preload");
        for _ in 0..2 {
            let mut native = NativeCall {
                library: A_LIBRARY.to_string(),
                function: A_FUNCTION.to_string(),
                convention: Convention::Standard,
                returns: NativeType::Int,
                arguments: Vec::new(),
            };
            call(&mut libraries, &mut native).expect("the call");
        }
        assert_eq!(libraries.loaded(), 1);
    }

    /// A library that a call loaded is closed when the call is done.
    ///
    /// WHY: the libraries that the script did not pin are not kept, and
    /// the count of them is the same before the call and after it.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_library_of_a_call_is_unloaded() {
        let mut libraries = Libraries::new();
        let before = libraries.loaded();
        let mut native = NativeCall {
            library: A_LIBRARY.to_string(),
            function: A_FUNCTION.to_string(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: Vec::new(),
        };
        call(&mut libraries, &mut native).expect("the call");
        assert_eq!(libraries.loaded(), before);
    }

    /// A library that `#DllLoad` pinned is not closed by a call.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_pinned_library_stays_loaded() {
        let mut libraries = Libraries::new();
        libraries.preload(A_LIBRARY).expect("the preload");
        let mut native = NativeCall {
            library: A_LIBRARY.to_string(),
            function: A_FUNCTION.to_string(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: Vec::new(),
        };
        call(&mut libraries, &mut native).expect("the call");
        assert_eq!(libraries.loaded(), 1);
    }

    /// A library that is not there is refused with the message of the
    /// machine.
    #[cfg(any(
        target_os = "windows",
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd"
    ))]
    #[test]
    fn a_library_that_is_not_there_is_refused() {
        let error = run(
            "definitely-not-a-library",
            "anything",
            NativeType::Int,
            Vec::new(),
        )
        .expect_err("it fails");
        assert_eq!(error.reason, "Failed to load DLL.");
        assert_eq!(error.kind, ahk::dll::NativeFailureKind::NoLibrary);
    }

    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    #[test]
    fn linux_sysv_sixteen_byte_struct_return_reads_rax_and_rdx() {
        let arguments = vec![
            NativeArg {
                kind: NativeType::Int64,
                address: false,
                value: NativeValue::Integer(31_558_149),
            },
            NativeArg {
                kind: NativeType::Int64,
                address: false,
                value: NativeValue::Integer(3600),
            },
        ];
        let answer = run("libc.so.6", "lldiv", NativeType::Struct(16), arguments)
            .expect("libc lldiv call succeeds");
        let NativeValue::Bytes(bytes) = answer.value else {
            panic!("expected 16-byte struct return, got {:?}", answer.value);
        };
        assert_eq!(bytes.len(), 16);
        let quot = i64::from_le_bytes(bytes[0..8].try_into().unwrap());
        let rem = i64::from_le_bytes(bytes[8..16].try_into().unwrap());
        assert_eq!(quot, 8766);
        assert_eq!(rem, 549);
    }

    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    #[test]
    fn linux_sysv_sret_struct_return_larger_than_sixteen_bytes() {
        #[repr(C)]
        struct Triple {
            a: i64,
            b: i64,
            c: i64,
        }
        extern "C" fn make_triple(x: i64, y: i64, z: i64) -> Triple {
            Triple {
                a: x + 1,
                b: y + 2,
                c: z + 3,
            }
        }
        let mut native = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: Convention::Standard,
            returns: NativeType::Struct(24),
            arguments: vec![
                NativeArg {
                    kind: NativeType::Int64,
                    address: false,
                    value: NativeValue::Integer(10),
                },
                NativeArg {
                    kind: NativeType::Int64,
                    address: false,
                    value: NativeValue::Integer(20),
                },
                NativeArg {
                    kind: NativeType::Int64,
                    address: false,
                    value: NativeValue::Integer(30),
                },
            ],
        };
        let answer = super::call_at(make_triple as *const () as u64, &mut native)
            .expect("24-byte sret call succeeds");
        let NativeValue::Bytes(bytes) = answer.value else {
            panic!("expected 24-byte struct return, got {:?}", answer.value);
        };
        assert_eq!(bytes.len(), 24);
        assert_eq!(i64::from_le_bytes(bytes[0..8].try_into().unwrap()), 11);
        assert_eq!(i64::from_le_bytes(bytes[8..16].try_into().unwrap()), 22);
        assert_eq!(i64::from_le_bytes(bytes[16..24].try_into().unwrap()), 33);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_dllcall_sigsegv_is_caught_as_exception() {
        let mut native = NativeCall {
            library: String::new(),
            function: String::new(),
            convention: Convention::Standard,
            returns: NativeType::Int,
            arguments: Vec::new(),
        };
        let error = super::call_at(1, &mut native).expect_err("invalid address faults");
        assert_eq!(error.reason, "An exception was thrown.");
        assert_eq!(error.code, Some(0xC000_0005));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_dllcall_captures_errno_for_a_last_error() {
        crate::errors::set_last_error(0);
        let path = b"/nonexistent-ahk-errno-probe-path\0".to_vec();
        let mut native = NativeCall {
            library: "libc.so.6".to_string(),
            function: "open".to_string(),
            convention: Convention::Cdecl,
            returns: NativeType::Int,
            arguments: vec![
                NativeArg {
                    kind: NativeType::AStr,
                    address: false,
                    value: NativeValue::Bytes(path),
                },
                NativeArg {
                    kind: NativeType::Int,
                    address: false,
                    value: NativeValue::Integer(0),
                },
            ],
        };
        let mut libs = Libraries::new();
        let res = super::call(&mut libs, &mut native).expect("open call succeeds");
        assert_eq!(res.value, NativeValue::Integer(-1));
        assert_eq!(crate::errors::last_error(), 2); // ENOENT
        crate::errors::set_last_error(0);
    }
}
