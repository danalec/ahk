//! The guard of a call into the machine.
//!
//! A call into the machine can fault: the callee writes to an address that
//! is not there, and the process dies with it. The v2 does not: the call is
//! wrapped in a handler of the exceptions, and the fault becomes a failure
//! that the script can take -- *"An exception was thrown."*, with the code
//! of the exception in the `Extra` of it.
//!
//! Measured on the binary of v2.0.33: the `ComCall` of a method that writes
//! to an address that is not there is refused with *"An exception was
//! thrown."*, the `Extra` of the failure is `0xc0000005`, and the script
//! takes the refusal in a `try`.
//!
//! The guard is the handler of the exceptions of the machine: it is called
//! when the call faults, and it puts the call back where it was, with the
//! answer of the call lost.
//!
//! The way back is the return of the callee: it is on the stack of the
//! thread, under the frames that the callee made. The handler looks for it
//! -- a place inside the trampoline of the call -- and puts the return
//! there: the callee is left, and the trampoline goes on as if the call had
//! answered.
//!
//! A stack that does not carry the return is a stack of a fault that is not
//! the one of a call: the handler does not touch it, the exception goes on,
//! and the process dies the way it died before the guard.

use std::cell::Cell;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
    EXCEPTION_POINTERS, M128A,
};
use windows_sys::Win32::System::Memory::{
    VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS,
};

thread_local! {
    /// The code of the exception of the last call that faulted.
    ///
    /// The code is zero when no call faulted: the codes of the exceptions of
    /// the machine are never zero.
    static THE_CODE: Cell<u32> = const { Cell::new(0) };

    /// The state of the call that is in flight.
    ///
    /// The trampoline of the call writes it before the call: the return of
    /// the call -- the place of the stack that the callee comes back to --
    /// and the registers that the callee has to give back.
    static THE_STATE: Cell<TheState> = const { Cell::new(TheState::EMPTY) };
}

/// The state of a call that is in flight.
///
/// The callee has to give the registers of the ABI back, and some of them
/// it does not: the guard of the call puts them back, the way the callee
/// would have done it.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct TheState {
    /// The return of the call.
    pub the_return: u64,
    /// The registers that the callee has to give back: RBX, RBP, RDI, RSI,
    /// R12, R14 and R15.
    pub the_registers: [u64; 7],
    /// Non-volatile XMM registers XMM6..XMM15 (Win64 ABI).
    pub the_xmm: [u128; 10],
}

impl TheState {
    /// The state of a call that is not in flight.
    const EMPTY: TheState = TheState {
        the_return: 0,
        the_registers: [0; 7],
        the_xmm: [0; 10],
    };
}

/// The place of the cell that holds the state of the call.
///
/// The place is the same for every call of the thread: the trampoline
/// writes the state in it, and the guard reads it.
pub fn the_place_of_the_state() -> u64 {
    THE_STATE.with(|cell| cell as *const Cell<TheState> as u64)
}

/// The state of the call that is in flight.
pub fn the_state_of_the_call() -> TheState {
    THE_STATE.with(|cell| cell.get())
}

/// The state of the call goes back to the one that was in flight.
pub fn the_state_is_given_back(previous: TheState) {
    THE_STATE.with(|cell| cell.set(previous));
}

/// The handler of the exceptions, installed once.
///
/// The handler stays for the life of the process: it is the machine that
/// calls it, and the machine does not take it back.
static THE_HANDLER: OnceLock<()> = OnceLock::new();

/// Install the handler of the exceptions of the machine.
///
/// The call is the only thing that the guard is for, and the handler is
/// cheap when nothing faults: the machine calls it first, and it looks at
/// the exception and gives it back.
pub fn the_guard_is_installed() {
    THE_HANDLER.get_or_init(|| unsafe {
        AddVectoredExceptionHandler(1, Some(the_handler));
    });
}

/// Forget the fault of the last call.
///
/// The call forgets it before it starts: a call that does not fault must not
/// answer with the fault of the one before it.
pub fn the_fault_is_forgotten() {
    THE_CODE.with(|code| code.set(0));
}

/// The code of the exception of the last call that faulted, if it faulted.
pub fn the_fault() -> Option<u32> {
    THE_CODE.with(|code| {
        let code = code.get();
        if code == 0 {
            None
        } else {
            Some(code)
        }
    })
}

/// The handler of the exceptions of the machine.
///
/// The handler answers only for the access violation of a call: the fault
/// of the code of the tree is not the fault of a call, and the tree does
/// not survive it.
unsafe extern "system" fn the_handler(pointers: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the machine calls the handler with the pointers of the
    // exception that it is telling about, and the handler reads them and
    // changes the context of the thread.
    unsafe {
        if pointers.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let record = (*pointers).ExceptionRecord;
        if record.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let code = (*record).ExceptionCode;
        if code != EXCEPTION_ACCESS_VIOLATION {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let context = (*pointers).ContextRecord;
        if context.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        // The return of the callee is on the stack of the thread.
        let Some((back, place)) = the_return_of_the_callee((*context).Rsp) else {
            return EXCEPTION_CONTINUE_SEARCH;
        };
        // The registers that the callee had to give back, and that it did
        // not give back: the call goes on as if the callee had returned by
        // itself.
        //
        // Measured on the machine: the `Next` of the shell leaves RBX at
        // zero when it writes to an address that is not there, and the
        // trampoline of the call comes back with it.
        let state = the_state_of_the_call();
        (*context).Rbx = state.the_registers[0];
        (*context).Rbp = state.the_registers[1];
        (*context).Rdi = state.the_registers[2];
        (*context).Rsi = state.the_registers[3];
        (*context).R12 = state.the_registers[4];
        (*context).R13 = the_place_of_the_state();
        (*context).R14 = state.the_registers[5];
        (*context).R15 = state.the_registers[6];
        let m128 = |bits: u128| M128A {
            Low: bits as u64,
            High: (bits >> 64) as i64,
        };
        (*context).Anonymous.Anonymous.Xmm6 = m128(state.the_xmm[0]);
        (*context).Anonymous.Anonymous.Xmm7 = m128(state.the_xmm[1]);
        (*context).Anonymous.Anonymous.Xmm8 = m128(state.the_xmm[2]);
        (*context).Anonymous.Anonymous.Xmm9 = m128(state.the_xmm[3]);
        (*context).Anonymous.Anonymous.Xmm10 = m128(state.the_xmm[4]);
        (*context).Anonymous.Anonymous.Xmm11 = m128(state.the_xmm[5]);
        (*context).Anonymous.Anonymous.Xmm12 = m128(state.the_xmm[6]);
        (*context).Anonymous.Anonymous.Xmm13 = m128(state.the_xmm[7]);
        (*context).Anonymous.Anonymous.Xmm14 = m128(state.the_xmm[8]);
        (*context).Anonymous.Anonymous.Xmm15 = m128(state.the_xmm[9]);
        // The call goes back to the trampoline, and the answer of it is lost.
        (*context).Rsp = place + 8;
        (*context).Rip = back;
        (*context).Rax = 0;
        THE_CODE.with(|cell| cell.set(code as u32));
        EXCEPTION_CONTINUE_EXECUTION
    }
}

/// The return of the callee, and the place of it on the stack.
///
/// The return is the place that the trampoline of the call wrote down
/// before the call: it is the only place of the stack that the handler
/// takes, and the frames of the callee do not carry it.
unsafe fn the_return_of_the_callee(stack: u64) -> Option<(u64, u64)> {
    let back = the_state_of_the_call().the_return;
    if back == 0 {
        return None;
    }
    let reach = stack.saturating_add(64 * 1024);
    let mut at = stack;
    while at < reach {
        // The pages of the stack are read one at a time: a page that is not
        // there to be read ends the search.
        //
        // SAFETY: the machine is asked about the page of the address, and
        // the answer is a structure that the machine fills.
        let mut info = unsafe { core::mem::zeroed::<MEMORY_BASIC_INFORMATION>() };
        let asked = unsafe {
            VirtualQuery(
                at as *const core::ffi::c_void,
                &mut info,
                core::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if asked == 0 {
            return None;
        }
        if info.State != MEM_COMMIT || (info.Protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0 {
            return None;
        }
        let region = (info.BaseAddress as u64).saturating_add(info.RegionSize as u64);
        let page_end = region.min(reach);
        while at.saturating_add(8) <= page_end {
            // SAFETY: the page is committed and it is not guarded, and the
            // address + 8 bytes is inside it.
            let value = unsafe { core::ptr::read_unaligned(at as *const u64) };
            if value == back {
                return Some((value, at));
            }
            at = at.saturating_add(8);
        }
        if at < page_end {
            at = page_end;
        }
    }
    None
}
