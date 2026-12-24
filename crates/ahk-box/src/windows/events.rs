//! The events of the COM of the machine.
//!
//! The machine calls a script at every event of an object it has been
//! connected to. The call arrives at the `sink` -- an `IDispatch` that
//! the tree makes and the machine owns -- and the sink puts it in the
//! queue that the desktop reads between the statements of the script.
//!
//! The shape is the one of the v2.0.33, read in its source
//! (`source/script_com.cpp` of the reference tree): the name of the
//! member comes from the type information of the events interface, the
//! name of the event is the prefix and the name of the member, and the
//! object that fired the event goes as the last argument.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use std::sync::{Arc, Mutex};

use ahk::desktop::ComValue;
use windows_sys::core::{GUID, HRESULT};

/// An event that the machine gave.
#[derive(Clone, Debug)]
pub struct TheEvent {
    /// The name of the event: the prefix and the name of the member.
    pub name: String,
    /// The pointer of the object that fired the event.
    pub object: u64,
    /// The kind of the value of the object: the `VARTYPE` of v2.
    pub kind: i64,
    /// The arguments of the event.
    pub arguments: Vec<ComValue>,
}

/// The `VARIANT` of the machine.
///
/// The `VARIANT` of the machine is twenty-four bytes: the kind, three words
/// that are kept, and a union of sixteen bytes. The value of every kind the
/// tree reads is the first eight bytes of that union, and the machine writes
/// the whole of it. A place of sixteen bytes made the machine read the second
/// argument of a call out of the middle of the first one, and made the answer
/// of `Invoke` and the `VariantClear` spill eight bytes over what came after
/// them.
#[repr(C)]
pub(crate) struct TheVariant {
    pub(crate) kind: u16,
    _reserved1: u16,
    _reserved2: u16,
    _reserved3: u16,
    pub(crate) data: u64,
    #[cfg(target_pointer_width = "64")]
    _reserved4: u64,
}

/// The `DISPPARAMS` of the machine.
#[repr(C)]
pub(crate) struct TheParameters {
    /// The arguments, reversed: the last one comes first.
    pub(crate) arguments: *mut TheVariant,
    /// The named arguments.
    pub(crate) named: *mut i32,
    /// How many arguments there are.
    pub(crate) count: u32,
    /// How many named arguments there are.
    pub(crate) named_count: u32,
}

/// Dereference a `VT_BYREF` (`0x4000`) variant into a plain non-byref variant
/// for value extraction, or return `None` when the pointer is null or cyclic.
fn deref_byref_variant(variant: &TheVariant) -> Option<TheVariant> {
    deref_byref_variant_at(variant, 0)
}

fn deref_byref_variant_at(variant: &TheVariant, depth: u8) -> Option<TheVariant> {
    const MAX_BYREF_DEPTH: u8 = 4;
    if depth >= MAX_BYREF_DEPTH {
        return None;
    }
    if variant.kind & 0x4000 == 0 {
        return Some(TheVariant {
            kind: variant.kind,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: variant.data,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        });
    }
    let ptr = variant.data as *const u8;
    if ptr.is_null() {
        return None;
    }
    // `VT_BYREF | VT_ARRAY | elem`: the `data` field points to `SAFEARRAY*`.
    if variant.kind & 0x2000 != 0 {
        let parray = unsafe { (ptr as *const *mut c_void).read_unaligned() };
        return Some(TheVariant {
            kind: variant.kind & !0x4000,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: parray as u64,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        });
    }
    let base = variant.kind & 0x0FFF;
    if base == 12 {
        let inner = unsafe { (ptr as *const TheVariant).read_unaligned() };
        return deref_byref_variant_at(&inner, depth + 1);
    }
    let data = unsafe {
        match base {
            16 | 17 => u64::from(ptr.read()),
            2 | 11 | 18 => u64::from((ptr as *const u16).read_unaligned()),
            3 | 4 | 19 | 22 | 23 => u64::from((ptr as *const u32).read_unaligned()),
            5 | 20 | 21 => (ptr as *const u64).read_unaligned(),
            8 | 9 | 13 => (ptr as *const usize).read_unaligned() as u64,
            _ => (ptr as *const u64).read_unaligned(),
        }
    };
    Some(TheVariant {
        kind: base,
        _reserved1: 0,
        _reserved2: 0,
        _reserved3: 0,
        data,
        #[cfg(target_pointer_width = "64")]
        _reserved4: 0,
    })
}

/// The value of a variant of the machine, in the shape of the desktop.
fn the_value_of(variant: &TheVariant) -> ComValue {
    let Some(resolved) = deref_byref_variant(variant) else {
        return ComValue::Number(0.0);
    };
    match resolved.kind {
        // `VT_BSTR`.
        8 => {
            let pointer = resolved.data as *const u16;
            if pointer.is_null() {
                return ComValue::Text(String::new());
            }
            let mut length = 0usize;
            unsafe {
                while *pointer.add(length) != 0 {
                    length += 1;
                }
                ComValue::Text(String::from_utf16_lossy(std::slice::from_raw_parts(
                    pointer, length,
                )))
            }
        }
        // `VT_I1`.
        16 => ComValue::Number((resolved.data as u8) as i8 as f64),
        // `VT_UI1`.
        17 => ComValue::Number((resolved.data as u8) as f64),
        // `VT_I2`.
        2 => ComValue::Number((resolved.data as u16) as i16 as f64),
        // `VT_UI2`.
        18 => ComValue::Number((resolved.data as u16) as f64),
        // `VT_BOOL`: the machine writes a true as `VARIANT_TRUE` (-1), and
        // the v2 answers 1 for it. Measured on the binary of v2.0.33:
        // `dict.Exists("one")` is `1` there and was `-1` on the tree.
        11 => ComValue::Number(if resolved.data as u16 != 0 { 1.0 } else { 0.0 }),
        // `VT_I4` and `VT_INT`.
        3 | 22 => ComValue::Number((resolved.data as u32) as i32 as f64),
        // `VT_UI4` and `VT_UINT`.
        19 | 23 => ComValue::Number((resolved.data as u32) as f64),
        // `VT_R4`.
        4 => ComValue::Number(f32::from_bits(resolved.data as u32) as f64),
        // `VT_R8`.
        5 => ComValue::Number(f64::from_bits(resolved.data)),
        // `VT_I8`.
        20 => ComValue::Number(resolved.data as i64 as f64),
        // `VT_UI8`.
        21 => ComValue::Number(resolved.data as f64),
        // `VT_DISPATCH` and `VT_UNKNOWN`.
        9 | 13 => ComValue::Pointer(resolved.data),
        _ => ComValue::Number(0.0),
    }
}

/// The value of the desktop, in the shape of the machine.
pub(crate) fn the_variant_of(value: &ComValue) -> TheVariant {
    let mut variant = TheVariant {
        kind: 0,
        _reserved1: 0,
        _reserved2: 0,
        _reserved3: 0,
        data: 0,
        #[cfg(target_pointer_width = "64")]
        _reserved4: 0,
    };
    match value {
        ComValue::Number(number) => {
            if number.fract() == 0.0
                && *number >= i32::MIN as f64
                && *number <= i32::MAX as f64
            {
                variant.kind = 3; // VT_I4
                variant.data = (*number as i32 as u32) as u64;
            } else {
                variant.kind = 5; // VT_R8
                variant.data = number.to_bits();
            }
        }
        ComValue::Text(text) => {
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bstr = unsafe { windows_sys::Win32::Foundation::SysAllocString(wide.as_ptr()) };
            if !bstr.is_null() {
                variant.kind = 8; // VT_BSTR
                variant.data = bstr as u64;
            }
        }
        ComValue::Pointer(pointer) => {
            variant.kind = 9; // VT_DISPATCH
            variant.data = *pointer;
        }
    }
    variant
}

/// Decode a Win32 `SAFEARRAY` from a `VT_ARRAY` variant into `ComAnswer::Array`.
///
/// Resolves `SafeArray*` from `oleaut32.dll` dynamically via `the_symbol_of`
/// so the static Windows import table stays untouched.
fn the_safearray_answer(variant_kind: u16, parray: *mut c_void) -> ahk::desktop::ComAnswer {
    use ahk::desktop::ComAnswer;
    let clean_kind = i64::from(variant_kind & !0x4000);
    let elem_vt = variant_kind & 0x0FFF;
    if parray.is_null() {
        return ComAnswer::Array {
            kind: clean_kind,
            pointer: 0,
            dims: vec![(0, 0)],
            items: Vec::new(),
        };
    }
    type GetDim = unsafe extern "system" fn(*mut c_void) -> u32;
    type GetBound = unsafe extern "system" fn(*mut c_void, u32, *mut i32) -> HRESULT;
    type GetElement = unsafe extern "system" fn(*mut c_void, *const i32, *mut c_void) -> HRESULT;

    let (Some(p_dim), Some(p_lbound), Some(p_ubound), Some(p_elem)) = (
        super::sys::the_symbol_of("oleaut32.dll", "SafeArrayGetDim"),
        super::sys::the_symbol_of("oleaut32.dll", "SafeArrayGetLBound"),
        super::sys::the_symbol_of("oleaut32.dll", "SafeArrayGetUBound"),
        super::sys::the_symbol_of("oleaut32.dll", "SafeArrayGetElement"),
    ) else {
        return ComAnswer::Array {
            kind: clean_kind,
            pointer: 0,
            dims: vec![(0, 0)],
            items: Vec::new(),
        };
    };

    let get_dim: GetDim = unsafe { std::mem::transmute(p_dim) };
    let get_lbound: GetBound = unsafe { std::mem::transmute(p_lbound) };
    let get_ubound: GetBound = unsafe { std::mem::transmute(p_ubound) };
    let get_elem: GetElement = unsafe { std::mem::transmute(p_elem) };

    let dim_count = unsafe { get_dim(parray) } as usize;
    if dim_count == 0 || dim_count > 8 {
        return ComAnswer::Array {
            kind: clean_kind,
            pointer: 0,
            dims: vec![(0, 0)],
            items: Vec::new(),
        };
    }

    let mut dims = Vec::with_capacity(dim_count);
    let mut total: usize = 1;
    for d in 1..=(dim_count as u32) {
        let mut lbound: i32 = 0;
        let mut ubound: i32 = -1;
        unsafe {
            if get_lbound(parray, d, &mut lbound) < 0 || get_ubound(parray, d, &mut ubound) < 0 {
                return ComAnswer::Array {
                    kind: clean_kind,
                    pointer: 0,
                    dims: vec![(0, 0)],
                    items: Vec::new(),
                };
            }
        }
        let count = if ubound >= lbound {
            (i64::from(ubound) - i64::from(lbound) + 1) as usize
        } else {
            0
        };
        dims.push((i64::from(lbound), count));
        total = match total.checked_mul(count) {
            Some(next) if next <= 1_000_000 => next,
            _ => {
                return ComAnswer::Array {
                    kind: clean_kind,
                    pointer: 0,
                    dims,
                    items: Vec::new(),
                };
            }
        };
    }

    let mut items = Vec::with_capacity(total);
    if total > 0 {
        let mut indices: Vec<i32> = dims.iter().map(|(lb, _)| *lb as i32).collect();
        for _ in 0..total {
            let item = read_safearray_element(get_elem, parray, &indices, elem_vt);
            items.push(item);
            // Increment row-major odometer from innermost dimension outward.
            for d in (0..dim_count).rev() {
                let (lb, count) = dims[d];
                let next = i64::from(indices[d]) + 1;
                if next < lb + (count as i64) {
                    indices[d] = next as i32;
                    break;
                }
                indices[d] = lb as i32;
            }
        }
    }

    ComAnswer::Array {
        kind: clean_kind,
        pointer: 0,
        dims,
        items,
    }
}

/// Read a single element from a Win32 `SAFEARRAY` at `indices`.
fn read_safearray_element(
    get_elem: unsafe extern "system" fn(*mut c_void, *const i32, *mut c_void) -> HRESULT,
    parray: *mut c_void,
    indices: &[i32],
    elem_vt: u16,
) -> ahk::desktop::ComAnswer {
    use ahk::desktop::ComAnswer;
    unsafe {
        match elem_vt {
            12 => {
                // `VT_VARIANT`: `SafeArrayGetElement` copies into `elem`, and
                // `the_answer_of` converts + calls `VariantClear(&mut elem)`.
                let mut elem: TheVariant = std::mem::zeroed();
                if get_elem(
                    parray,
                    indices.as_ptr(),
                    &mut elem as *mut TheVariant as *mut c_void,
                ) >= 0
                {
                    the_answer_of(&mut elem)
                } else {
                    ComAnswer::Empty
                }
            }
            8 => {
                // `VT_BSTR`: `SafeArrayGetElement` allocates a copy that we free.
                let mut bstr: *mut u16 = std::ptr::null_mut();
                if get_elem(
                    parray,
                    indices.as_ptr(),
                    &mut bstr as *mut *mut u16 as *mut c_void,
                ) >= 0
                {
                    let text = if bstr.is_null() {
                        String::new()
                    } else {
                        let mut len = 0usize;
                        while *bstr.add(len) != 0 {
                            len += 1;
                        }
                        let s = String::from_utf16_lossy(std::slice::from_raw_parts(bstr, len));
                        windows_sys::Win32::Foundation::SysFreeString(bstr as *const u16);
                        s
                    };
                    ComAnswer::Text(text)
                } else {
                    ComAnswer::Empty
                }
            }
            2 => {
                let mut v: i16 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut i16 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            3 | 22 => {
                let mut v: i32 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut i32 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            4 => {
                let mut v: f32 = 0.0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut f32 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            5 => {
                let mut v: f64 = 0.0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut f64 as *mut c_void) >= 0 {
                    ComAnswer::Number(v)
                } else {
                    ComAnswer::Empty
                }
            }
            11 => {
                let mut v: i16 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut i16 as *mut c_void) >= 0 {
                    ComAnswer::Bool(v != 0)
                } else {
                    ComAnswer::Empty
                }
            }
            16 => {
                let mut v: i8 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut i8 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            17 => {
                let mut v: u8 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut u8 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            18 => {
                let mut v: u16 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut u16 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            19 | 23 => {
                let mut v: u32 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut u32 as *mut c_void) >= 0 {
                    ComAnswer::Number(f64::from(v))
                } else {
                    ComAnswer::Empty
                }
            }
            20 => {
                let mut v: i64 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut i64 as *mut c_void) >= 0 {
                    ComAnswer::Number(v as f64)
                } else {
                    ComAnswer::Empty
                }
            }
            21 => {
                let mut v: u64 = 0;
                if get_elem(parray, indices.as_ptr(), &mut v as *mut u64 as *mut c_void) >= 0 {
                    ComAnswer::Number(v as f64)
                } else {
                    ComAnswer::Empty
                }
            }
            9 | 13 => {
                // `SafeArrayGetElement` calls `AddRef` on interface pointers.
                let mut ptr: *mut c_void = std::ptr::null_mut();
                if get_elem(
                    parray,
                    indices.as_ptr(),
                    &mut ptr as *mut *mut c_void as *mut c_void,
                ) >= 0
                    && !ptr.is_null()
                {
                    ComAnswer::Object {
                        pointer: ptr as u64,
                        kind: i64::from(elem_vt),
                    }
                } else {
                    ComAnswer::Empty
                }
            }
            _ => ComAnswer::Number(0.0),
        }
    }
}

/// The answer of the machine, in the shape of the desktop.
///
/// The `VARIANT` is the machine's: what is inside it goes back to the
/// machine, and an object that the script keeps is held one more time
/// before the machine gives its own hold away.
pub(crate) fn the_answer_of(variant: &mut TheVariant) -> ahk::desktop::ComAnswer {
    use ahk::desktop::ComAnswer;
    let answer = if let Some(resolved) = deref_byref_variant(&*variant) {
        if resolved.kind & 0x2000 != 0 {
            the_safearray_answer(resolved.kind, resolved.data as *mut c_void)
        } else {
            let kind = resolved.kind;
            match kind {
                0 | 1 => ComAnswer::Empty,
                11 => ComAnswer::Bool(resolved.data as u16 != 0),
                8 => {
                    let value = the_value_of(&resolved);
                    match value {
                        ComValue::Text(text) => ComAnswer::Text(text),
                        _ => ComAnswer::Empty,
                    }
                }
                9 | 13 => {
                    let pointer = resolved.data as *mut c_void;
                    if pointer.is_null() {
                        ComAnswer::Empty
                    } else {
                        unsafe {
                            let vtbl = *(pointer as *const *const usize);
                            if !vtbl.is_null() {
                                type AddRef = unsafe extern "system" fn(*mut c_void) -> u32;
                                let add_ref: AddRef = std::mem::transmute(*vtbl.add(1));
                                add_ref(pointer);
                            }
                        }
                        ComAnswer::Object {
                            pointer: resolved.data,
                            kind: i64::from(kind),
                        }
                    }
                }
                _ => match the_value_of(&resolved) {
                    ComValue::Number(number) => ComAnswer::Number(number),
                    _ => ComAnswer::Empty,
                },
            }
        }
    } else {
        ComAnswer::Empty
    };
    unsafe {
        // The layout of `TheVariant` is the one of the `VARIANT` of the
        // machine: the kind, three reserved words, and the data.
        windows_sys::Win32::System::Variant::VariantClear(
            variant as *mut TheVariant as *mut windows_sys::Win32::System::Variant::VARIANT,
        );
    }
    answer
}

/// The `IDispatch` that the machine calls when an event fires.
///
/// The first field is the pointer to the table of the methods, and the
/// table is in the object.
///
/// The `QueryInterface` answers the `IDispatch` and the interface of
/// the events: the machine asks for the events interface before it
/// calls the `sink`. This is the shape of the v2.0.33, read in its
/// source (`source/script_com.cpp`).
#[repr(C)]
pub struct TheSink {
    /// The pointer to the table of the methods.
    table: *const usize,
    /// The table: the address of each method, in its place.
    methods: [usize; 7],
    /// The count of the references that the machine holds.
    references: AtomicU32,
    /// The type information of the events interface.
    type_info: *mut c_void,
    /// The number of the events interface.
    events_iid: GUID,
    /// The queue of the events that the machine gave.
    events: Arc<Mutex<Vec<TheEvent>>>,
    /// The prefix of the names of the events.
    prefix: String,
    /// The pointer of the object of the events.
    object: u64,
    /// The kind of the value of the object.
    kind: i64,
}

impl TheSink {
    /// The `sink` of the events of an object, made on the heap: the
    /// machine holds the pointer and gives it back with `Release`.
    pub fn new(
        type_info: *mut c_void,
        events_iid: &GUID,
        prefix: &str,
        events: Arc<Mutex<Vec<TheEvent>>>,
        object: u64,
        kind: i64,
    ) -> *mut TheSink {
        let sink = Box::new(Self {
            table: std::ptr::null(),
            methods: [
                the_query_interface as *const () as usize,
                the_add_ref as *const () as usize,
                the_release as *const () as usize,
                the_count_of_the_types as *const () as usize,
                the_type_information as *const () as usize,
                the_ids_of_the_names as *const () as usize,
                the_invoke as *const () as usize,
            ],
            references: AtomicU32::new(1),
            type_info,
            events_iid: *events_iid,
            events,
            prefix: prefix.to_string(),
            object,
            kind,
        });
        let sink = Box::into_raw(sink);
        // The table is inside the object: the pointer points at it.
        unsafe { (*sink).table = (*sink).methods.as_ptr() };
        sink
    }

    /// The name of the member that the number of the call names.
    fn the_name_of_the_member(&self, number: i32) -> Option<String> {
        if self.type_info.is_null() {
            return None;
        }
        unsafe {
            // `ITypeInfo::GetNames` is the eighth method of the table.
            type GetNames = unsafe extern "system" fn(
                *mut c_void,
                i32,
                *mut *mut u16,
                u32,
                *mut u32,
            ) -> HRESULT;
            let get: GetNames = std::mem::transmute(the_slot_of(self.type_info, 7));
            let mut name: *mut u16 = std::ptr::null_mut();
            let mut count = 0u32;
            if get(self.type_info, number, &mut name, 1, &mut count) < 0 || name.is_null() {
                return None;
            }
            let mut length = 0usize;
            while *name.add(length) != 0 {
                length += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, length));
            windows_sys::Win32::Foundation::SysFreeString(name.cast());
            Some(text)
        }
    }

    /// The arguments of the call, in the order that the script takes them.
    fn the_arguments(&self, parameters: *mut TheParameters) -> Vec<ComValue> {
        let mut arguments = Vec::new();
        if parameters.is_null() {
            return arguments;
        }
        let parameters = unsafe { &*parameters };
        if parameters.arguments.is_null() {
            return arguments;
        }
        // The arguments come reversed: the last one comes first.
        for index in (0..parameters.count).rev() {
            let variant = unsafe { &*parameters.arguments.add(index as usize) };
            arguments.push(the_value_of(variant));
        }
        arguments
    }
}

const THE_OK: HRESULT = 0;
/// `E_NOINTERFACE`.
const NO_INTERFACE: HRESULT = -2147467262;
/// `E_FAIL`.
const THE_FAILURE: HRESULT = -2147467259;
/// `DISP_E_MEMBERNOTFOUND`.
const MEMBER_NOT_FOUND: HRESULT = 0x8002_0003u32 as i32;

/// The `QueryInterface` of the `sink`.
///
/// The `sink` answers the `IUnknown`, the `IDispatch` and the interface
/// of the events. Measured on the machine of the tree:
/// the object fires the `Invoke` of the `sink` with the number of the
/// member when the `sink` answers the interface of the events and the
/// count of the types; with the interface refused the object calls
/// nothing.
extern "system" fn the_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    unsafe {
        if this.is_null() || iid.is_null() || out.is_null() {
            if !out.is_null() {
                *out = std::ptr::null_mut();
            }
            return THE_FAILURE;
        }
        *out = std::ptr::null_mut();
        // The `IDispatch`: `{00020400-…-000000000046}`.
        let dispatch: [u8; 16] = [
            0x00, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x46,
        ];
        // The `IUnknown`: `{00000000-0000-0000-C000-000000000046}`.
        let unknown: [u8; 16] = [
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x46,
        ];
        let sink = &*(this as *const TheSink);
        let wanted: [u8; 16] = std::mem::transmute(sink.events_iid);
        let bytes: [u8; 16] = std::mem::transmute(*iid);
        if bytes != dispatch && bytes != unknown && bytes != wanted {
            return NO_INTERFACE;
        }
        *out = this;
        the_add_ref(this);
    }
    THE_OK
}

/// The `AddRef` of the `sink`.
extern "system" fn the_add_ref(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    unsafe {
        let sink = &*(this as *const TheSink);
        let mut current = sink.references.load(Ordering::Relaxed);
        loop {
            let Some(next) = current.checked_add(1) else {
                return u32::MAX;
            };
            match sink.references.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return next,
                Err(actual) => current = actual,
            }
        }
    }
}

/// The `Release` of the `sink`.
extern "system" fn the_release(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    unsafe {
        let sink = &*(this as *const TheSink);
        let mut current = sink.references.load(Ordering::Relaxed);
        loop {
            let Some(next) = current.checked_sub(1) else {
                return 0;
            };
            match sink.references.compare_exchange_weak(
                current,
                next,
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    if next == 0 {
                        std::sync::atomic::fence(Ordering::Acquire);
                        if !sink.type_info.is_null() {
                            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
                            let release: Release =
                                std::mem::transmute(the_slot_of(sink.type_info, 2));
                            release(sink.type_info);
                        }
                        drop(Box::from_raw(this as *mut TheSink));
                    }
                    return next;
                }
                Err(actual) => current = actual,
            }
        }
    }
}

/// The `GetTypeInfoCount` of the `sink`.
///
/// Measured on the machine of the tree: the object of the
/// `MSXML2.DOMDocument` calls the `Invoke` of the `sink` with the number
/// of the member when the `sink` answers the interface of the events and
/// the count of the types, one. With the count zero, or with the
/// interface of the events refused, the object calls nothing: the raw
/// slots of the interface of the events are what it knows, and it wants
/// the information of the type to read them. The v2.0.33 answers the
/// three, and the machine is the one the v2 was written against.
extern "system" fn the_count_of_the_types(_this: *mut c_void, out: *mut u32) -> HRESULT {
    unsafe {
        if !out.is_null() {
            *out = 1;
        }
    }
    THE_OK
}

/// The `GetTypeInfo` of the `sink`: the information of the events
/// interface, held one more time for the machine.
extern "system" fn the_type_information(
    this: *mut c_void,
    _index: u32,
    _lcid: u32,
    out: *mut *mut c_void,
) -> HRESULT {
    unsafe {
        if out.is_null() {
            return THE_FAILURE;
        }
        let sink = &*(this as *const TheSink);
        if sink.type_info.is_null() {
            *out = std::ptr::null_mut();
            return NO_INTERFACE;
        }
        type AddRef = unsafe extern "system" fn(*mut c_void) -> u32;
        let table = *(sink.type_info as *const *const *mut c_void);
        let add_ref: AddRef = std::mem::transmute(*table.add(1));
        add_ref(sink.type_info);
        *out = sink.type_info;
    }
    THE_OK
}

/// The `GetIDsOfNames` of the `sink`.
extern "system" fn the_ids_of_the_names(
    this: *mut c_void,
    _iid: *const GUID,
    names: *mut *mut u16,
    count: u32,
    _lcid: u32,
    out: *mut i32,
) -> HRESULT {
    unsafe {
        let sink = &*(this as *const TheSink);
        for index in 0..count {
            let name = *names.add(index as usize);
            let mut length = 0usize;
            while *name.add(length) != 0 {
                length += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(name, length));
            let Some(number) = the_number_of_the_member_of(sink.type_info, &text) else {
                return MEMBER_NOT_FOUND;
            };
            *out.add(index as usize) = number;
        }
    }
    THE_OK
}

/// The `Invoke` of the `sink`: the machine gave an event.
extern "system" fn the_invoke(
    this: *mut c_void,
    number: i32,
    _iid: *const GUID,
    _lcid: u32,
    _flags: u16,
    parameters: *mut TheParameters,
    _result: *mut TheVariant,
    _exception: *mut u8,
    _argument_error: *mut u32,
) -> HRESULT {
    unsafe {
        let sink = &*(this as *const TheSink);
        let Some(member) = sink.the_name_of_the_member(number) else {
            return MEMBER_NOT_FOUND;
        };
        let arguments = sink.the_arguments(parameters);
        let event = TheEvent {
            name: format!("{}{member}", sink.prefix),
            object: sink.object,
            kind: sink.kind,
            arguments,
        };
        if let Ok(mut events) = sink.events.lock() {
            events.push(event);
        }
    }
    THE_OK
}

/// The address of a method in the table of an object of the machine.
///
/// The first field of the object is the pointer to the table, and the
/// table holds one address in each place.
fn the_slot_of(object: *mut c_void, number: usize) -> usize {
    unsafe {
        let table = *(object as *const *const usize);
        *table.add(number)
    }
}

/// The number of the member of this name in the type information.
fn the_number_of_the_member_of(type_info: *mut c_void, name: &str) -> Option<i32> {
    if type_info.is_null() {
        return None;
    }
    unsafe {
        // `ITypeInfo::GetIDsOfNames` is the eleventh method of the
        // table, and it takes no locale.
        type GetIDsOfNames =
            unsafe extern "system" fn(*mut c_void, *mut *mut u16, u32, *mut i32) -> HRESULT;
        let get: GetIDsOfNames = std::mem::transmute(the_slot_of(type_info, 10));
        let mut wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut names: *mut u16 = wide.as_mut_ptr();
        let mut number: i32 = 0;
        if get(type_info, &mut names, 1, &mut number) < 0 {
            None
        } else {
            Some(number)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_of_the_machine_becomes_the_value_of_the_desktop() {
        // The number of the `VT_R8` is the bits of the float, the text
        // of the `VT_BSTR` is the wide text, and the object of the
        // `VT_UNKNOWN` is the pointer.
        let number = TheVariant {
            kind: 5,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: 4.0f64.to_bits(),
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        assert_eq!(the_value_of(&number), ComValue::Number(4.0));
        let pointer = TheVariant {
            kind: 13,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: 0x1_0000,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        assert_eq!(the_value_of(&pointer), ComValue::Pointer(0x1_0000));
        let wide: Vec<u16> = "Speakers"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let text = TheVariant {
            kind: 8,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: wide.as_ptr() as u64,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        assert_eq!(the_value_of(&text), ComValue::Text("Speakers".to_string()));
    }

    #[test]
    fn the_variant_is_the_one_of_the_machine() {
        // The `VARIANT` of the machine is twenty-four bytes and the value is
        // the first eight bytes of the union: a place of sixteen bytes made
        // the machine read the second argument of a call out of the middle
        // of the first one, and `Add` of the `Scripting.Dictionary` answered
        // 0x80020008 on the tree while the binary of the v2 added the item
        // (measured on the machine of the tree).
        #[cfg(target_pointer_width = "64")]
        assert_eq!(core::mem::size_of::<TheVariant>(), 24);
        #[cfg(target_pointer_width = "32")]
        assert_eq!(core::mem::size_of::<TheVariant>(), 16);
        assert_eq!(core::mem::offset_of!(TheVariant, data), 8);
    }

    #[test]
    fn the_sink_names_the_member_of_the_machine() {
        // One object of the machine: the source of the events of the
        // `MSXML2.DOMDocument` gives the names `ondataavailable` and
        // `onreadystatechange` for the numbers 198 and -609 -- the same
        // numbers that the object carries to the `Invoke` of the `sink`
        // (measured on the machine of the tree). The tree
        // had the read of the method of the table one dereference short:
        // it called the seventh field of the object as the method, and
        // the name came back of nowhere -- the event was lost in quiet.
        let object = crate::windows::com::the_object_of_the_class("MSXML2.DOMDocument.6.0", None)
            .expect("the object of the machine");
        let class = crate::windows::com::the_class_information_of_the_object(&object)
            .expect("the information of the class")
            .expect("the class of the object of the machine");
        let source = crate::windows::com::the_interface_of_the_source_of_the_events(class)
            .expect("the source of the events of the class");
        let sink = TheSink {
            table: std::ptr::null(),
            methods: [0; 7],
            references: AtomicU32::new(1),
            type_info: source,
            events_iid: GUID {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            events: Arc::new(Mutex::new(Vec::new())),
            prefix: String::new(),
            object: 0,
            kind: 0,
        };
        assert_eq!(
            sink.the_name_of_the_member(-609).as_deref(),
            Some("onreadystatechange")
        );
        assert_eq!(
            sink.the_name_of_the_member(198).as_deref(),
            Some("ondataavailable")
        );
        unsafe {
            type Release = unsafe extern "system" fn(*mut c_void) -> u32;
            let table = *(source as *const *const *mut c_void);
            let release: Release = std::mem::transmute(*table.add(2));
            release(source);
        }
    }

    #[test]
    fn the_sink_goes_back_to_the_machine_when_the_last_reference_goes() {
        // The table of the `sink` points at the methods of the `sink`
        // itself, and the count of the references falls to the machine.
        let events = Arc::new(Mutex::new(Vec::new()));
        let iid = GUID {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        };
        let sink = TheSink::new(std::ptr::null_mut(), &iid, "On", events, 7, 9);
        let pointer = sink as *mut c_void;
        assert_eq!(the_add_ref(pointer), 2);
        assert_eq!(the_release(pointer), 1);
        assert_eq!(the_release(pointer), 0);
    }

    #[test]
    fn deref_byref_variant_guards_cycles_and_unwraps_scalars_and_arrays() {
        let mut cyc = TheVariant {
            kind: 0x4000 | 12,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: 0,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        cyc.data = (&mut cyc as *mut TheVariant) as u64;
        assert!(deref_byref_variant(&cyc).is_none());

        let mut val: i32 = 12345;
        let byref_i4 = TheVariant {
            kind: 0x4000 | 3,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: (&mut val as *mut i32) as u64,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        let unwrapped = deref_byref_variant(&byref_i4).expect("unwrap i4");
        assert_eq!(unwrapped.kind, 3);
        assert_eq!(unwrapped.data as i32, 12345);

        let mut inner_arr = TheVariant {
            kind: 0x2000 | 3,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: 0,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        let mut byref_var = TheVariant {
            kind: 0x4000 | 12,
            _reserved1: 0,
            _reserved2: 0,
            _reserved3: 0,
            data: (&mut inner_arr as *mut TheVariant) as u64,
            #[cfg(target_pointer_width = "64")]
            _reserved4: 0,
        };
        assert!(matches!(
            the_answer_of(&mut byref_var),
            ahk::desktop::ComAnswer::Array { kind: 0x2003, .. }
        ));
    }
}
