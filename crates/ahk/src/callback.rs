//! The callbacks of the machine: `RegisterCallback`.
//!
//! A callback is an address the machine calls, and the call runs a
//! function of the script. The tree makes the address out of a pool of
//! trampolines: each one is a function of the machine that knows its
//! place in the pool, and the place names the function of the script.
//!
//! The call of the machine arrives while a `DllCall` runs: the runtime
//! is lent to the machine for the time of the call, and the trampoline
//! takes the loan back to run the function. The callback runs on the
//! thread of the script, the one that makes the `DllCall`; a callback
//! the machine calls on another thread finds no loan and answers zero.
//!
//! The re-entry is the one of a callback of a foreign interface: the
//! native call is blocked while the callback runs, and the runtime is
//! not used by the caller until the call comes back. The loan is a
//! borrow and not a pointer: the caller of the native call lends its
//! borrow of the runtime, the callback of the machine borrows it in its
//! turn, and there is one borrow of the runtime alive at any moment.
//! A pointer to the runtime would be a second borrow of the same place
//! at the same time, and that is undefined behaviour: the runtime of
//! the script would be in an unknown state when the callback comes
//! back.
//!
//! Measured on the binary of AutoHotkey v1.1.37.02: the hook of a
//! script of the v1 runs on the thread of the script -- the same thread
//! of the machine -- and it is nested in the call of the machine: the
//! function of the script calls the machine, and the machine calls the
//! hook again. The nest of the two is the same in the tree and in the
//! v1: it breaks at the depth of thirty and one, the limit of the
//! machine. The v1 does not run the hook of another thread, and the
//! tree does not either.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::cell::{Cell, RefCell};
use std::sync::Mutex;

use crate::builtins::THE_PARAMETERS_OF_A_CALLBACK;
use crate::runtime::{Runtime, Value};

/// The most callbacks the pool carries.
const THE_SLOTS: usize = 64;

/// One registered callback: the function of the script and the number of
/// parameters it takes.
struct Entry {
    name: String,
    params: usize,
    func: Option<Value>,
    event_info: Option<i64>,
    /// The type array of the v2.1: one type per parameter and the return
    /// type at the end. The numeric types of the parameters tell the stub
    /// how to read the registers of the machine.
    types: Option<Vec<String>>,
    /// The `&` option of `CallbackCreate` / `RegisterCallback`: pass the
    /// address of the parameter array as a single argument to the script
    /// function instead of unpacking individual arguments.
    pass_addr: bool,
}

/// The pool of the callbacks, by their place.
static REGISTRY: Mutex<Vec<Option<Entry>>> = Mutex::new(Vec::new());

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    /// The slots of the native calls that go on, the last one first.
    ///
    /// They are pointers to the slots and not pointers to the runtime: the
    /// runtime is lent, and the slot is the one that keeps the loan. The
    /// pointers keep their provenance -- a number would not.
    static SLOTS: RefCell<Vec<*mut TheSlot>> = const { RefCell::new(Vec::new()) };
}

/// The slot of a native call: the runtime is lent to the machine while
/// the call goes on.
///
/// The loan is a borrow of the runtime and not a pointer to it. The
/// callback of the machine takes the borrow out of the slot for the time
/// of its run and puts it back, so the borrow that is alive while the
/// callback runs is the one the caller of the native call made -- and
/// the caller does not use the runtime until the call comes back.
struct TheSlot {
    /// The runtime, lent to the machine.
    the_runtime: Cell<Option<&'static mut Runtime<'static>>>,
}

/// Keep the runtime of the thread for the time of a native call, and
/// answer the place that was there before.
///
/// A call inside a call keeps the outer place: the monitor of a message
/// makes a `DllCall` while a modal dialog pumps, and the runtime has to
/// stay kept when the inner call comes back -- the box goes on pumping.
///
/// The loan of the runtime is a borrow that travels as a value: the
/// callback of the machine borrows it in its turn, and the caller of the
/// native call does not touch the runtime while the call goes on. The
/// lifetime of the loan is the call and no more, and the `static` of it
/// is the lie that the machine makes: the runtime is alive for the time
/// of the call, and it is the same runtime that the caller lent.
pub fn set_current(rt: &mut Runtime<'_>) -> usize {
    let rt: &'static mut Runtime<'static> = unsafe {
        std::mem::transmute::<&mut Runtime<'_>, &'static mut Runtime<'static>>(rt)
    };
    let slot = Box::into_raw(Box::new(TheSlot {
        the_runtime: Cell::new(Some(rt)),
    }));
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let depth = slots.len();
        slots.push(slot);
        depth
    })
}

/// RAII guard restoring [`SLOTS`] even if a native call or modal loop unwinds.
pub struct CurrentRuntimeGuard {
    previous: usize,
}

impl Drop for CurrentRuntimeGuard {
    fn drop(&mut self) {
        clear_current(self.previous);
    }
}

/// Push `rt` onto the current-thread callback slot stack and return an RAII guard.
pub fn guard_current(rt: &mut Runtime<'_>) -> CurrentRuntimeGuard {
    CurrentRuntimeGuard {
        previous: set_current(rt),
    }
}

/// Give the thread back the place it had before the call.
///
/// The slot goes away with the loan: the borrow of the runtime ends
/// there, and the caller of the native call may use the runtime again.
///
/// The calls of the machine are nested, and the slot of a call is the
/// last of the stack. A stack that is deeper than the call expects means
/// that a call-site forgot its `clear_current`: the loan of that call
/// stays lent, and the runtime stays borrowed while the caller uses it.
/// The stack is not cleaned here: the loan of the call that comes back
/// is the one on the top, and the loan of the call that was forgotten is
/// the one under it.
pub fn clear_current(previous: usize) {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if slots.len() <= previous {
            // The calls are not balanced: there is no slot of this call.
            #[cfg(feature = "std")]
            if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                eprintln!(
                    "the stack of the loans of the machine is at {} and the call expects {}",
                    slots.len(),
                    previous
                );
            }
            return;
        }
        let raw = slots.pop().expect("the slot of the call is there");
        unsafe { drop(Box::from_raw(raw)) };
    });
}

/// The slot of the native call that goes on, if there is one.
///
/// The thread may be in the way of its own end: the windows of the thread
/// are destroyed when it ends, and the procedure of each of them asks for
/// the slot of the call that goes on. The thread-local of the slots may be
/// gone by then, and the ask is answered with the absence of a slot: the
/// message goes to the procedure of the machine, and the thread ends.
fn the_slot() -> Option<*mut TheSlot> {
    SLOTS
        .try_with(|slots| slots.borrow().last().copied())
        .ok()
        .flatten()
}

/// Run the answer with the runtime of the thread, if it is lent.
///
/// The loan is taken out of the slot for the time of the answer and it is
/// put back when the answer is done. The answer of a machine that called
/// on a thread that has no loan is `None`: the callback does not run, and
/// the machine gets zero.
fn with_the_runtime<T>(answer: impl FnOnce(&mut Runtime<'_>) -> T) -> Option<T> {
    struct RestoreSlot {
        slot: *mut TheSlot,
        runtime: Option<&'static mut Runtime<'static>>,
    }
    impl Drop for RestoreSlot {
        fn drop(&mut self) {
            if let Some(rt) = self.runtime.take() {
                unsafe { (*self.slot).the_runtime.set(Some(rt)) };
            }
        }
    }
    let slot = the_slot()?;
    let runtime = unsafe { (*slot).the_runtime.take() }?;
    let mut restore = RestoreSlot {
        slot,
        runtime: Some(runtime),
    };
    let rt = restore.runtime.as_deref_mut()?;
    Some(answer(rt))
}

/// A message of the machine arrived while the runtime of the thread is
/// kept (a modal dialog pumps the messages of the thread): the handler
/// `OnMessage` registered for it runs now, and the number it answers is
/// the answer of the window procedure. When nothing is kept, or no
/// handler is registered, the message goes to the procedure of the
/// machine.
pub fn the_message_runs(msg: i64, wparam: i64, lparam: i64, hwnd: i64) -> Option<i64> {
    with_the_runtime(|rt| rt.the_message_runs(msg, wparam, lparam, hwnd)).flatten()
}

/// Synchronously run `OnMessage` handlers (legacy + per-window + global) for
/// `msg` unless events are currently deferred (`callbacks_running > 0` or
/// `Critical, on`). Returns `None` if deferred, `Some(Some(val))` if a handler
/// returned a non-empty value, or `Some(None)` if not suppressed.
pub fn the_on_message_runs(
    msg: i64,
    wparam: i64,
    lparam: i64,
    hwnd: i64,
    gui_name: &str,
    ctrl_name: &str,
) -> Option<Option<i64>> {
    with_the_runtime(|rt| rt.the_on_message_runs(msg, wparam, lparam, hwnd, gui_name, ctrl_name))
        .flatten()
}

/// Run the function that `Gui.OnMessage` named, on the message of a
/// window of the script.
///
/// This is the same loan of the runtime as the one of `the_message_runs`:
/// the machine pumps the messages of the thread while it keeps the runtime
/// for a call, and the handler runs before the message goes on to the
/// procedure of the machine. The handler is named by the script, so it is
/// called by its name with (wParam, lParam, msg, hwnd) -- the shape of the
/// reference. A script that has no such function, or a thread with no
/// runtime kept, answers no number and leaves the message alone.
pub fn the_gui_message_runs(
    name: &str,
    msg: i64,
    wparam: i64,
    lparam: i64,
    hwnd: i64,
) -> Option<i64> {
    with_the_runtime(|rt| {
        let arguments = [
            Value::Int(wparam),
            Value::Int(lparam),
            Value::Int(msg),
            Value::Int(hwnd),
        ];
        rt.the_callback_of_a_name_runs(name, &arguments)
            .ok()
            .and_then(|answer| answer.to_number().map(|number| number as i64))
    })
    .flatten()
}

/// Register a callback and answer the address the machine calls.
///
/// The address is the trampoline of a place of the pool; the place keeps
/// the function of the script. The answer is zero when the pool is full.
pub fn register(name: &str, params: usize) -> usize {
    register_with_event_info(name, params, None)
}

/// Register a callback with an explicit `A_EventInfo` value (the 4th parameter
/// of v1 `RegisterCallback(Function, Options, ParamCount, EventInfo)`).
pub fn register_with_event_info(name: &str, params: usize, event_info: Option<i64>) -> usize {
    if params > THE_PARAMETERS_OF_A_CALLBACK {
        return 0;
    }
    let mut registry = match REGISTRY.lock() {
        Ok(registry) => registry,
        Err(_) => return 0,
    };
    let slot = match registry.iter().position(|entry| entry.is_none()) {
        Some(slot) => slot,
        None => {
            if registry.len() >= THE_SLOTS {
                return 0;
            }
            registry.push(None);
            registry.len() - 1
        }
    };
    let address = THE_TRAMPOLINES[slot] as usize;
    registry[slot] = Some(Entry {
        name: name.to_string(),
        params,
        func: None,
        event_info: Some(event_info.unwrap_or(address as i64)),
        types: None,
        pass_addr: false,
    });
    address
}

/// The trampoline of the place of the pool that an address names.
///
/// The address that the machine calls is a number, and a number has no
/// provenance: a test that calls the trampoline through the number
/// cannot be checked by Miri. This gives the trampoline itself, and the
/// test calls it the way the machine calls it.
pub fn the_trampoline_of(
    address: usize,
) -> Option<
    extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize,
> {
    THE_TRAMPOLINES
        .iter()
        .position(|trampoline| *trampoline as usize == address)
        .map(|slot| THE_TRAMPOLINES[slot])
}

/// `CallbackCreate`: register a function value (not only a name) and answer
/// the callable address of a trampoline of the pool.
pub fn register_value(func: Value, params: usize) -> usize {
    register_value_with_types(func, params, None)
}

/// `CallbackCreate` of the v2.1: register a function value together with the
/// types of its parameters and of its return value.
pub fn register_value_with_types(
    func: Value,
    params: usize,
    types: Option<Vec<String>>,
) -> usize {
    // A callback of more parameters than the machine carries is not a
    // callback of the machine: the answer is zero, and the caller says
    // why.
    if params > THE_PARAMETERS_OF_A_CALLBACK {
        return 0;
    }
    let mut registry = match REGISTRY.lock() {
        Ok(registry) => registry,
        Err(_) => return 0,
    };
    let slot = match registry.iter().position(|entry| entry.is_none()) {
        Some(slot) => slot,
        None => {
            if registry.len() >= THE_SLOTS {
                return 0;
            }
            registry.push(None);
            registry.len() - 1
        }
    };
    registry[slot] = Some(Entry {
        name: String::new(),
        params,
        func: Some(func),
        event_info: None,
        types,
        pass_addr: false,
    });
    THE_TRAMPOLINES[slot] as usize
}

/// The type array recorded for the callback at an address, when there is
/// one. The built-in of the v2.1 records it, and the stub reads it whenever
/// the machine calls the address.
pub fn the_types_of(address: usize) -> Option<Vec<String>> {
    let slot = THE_TRAMPOLINES
        .iter()
        .position(|trampoline| *trampoline as usize == address)?;
    REGISTRY
        .lock()
        .ok()?
        .get(slot)
        .and_then(|entry| entry.as_ref())
        .and_then(|entry| entry.types.clone())
}

/// Record the type array of a callback the desktop already made.
///
/// The desktop makes the address and keeps the function of the script; this
/// adds the types the v2.1 read from the third argument of `CallbackCreate`.
/// The answer says whether the address named a place of the pool.
pub fn record_types(address: usize, types: Vec<String>) -> bool {
    let Some(slot) = THE_TRAMPOLINES
        .iter()
        .position(|trampoline| *trampoline as usize == address)
    else {
        return false;
    };
    let Ok(mut registry) = REGISTRY.lock() else {
        return false;
    };
    let Some(entry) = registry.get_mut(slot).and_then(|entry| entry.as_mut()) else {
        return false;
    };
    entry.types = Some(types);
    true
}

/// Record whether the callback at `address` uses the `&` option (passing the
/// address of its machine-word parameter list as a single argument).
pub fn record_pass_addr(address: usize, pass_addr: bool) -> bool {
    let Some(slot) = THE_TRAMPOLINES
        .iter()
        .position(|trampoline| *trampoline as usize == address)
    else {
        return false;
    };
    let Ok(mut registry) = REGISTRY.lock() else {
        return false;
    };
    let Some(entry) = registry.get_mut(slot).and_then(|entry| entry.as_mut()) else {
        return false;
    };
    entry.pass_addr = pass_addr;
    true
}

/// The most parameters a callback of the pool carries. The v1
/// `RegisterCallback(FuncObj, Options, ParamCount)` answers the count of the
/// `Func` when the script names none, capped here, so the v1 handlers need
/// no call into the built-ins for the number.
pub fn the_cap_of_the_parameters_of_a_callback() -> usize {
    THE_PARAMETERS_OF_A_CALLBACK
}

/// Record the `A_EventInfo` value for a callback registered via `create_callback`
/// (the 4th parameter of v1 `RegisterCallback(FuncObj, Options, ParamCount, EventInfo)`).
pub fn record_event_info(address: usize, event_info: Option<i64>) -> bool {
    let Some(slot) = THE_TRAMPOLINES
        .iter()
        .position(|trampoline| *trampoline as usize == address)
    else {
        return false;
    };
    let Ok(mut registry) = REGISTRY.lock() else {
        return false;
    };
    let Some(entry) = registry.get_mut(slot).and_then(|entry| entry.as_mut()) else {
        return false;
    };
    entry.event_info = Some(event_info.unwrap_or(address as i64));
    true
}

/// `CallbackFree`: let a place of the pool go.
pub fn free(address: usize) {
    release_if_callback(address);
}

/// Release a callback slot when `address` is one of the static trampolines
/// returned by `RegisterCallback` / `CallbackCreate`.
///
/// Returns `true` if `address` matched a trampoline (even if already freed),
/// so `DllCall("GlobalFree", "UPtr", cb)` in v1 scripts does not pass a
/// static `.text` function address to Win32 `GlobalFree`.
pub fn release_if_callback(address: usize) -> bool {
    let Some(slot) = THE_TRAMPOLINES.iter().position(|&t| t as usize == address) else {
        return false;
    };
    if let Ok(mut registry) = REGISTRY.lock()
        && let Some(entry) = registry.get_mut(slot) {
            *entry = None;
        }
    true
}

/// Run the function of a place of the pool with the arguments of the
/// machine.
///
/// The arguments are the numbers the machine put in the registers of
/// the call; the function takes as many as it was registered with. The
/// answer is the number the function answers.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// registers of the call are the parameters of the function of the script,
/// in the order of the call. The hook of the messages of a script of the v1
/// is a `WH_CALLWNDPROC`, and the machine calls it with
/// `(nCode, wParam, lParam)`: the third number is the pointer of the
/// `CWPSTRUCT`, and the `NumGet(lP+0, 2*A_PtrSize, "UInt")` of the
/// a script of the v1 reads the message out of it. The probes are in
/// the probe of the measurement (three parameters), of four and of one and two.
#[derive(Clone, Copy)]
#[allow(dead_code)]
enum RawSlot {
    Bits(usize),
    Float64(f64),
    Float32(f32),
}

fn invoke_common(
    slot: usize,
    read_arg: impl Fn(usize, Option<&str>) -> RawSlot,
) -> (usize, u64) {
    let entry = {
        let registry = match REGISTRY.lock() {
            Ok(registry) => registry,
            Err(_) => return (0, 0),
        };
        match registry.get(slot).and_then(|entry| entry.as_ref()) {
            Some(entry) => Entry {
                name: entry.name.clone(),
                params: entry.params,
                func: entry.func.clone(),
                event_info: entry.event_info,
                types: entry.types.clone(),
                pass_addr: entry.pass_addr,
            },
            None => return (0, 0),
        }
    };
    let returns_name = entry
        .types
        .as_ref()
        .and_then(|types| types.last())
        .map(|name| name.to_lowercase());
    let returns_void = returns_name.as_deref() == Some("void");
    let _ = DEPTH.try_with(|d| d.set(d.get() + 1));
    let answer = with_the_runtime(|rt| {
        let mut raw_addr_args = [0usize; THE_PARAMETERS_OF_A_CALLBACK];
        let values: Vec<Value> = if entry.pass_addr {
            let count = entry.params.min(THE_PARAMETERS_OF_A_CALLBACK);
            for (place, slot) in raw_addr_args.iter_mut().take(count).enumerate() {
                *slot = match read_arg(place, None) {
                    RawSlot::Bits(bits) => bits,
                    RawSlot::Float32(v) => v.to_bits() as usize,
                    RawSlot::Float64(v) => v.to_bits() as usize,
                };
            }
            alloc::vec![Value::Int(raw_addr_args.as_ptr() as i64)]
        } else {
            (0..entry.params)
                .map(|place| {
                    let named = entry
                        .types
                        .as_ref()
                        .and_then(|types| types.get(place))
                        .map(|name| name.to_lowercase());
                    let raw = read_arg(place, named.as_deref());
                    match raw {
                        RawSlot::Float32(v) => Value::Float(v as f64),
                        RawSlot::Float64(v) => Value::Float(v),
                        RawSlot::Bits(arg) => match named.as_deref() {
                            Some("float32" | "float") => {
                                Value::Float(f32::from_bits(arg as u32) as f64)
                            }
                            Some("float64" | "double") => Value::Float(f64::from_bits(arg as u64)),
                            Some("int8" | "char") => Value::Int((arg as i8) as i64),
                            Some("uint8" | "uchar") => Value::Int((arg as u8) as i64),
                            Some("int16" | "short") => Value::Int((arg as i16) as i64),
                            Some("uint16" | "ushort") => Value::Int((arg as u16) as i64),
                            Some("int32" | "int") => Value::Int((arg as i32) as i64),
                            Some("uint32" | "uint") => Value::Int((arg as u32) as i64),
                            Some("int64" | "uint64" | "intptr" | "ptr" | "uptr") | None => {
                                Value::Int(arg as i64)
                            }
                            Some(cls) => {
                                if let Some(pointed) = rt.pointed_class_of(cls) {
                                    if arg == 0 {
                                        Value::Unset
                                    } else {
                                        rt.the_struct_at(&pointed, arg as i64, 0)
                                            .unwrap_or(Value::Int(arg as i64))
                                    }
                                } else if rt.the_struct_layout(cls).is_some() {
                                    if let Ok(inst) = rt.construct_struct_empty(cls, 0) {
                                        let raw = (arg as u64).to_le_bytes();
                                        let _ = rt.write_struct_bytes(&inst, &raw, 0);
                                        inst
                                    } else {
                                        Value::Int(arg as i64)
                                    }
                                } else {
                                    Value::Int(arg as i64)
                                }
                            }
                        },
                    }
                })
                .collect()
        };
        let prev_event_info = if let Some(info) = entry.event_info {
            let prev = rt.lookup("A_EventInfo");
            rt.set_global("A_EventInfo", Value::Int(info));
            Some(prev)
        } else {
            None
        };
        let result = if let Some(func) = &entry.func {
            rt.the_callback_runs(func, &values)
        } else {
            rt.the_callback_of_a_name_runs(&entry.name, &values)
        };
        if let Some(Some(val)) = prev_event_info {
            rt.set_global("A_EventInfo", val);
        }
        result.map(|value| -> (usize, u64) {
            if returns_void {
                return (0usize, 0u64);
            }
            match returns_name.as_deref() {
                Some("float32" | "float") => {
                    let bits = (value.to_number().unwrap_or(0.0) as f32).to_bits() as u64;
                    (bits as usize, bits)
                }
                Some("float64" | "double") => {
                    let bits = value.to_number().unwrap_or(0.0).to_bits();
                    (bits as usize, bits)
                }
                Some(cls)
                    if crate::structs::numeric(cls).is_none()
                        && rt.the_struct_layout(cls).is_some() =>
                {
                    let instance = if rt.is_instance_of_struct(&value, cls) {
                        Some(value)
                    } else if let Ok(temp) = rt.construct_struct_empty(cls, 0) {
                        if rt.has_struct_value_accessor(&temp, cls, true)
                            && rt.write_property(&temp, "__value", value, 0).is_ok()
                        {
                            Some(temp)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(inst) = instance
                        && let Ok(bytes) = rt.read_struct_bytes(&inst, 0)
                    {
                        let mut buf = [0u8; 8];
                        let n = bytes.len().min(8);
                        buf[..n].copy_from_slice(&bytes[..n]);
                        return (u64::from_le_bytes(buf) as usize, 0);
                    }
                    (0usize, 0)
                }
                _ => (value.to_number().unwrap_or(0.0) as i64 as usize, 0),
            }
        })
    });
    let _ = DEPTH.try_with(|d| d.set(d.get().saturating_sub(1)));
    match answer {
        Some(Ok(out)) => out,
        Some(Err(failure)) => {
            #[cfg(feature = "std")]
            if std::env::var_os("AHK_DEBUG_CALLBACK").is_some() {
                eprintln!("the callback {} failed: {}", entry.name, failure.message);
            }
            (0, 0)
        }
        None => (0, 0),
    }
}

#[cfg(all(not(miri), target_arch = "x86_64", target_os = "windows"))]
#[repr(C)]
struct Win64Frame {
    gprs: [usize; 4],
    xmms: [u64; 4],
    stack_ptr: *const usize,
    out_int: usize,
    out_float: u64,
}

#[cfg(all(not(miri), target_arch = "x86_64", target_os = "windows"))]
unsafe extern "C" fn invoke_win64(slot: usize, frame: *mut Win64Frame) {
    let frame = unsafe { &mut *frame };
    let (out_int, out_float) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        invoke_common(slot, |place, kind| {
            if place < 4 {
                match kind {
                    Some("float32" | "float") => {
                        RawSlot::Float32(f32::from_bits(frame.xmms[place] as u32))
                    }
                    Some("float64" | "double") => RawSlot::Float64(f64::from_bits(frame.xmms[place])),
                    _ => RawSlot::Bits(frame.gprs[place]),
                }
            } else {
                let bits = unsafe { *frame.stack_ptr.add(place - 4) };
                match kind {
                    Some("float32" | "float") => RawSlot::Float32(f32::from_bits(bits as u32)),
                    Some("float64" | "double") => RawSlot::Float64(f64::from_bits(bits as u64)),
                    _ => RawSlot::Bits(bits),
                }
            }
        })
    }))
    .unwrap_or((0, 0));
    frame.out_int = out_int;
    frame.out_float = out_float;
}

#[cfg(all(not(miri), target_arch = "x86_64", target_os = "windows"))]
#[unsafe(naked)]
extern "C" fn trampoline<const SLOT: usize>(
    _a0: usize,
    _a1: usize,
    _a2: usize,
    _a3: usize,
    _a4: usize,
    _a5: usize,
    _a6: usize,
    _a7: usize,
) -> usize {
    core::arch::naked_asm!(
        "sub rsp, 120",
        "mov [rsp + 32], rcx",
        "mov [rsp + 40], rdx",
        "mov [rsp + 48], r8",
        "mov [rsp + 56], r9",
        "movsd [rsp + 64], xmm0",
        "movsd [rsp + 72], xmm1",
        "movsd [rsp + 80], xmm2",
        "movsd [rsp + 88], xmm3",
        "lea r9, [rsp + 160]",
        "mov [rsp + 96], r9",
        "mov ecx, {slot}",
        "lea rdx, [rsp + 32]",
        "call {invoke}",
        "mov rax, [rsp + 104]",
        "movsd xmm0, [rsp + 112]",
        "add rsp, 120",
        "ret",
        slot = const SLOT,
        invoke = sym invoke_win64,
    );
}

#[cfg(all(not(miri), target_arch = "x86_64", not(target_os = "windows")))]
#[repr(C)]
struct SysV64Frame {
    gprs: [usize; 6],
    xmms: [u64; 8],
    stack_ptr: *const usize,
    out_int: usize,
    out_float: u64,
}

#[cfg(all(not(miri), target_arch = "x86_64", not(target_os = "windows")))]
unsafe extern "C" fn invoke_sysv64(slot: usize, frame: *mut SysV64Frame) {
    let frame = unsafe { &mut *frame };
    let int_cursor = Cell::new(0usize);
    let float_cursor = Cell::new(0usize);
    let stack_cursor = Cell::new(0usize);
    let (out_int, out_float) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        invoke_common(slot, |_place, kind| match kind {
            Some("float32" | "float") => {
                let fi = float_cursor.get();
                float_cursor.set(fi + 1);
                if fi < 8 {
                    RawSlot::Float32(f32::from_bits(frame.xmms[fi] as u32))
                } else {
                    let si = stack_cursor.get();
                    stack_cursor.set(si + 1);
                    let bits = unsafe { *frame.stack_ptr.add(si) };
                    RawSlot::Float32(f32::from_bits(bits as u32))
                }
            }
            Some("float64" | "double") => {
                let fi = float_cursor.get();
                float_cursor.set(fi + 1);
                if fi < 8 {
                    RawSlot::Float64(f64::from_bits(frame.xmms[fi]))
                } else {
                    let si = stack_cursor.get();
                    stack_cursor.set(si + 1);
                    let bits = unsafe { *frame.stack_ptr.add(si) };
                    RawSlot::Float64(f64::from_bits(bits as u64))
                }
            }
            _ => {
                let ii = int_cursor.get();
                int_cursor.set(ii + 1);
                if ii < 6 {
                    RawSlot::Bits(frame.gprs[ii])
                } else {
                    let si = stack_cursor.get();
                    stack_cursor.set(si + 1);
                    let bits = unsafe { *frame.stack_ptr.add(si) };
                    RawSlot::Bits(bits)
                }
            }
        })
    }))
    .unwrap_or((0, 0));
    frame.out_int = out_int;
    frame.out_float = out_float;
}

#[cfg(all(not(miri), target_arch = "x86_64", not(target_os = "windows")))]
#[unsafe(naked)]
extern "C" fn trampoline<const SLOT: usize>(
    _a0: usize,
    _a1: usize,
    _a2: usize,
    _a3: usize,
    _a4: usize,
    _a5: usize,
    _a6: usize,
    _a7: usize,
) -> usize {
    core::arch::naked_asm!(
        "sub rsp, 136",
        "mov [rsp], rdi",
        "mov [rsp + 8], rsi",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], rcx",
        "mov [rsp + 32], r8",
        "mov [rsp + 40], r9",
        "movsd [rsp + 48], xmm0",
        "movsd [rsp + 56], xmm1",
        "movsd [rsp + 64], xmm2",
        "movsd [rsp + 72], xmm3",
        "movsd [rsp + 80], xmm4",
        "movsd [rsp + 88], xmm5",
        "movsd [rsp + 96], xmm6",
        "movsd [rsp + 104], xmm7",
        "lea rax, [rsp + 144]",
        "mov [rsp + 112], rax",
        "mov edi, {slot}",
        "mov rsi, rsp",
        "call {invoke}",
        "mov rax, [rsp + 120]",
        "movsd xmm0, [rsp + 128]",
        "add rsp, 136",
        "ret",
        slot = const SLOT,
        invoke = sym invoke_sysv64,
    );
}

#[cfg(all(not(miri), target_arch = "aarch64"))]
#[repr(C)]
struct Aarch64Frame {
    gprs: [usize; 8],
    floats: [u64; 8],
    out_int: usize,
    out_float: u64,
}

#[cfg(all(not(miri), target_arch = "aarch64"))]
unsafe extern "C" fn invoke_aarch64(slot: usize, frame: *mut Aarch64Frame) {
    let frame = unsafe { &mut *frame };
    let int_cursor = Cell::new(0usize);
    let float_cursor = Cell::new(0usize);
    let (out_int, out_float) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        invoke_common(slot, |_place, kind| match kind {
            Some("float32" | "float") => {
                let fi = float_cursor.get();
                float_cursor.set(fi + 1);
                RawSlot::Float32(f32::from_bits(frame.floats[fi.min(7)] as u32))
            }
            Some("float64" | "double") => {
                let fi = float_cursor.get();
                float_cursor.set(fi + 1);
                RawSlot::Float64(f64::from_bits(frame.floats[fi.min(7)]))
            }
            _ => {
                let ii = int_cursor.get();
                int_cursor.set(ii + 1);
                RawSlot::Bits(frame.gprs[ii.min(7)])
            }
        })
    }))
    .unwrap_or((0, 0));
    frame.out_int = out_int;
    frame.out_float = out_float;
}

#[cfg(all(not(miri), target_arch = "aarch64"))]
#[unsafe(naked)]
extern "C" fn trampoline<const SLOT: usize>(
    _a0: usize,
    _a1: usize,
    _a2: usize,
    _a3: usize,
    _a4: usize,
    _a5: usize,
    _a6: usize,
    _a7: usize,
) -> usize {
    core::arch::naked_asm!(
        "stp x29, x30, [sp, #-16]!",
        "sub sp, sp, #144",
        "stp x0, x1, [sp]",
        "stp x2, x3, [sp, #16]",
        "stp x4, x5, [sp, #32]",
        "stp x6, x7, [sp, #48]",
        "stp d0, d1, [sp, #64]",
        "stp d2, d3, [sp, #80]",
        "stp d4, d5, [sp, #96]",
        "stp d6, d7, [sp, #112]",
        "mov w0, #{slot}",
        "mov x1, sp",
        "bl {invoke}",
        "ldr x0, [sp, #128]",
        "ldr d0, [sp, #136]",
        "add sp, sp, #144",
        "ldp x29, x30, [sp], #16",
        "ret",
        slot = const SLOT,
        invoke = sym invoke_aarch64,
    );
}

#[cfg(any(miri, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
extern "C" fn trampoline<const SLOT: usize>(
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
) -> usize {
    let args = [a0, a1, a2, a3, a4, a5, a6, a7];
    invoke_common(SLOT, |place, _| RawSlot::Bits(args[place])).0
}

macro_rules! trampoline_array {
    ($($index:literal),* $(,)?) => {
        static THE_TRAMPOLINES: [extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize; THE_SLOTS] = [
            $(trampoline::<$index>,)*
        ];
    };
}

trampoline_array!(
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
);

#[cfg(test)]
mod tests {
    use super::*;

    /// A callback of more parameters than the machine carries is refused.
    ///
    /// The trampoline of the pool reads eight arguments, and the pool has
    /// no place for a callback of more: the answer is zero, and the
    /// caller says why.
    #[test]
    fn a_callback_of_nine_is_refused() {
        assert_eq!(register_value(Value::Unset, 9), 0);
        assert_ne!(register_value(Value::Unset, 8), 0);
    }

    #[test]
    fn current_runtime_guard_restores_slot_on_panic_unwind() {
        struct EmptyFake;
        impl crate::desktop::Desktop for EmptyFake {}
        impl crate::desktop::Keyboard for EmptyFake {
            fn type_text(&mut self, _: &str) -> Result<String, String> { Ok(String::new()) }
            fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> { Ok(String::new()) }
        }
        impl crate::desktop::Pointer for EmptyFake {
            fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> { Ok(String::new()) }
        }
        impl crate::desktop::Screen for EmptyFake {
            fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> { Ok(String::new()) }
            fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> { Ok(String::new()) }
        }
        impl crate::desktop::Windows for EmptyFake {}
        impl crate::desktop::WindowsRead for EmptyFake {}
        impl crate::desktop::WindowsChange for EmptyFake {}
        impl crate::desktop::Processes for EmptyFake {
            fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> { Ok((0, String::new(), String::new())) }
        }
        impl crate::desktop::Files for EmptyFake {
            fn working_directory(&mut self) -> Result<String, String> { Ok(String::new()) }
            fn initial_working_directory(&mut self) -> Result<String, String> { Ok(String::new()) }
        }
        impl crate::desktop::Clipboard for EmptyFake {}
        impl crate::desktop::Timers for EmptyFake {}
        impl crate::desktop::Hotkeys for EmptyFake {
            fn register_hotkey(&mut self, _: &str) -> Result<String, String> { Ok(String::new()) }
            fn fired_hotkey(&mut self) -> Result<Option<String>, String> { Ok(None) }
        }
        impl crate::desktop::Native for EmptyFake {}
        impl crate::desktop::Com for EmptyFake {}
        impl crate::desktop::Pictures for EmptyFake {}
        impl crate::desktop::Network for EmptyFake {}
        impl crate::desktop::Sound for EmptyFake {}
        impl crate::desktop::Machine for EmptyFake {}
        impl crate::desktop::Dialogs for EmptyFake {}

        let depth_before = SLOTS.with(|s| s.borrow().len());
        let mut fake = EmptyFake;
        let mut rt = Runtime::new(&mut fake, std::time::Duration::from_secs(1));
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = guard_current(&mut rt);
            assert_eq!(SLOTS.with(|s| s.borrow().len()), depth_before + 1);
            panic!("simulated native unwind");
        }));
        assert!(panicked.is_err());
        assert_eq!(SLOTS.with(|s| s.borrow().len()), depth_before);
    }
}
