//! The instances of the `Struct` of the AHK_H: the fields, the items and
//! the methods of the page `Struct.htm`.
//!
//! An instance is a view over a buffer of the runtime: the memory, the
//! place where the view begins in it, and the type it is of. A field that
//! is a structure, an element of an array and the target of a pointer are
//! views of their own over the same memory, so a write through one of them
//! is read through every other, and through the `Buffer` itself -- and,
//! under the h1, through the variable whose memory the script gave
//! (`Struct("x,y",&pointMem)`).
//!
//! The page gives the order of an access: "always Structure -> Array ->
//! Pointer -> etc. -> field". A pointer is read as an array of what it
//! points at, of as many items as the memory holds, so `s.1.1` of
//! `Struct("*UInt")` is the first `UInt` behind the pointer, and `pt.p.x`
//! of `POINT *p` is the field of the first `POINT` behind it. The methods
//! number the items the same way: behind a pointer, `SetCapacity(2,8)`
//! gives memory to the item the number 2 reads. With no number they ask
//! the pointer itself -- the one the view was reached through. The empty
//! key asks for addresses: one is the address of the view, and every one
//! after it is the pointer at the address before.
//!
//! A view is whole -- an instance, or the target of a pointer -- or a
//! part, a field or an item of one. A whole view holds more than its
//! definition says when the script made the memory bigger; a part holds
//! what its definition says, and what lies past it is another field.
//!
//! **Not measured on a binary of the fork:** the release binaries do not
//! start on this host. The readings of the page that are the tree's are
//! listed in `docs/dialects/ahk-h-dialect.md`, under H3.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::struct_def::{Field, Kind, Type, the_number_of_a_pointer, the_size_at, the_type_of};
use crate::classes::buffer;
use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, SharedCell, TypeName, Value};

/// The width of the pointer of the machine the tree runs on.
const THE_POINTER_SIZE: usize = core::mem::size_of::<usize>();

/// The keys an instance keeps its state under.
///
/// A key begins with the mark of the hidden properties, so the enumeration
/// does not show it and a name of the script cannot reach it.
const THE_MEMORY: &str = "\u{1}struct memory";
const THE_OFFSET: &str = "\u{1}struct offset";
const THE_TYPE: &str = "\u{1}struct type";
/// The pointer a view was reached through, when it was.
const THE_SLOT_MEMORY: &str = "\u{1}struct slot memory";
const THE_SLOT_OFFSET: &str = "\u{1}struct slot offset";
/// The instance is one the script holds, made by `Struct` or by
/// `Clone`: its memory may be made another size.
const THE_ROOT: &str = "\u{1}struct root";
/// The view is the target of a pointer that is 0.
const THE_NULL: &str = "\u{1}struct null";
/// The view is a field a structure names, and not a whole structure.
const THE_PART: &str = "\u{1}struct part";

/// A block the script allocated for a pointer: what `SetCapacity` made, and
/// what a text written to a text pointer made.
pub struct Block {
    /// The memory that holds the pointer of the block, and the place of the
    /// pointer in it.
    holder: SharedCell<Vec<u8>>,
    place: usize,
    /// The block itself: a buffer of the run.
    memory: Value,
    /// How many bytes were asked for, which may be fewer than the block
    /// holds: `GetCapacity` answers it.
    capacity: usize,
}

/// What the run keeps for the instances of the `Struct`: the types they are
/// of, and the blocks their pointers name. The table belongs to one run.
#[derive(Default)]
pub struct TheState {
    types: Vec<Rc<Type>>,
    blocks: Vec<Block>,
}

/// A view: an instance, a field that is a structure, an element of an array
/// or the target of a pointer.
#[derive(Clone)]
struct TheView {
    /// The buffer whose bytes the view reads and writes.
    memory: Value,
    cell: SharedCell<Vec<u8>>,
    /// Where the view begins in the memory.
    offset: usize,
    type_: Rc<Type>,
    /// The first bit of a bit field inside its unit, and how many it takes.
    bit_offset: u8,
    bits: u8,
    /// The view is the target of a pointer that is 0: its type is known
    /// and its memory is empty, so `sizeof` and `Size()` answer, and a read
    /// or a write through it is refused.
    is_null: bool,
    /// The view is a whole structure -- an instance, or the target of a
    /// pointer -- and not a field a structure names or the item of an
    /// array: only a whole one holds more than its definition says, when
    /// the script made the memory bigger.
    whole: bool,
    /// The pointer the view was reached through, when it was: the buffer
    /// that holds the pointer and the place of it. `SetCapacity`,
    /// `GetCapacity` and `GetPointer` with no field answer for that
    /// pointer, and `IsPointer` answers true for the view.
    slot: Option<(Value, usize)>,
}

/// The memory a pointer names.
struct TheMemory {
    memory: Value,
    cell: SharedCell<Vec<u8>>,
    /// Where the pointer lands in the memory, and how many bytes follow.
    distance: usize,
    length: usize,
}

/// The key of an access: a field by its name, an item by its number, or the
/// empty key, which asks for the address.
#[derive(Clone, Copy)]
enum Key<'a> {
    Named(&'a str),
    Index(i64),
    Empty,
    /// A value that names nothing: an object given as a key.
    Other,
}

fn fail(line: u32, message: impl Into<String>) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: message.into(),
        line,
    })
}

/// Whether the value is an instance the script holds, whose memory may
/// be made another size.
fn is_a_root(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.borrow().value_of(THE_ROOT).is_some(),
        _ => false,
    }
}

/// The class of a value, when it is an object.
fn the_class_of(value: &Value) -> Option<String> {
    match value {
        Value::Object(object) => Some(object.borrow().class.clone()),
        _ => None,
    }
}

/// Whether the value is an instance of the `Struct`.
pub fn is_an_instance(value: &Value) -> bool {
    the_class_of(value).is_some_and(|class| class == "struct")
}

/// The whole number a value holds, the way a field takes it.
///
/// A float is truncated and a text that holds a number is the number; a
/// value that is not a number is refused the way v2 refuses it.
fn the_number(value: &Value, line: u32) -> Result<f64, RuntimeFailure> {
    value
        .to_number_strict()
        .map_err(|wanted| fail(line, crate::runtime::expected_type(wanted, value.type_name())))
}

/// The unsigned type of a width in bytes, which reads a unit without a sign.
fn the_unsigned_of(width: usize) -> crate::dll::NativeType {
    match width {
        1 => crate::dll::NativeType::UChar,
        2 => crate::dll::NativeType::UShort,
        4 => crate::dll::NativeType::UInt,
        _ => crate::dll::NativeType::UInt64,
    }
}

/// The mask of a number of bits.
fn the_mask(bits: u8) -> u64 {
    if bits >= 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    }
}

/// The key a value stands for.
fn the_key(value: &Value) -> Key<'_> {
    match value {
        Value::Int(index) => Key::Index(*index),
        Value::Float(number) => Key::Index(*number as i64),
        Value::Text(text) => the_key_of_a_name(text.as_str()),
        _ => Key::Other,
    }
}

/// The key a name stands for: a number is an index, the empty text asks for
/// the address, and anything else is the name of a field.
fn the_key_of_a_name(name: &str) -> Key<'_> {
    if name.is_empty() {
        Key::Empty
    } else if let Ok(index) = name.trim().parse::<i64>() {
        Key::Index(index)
    } else {
        Key::Named(name.trim())
    }
}

/// The text a key stands for, for the message of a refusal.
fn the_text_of_a_key(key: Key<'_>) -> String {
    match key {
        Key::Named(name) => name.to_string(),
        Key::Index(index) => index.to_string(),
        Key::Empty => String::new(),
        Key::Other => "an object".to_string(),
    }
}

/// The bytes of a text in an encoding, with the terminator of the encoding
/// when `terminated`.
fn the_bytes_of_a_text(text: &str, wide: bool, terminated: bool) -> Vec<u8> {
    let mut out = Vec::new();
    if wide {
        for unit in text.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        if terminated {
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    } else {
        out.extend(text.chars().map(|letter| letter as u32 as u8));
        if terminated {
            out.push(0);
        }
    }
    out
}

/// The text of the bytes of an encoding, up to the terminator or to `limit`
/// characters.
fn the_text_of_the_bytes(bytes: &[u8], wide: bool, limit: usize) -> String {
    if wide {
        let mut units = Vec::new();
        for pair in bytes.as_chunks::<2>().0.iter().take(limit) {
            let unit = u16::from_le_bytes([pair[0], pair[1]]);
            if unit == 0 {
                break;
            }
            units.push(unit);
        }
        String::from_utf16_lossy(&units)
    } else {
        bytes
            .iter()
            .take(limit)
            .copied()
            .take_while(|&byte| byte != 0)
            .map(char::from)
            .collect()
    }
}

/// The character a unit of an encoding holds.
fn the_char_of_a_unit(unit: u32) -> String {
    char::from_u32(unit)
        .filter(|letter| *letter != '\0')
        .map(String::from)
        .unwrap_or_default()
}

/// The unit of an encoding that holds the first character of a text.
fn the_unit_of_a_char(text: &str, wide: bool) -> u32 {
    match text.chars().next() {
        Some(letter) if wide => letter.encode_utf16(&mut [0u16; 2])[0] as u32,
        Some(letter) => u32::from(letter as u8),
        None => 0,
    }
}

impl TheView {
    /// The view of a part of this one, at `offset` bytes from its start.
    fn at(&self, offset: usize, type_: Rc<Type>) -> TheView {
        TheView {
            memory: self.memory.clone(),
            cell: self.cell.clone(),
            offset: self.offset.saturating_add(offset),
            type_,
            bit_offset: 0,
            bits: 0,
            is_null: self.is_null,
            whole: false,
            slot: None,
        }
    }

    /// The refusal of a read or a write through a pointer that is 0.
    fn the_refusal_of_the_null(&self, line: u32) -> RuntimeFailure {
        fail(
            line,
            "the pointer of the Struct is 0: give it memory with SetCapacity before it is read or written",
        )
    }

    /// The view of a field of the structure this one is.
    fn the_field(&self, field: &Field) -> TheView {
        let mut view = self.at(field.offset, Rc::new(field.type_.clone()));
        view.bit_offset = field.bit_offset;
        view.bits = field.bits;
        view
    }

    /// The address of the view in the memory of the machine.
    fn the_address(&self, rt: &mut Runtime) -> i64 {
        if self.is_null {
            return 0;
        }
        let address = buffer::ptr_of_cell(&self.memory, &self.cell).saturating_add(self.offset as i64);
        // `NumGet` and `StrGet` are given this address back, so the runtime
        // has to know which buffer it names.
        rt.remember_a_buffer_at(address, self.memory.clone());
        address
    }

    /// The object of the script that is the view.
    fn the_object(&self, rt: &mut Runtime) -> Value {
        let place = rt.the_place_of_a_struct_type(&self.type_);
        let mut state = vec![
            (THE_MEMORY, self.memory.clone()),
            (THE_OFFSET, Value::Int(self.offset as i64)),
            (THE_TYPE, Value::Int(place as i64)),
        ];
        if let Some((memory, place)) = &self.slot {
            state.push((THE_SLOT_MEMORY, memory.clone()));
            state.push((THE_SLOT_OFFSET, Value::Int(*place as i64)));
        }
        if self.is_null {
            state.push((THE_NULL, Value::Int(1)));
        }
        if !self.whole {
            state.push((THE_PART, Value::Int(1)));
        }
        crate::classes::object_with("struct", state)
    }

    /// The pointer at the place of the view.
    fn the_pointer(&self, line: u32) -> Result<i64, RuntimeFailure> {
        the_pointer_in(&self.cell, self.offset, line)
    }

    /// One character of an encoding at the place of the view.
    fn the_unit(&self, wide: bool, line: u32) -> Result<u32, RuntimeFailure> {
        let unit = buffer::read_number_from_cell(
            &self.cell,
            self.offset as i64,
            if wide {
                crate::dll::NativeType::UShort
            } else {
                crate::dll::NativeType::UChar
            },
            line,
        )?;
        Ok(unit.to_number().unwrap_or(0.0) as u32)
    }

    /// The text at the place of the view, up to the terminator and to
    /// `limit` characters.
    fn the_text(&self, wide: bool, limit: usize) -> String {
        let block = self.cell.borrow();
        let start = self.offset.min(block.len());
        the_text_of_the_bytes(&block[start..], wide, limit)
    }

    /// Write bytes at the place of the view.
    fn write(&self, bytes: &[u8], line: u32) -> Result<(), RuntimeFailure> {
        let mut block = self.cell.borrow_mut();
        let start = self.offset.min(block.len());
        let end = self.offset.saturating_add(bytes.len());
        if end > block.len() {
            return Err(fail(
                line,
                format!(
                    "the {} bytes do not fit in the memory of the structure",
                    bytes.len()
                ),
            ));
        }
        block[start..end].copy_from_slice(bytes);
        Ok(())
    }
}

/// The pointer at a place of a memory.
fn the_pointer_in(
    cell: &SharedCell<Vec<u8>>,
    place: usize,
    line: u32,
) -> Result<i64, RuntimeFailure> {
    match buffer::read_number_from_cell(
        cell,
        place as i64,
        the_number_of_a_pointer(THE_POINTER_SIZE),
        line,
    )? {
        Value::Int(address) => Ok(address),
        _ => Ok(0),
    }
}

/// The view of an instance, or `None` for a value of another class.
fn the_view_of(this: &Value, rt: &Runtime, line: u32) -> Result<Option<TheView>, RuntimeFailure> {
    let Value::Object(object) = this else {
        return Ok(None);
    };
    let state = {
        let object = object.borrow();
        if object.class != "struct" {
            return Ok(None);
        }
        (
            object.value_of(THE_MEMORY),
            object.value_of(THE_OFFSET).map_or(0, |value| value.to_number().unwrap_or(0.0) as i64),
            object.value_of(THE_TYPE).map_or(-1, |value| value.to_number().unwrap_or(-1.0) as i64),
            object.value_of(THE_SLOT_MEMORY),
            object.value_of(THE_SLOT_OFFSET),
            object.value_of(THE_NULL).is_some(),
            object.value_of(THE_PART).is_some(),
        )
    };
    let (Some(memory), offset, place, slot_memory, slot_offset, is_null, part) = state else {
        return Err(fail(line, "an instance of a Struct has no memory"));
    };
    let slot = slot_memory.map(|memory| {
        let place = slot_offset.map_or(0, |value| value.to_number().unwrap_or(0.0) as i64);
        (memory, place.max(0) as usize)
    });
    let cell = buffer::live_cell(&memory)
        .ok_or_else(|| fail(line, "the memory of an instance of a Struct is not a buffer"))?;
    let type_ = rt
        .the_struct_type_at(place)
        .ok_or_else(|| fail(line, "an instance of a Struct has no type"))?;
    if offset < 0 {
        return Err(fail(line, "an instance of a Struct begins before its memory"));
    }
    Ok(Some(TheView {
        memory,
        cell,
        offset: offset as usize,
        type_,
        bit_offset: 0,
        bits: 0,
        is_null,
        whole: !part,
        slot,
    }))
}

/// The view of a value that is an instance.
fn the_view(this: &Value, rt: &mut Runtime, line: u32) -> Result<TheView, RuntimeFailure> {
    match the_view_of(this, rt, line)? {
        Some(view) => Ok(view),
        None => Err(fail(line, "This value is not a Struct.")),
    }
}

/// The definition a name of a definition stands for: a variable of the
/// script holds it -- a static variable of a function when the definition
/// writes the function, `MyFunc(POINT)` of the page.
fn the_definition_of_a_variable(rt: &Runtime, of: &str, name: &str) -> Option<String> {
    let held = match (!of.is_empty(), rt.lookup_variable(name)) {
        // The static of a function that is not the one that runs, or that
        // runs around the call.
        (true, _) => rt.the_static_of_a_function(of, name),
        (false, Some(value)) => Some(value),
        (false, None) => None,
    };
    match held {
        Some(Value::Text(text)) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

impl Runtime<'_> {
    /// The place of a type in the table of the run: an instance keeps the
    /// place of its type, and its fields are read without the definition
    /// being read again.
    fn the_place_of_a_struct_type(&self, type_: &Rc<Type>) -> usize {
        let mut types = self.h_structs.borrow_mut();
        if let Some(place) = types.types.iter().position(|kept| kept == type_) {
            return place;
        }
        types.types.push(type_.clone());
        types.types.len() - 1
    }

    /// The type at a place of the table of the run.
    fn the_struct_type_at(&self, place: i64) -> Option<Rc<Type>> {
        if place < 0 {
            return None;
        }
        self.h_structs.borrow().types.get(place as usize).cloned()
    }

    /// The type a definition denotes, with the variables of the script read
    /// where the definition names one.
    pub(crate) fn the_type_of_a_struct(&self, definition: &str) -> Result<Rc<Type>, String> {
        let type_ = the_type_of(definition, THE_POINTER_SIZE, &mut |of, name| {
            the_definition_of_a_variable(self, of, name)
        })
        .map(Rc::new)?;
        let place = self.the_place_of_a_struct_type(&type_);
        Ok(self.h_structs.borrow().types[place].clone())
    }

    /// The place of the block a pointer of the structure memory names, when
    /// the script allocated one.
    fn the_block_at(&self, holder: &SharedCell<Vec<u8>>, place: usize) -> Option<usize> {
        self.h_structs.borrow().blocks.iter().position(|block| {
            SharedCell::ptr_eq(&block.holder, holder) && block.place == place
        })
    }

    /// The block a pointer of the structure memory names, when the script
    /// allocated one.
    fn the_block(&self, holder: &SharedCell<Vec<u8>>, place: usize) -> Option<Value> {
        let index = self.the_block_at(holder, place)?;
        Some(self.h_structs.borrow().blocks[index].memory.clone())
    }

    /// The capacity the script asked for at the place of a pointer.
    fn the_capacity_at(&self, holder: &SharedCell<Vec<u8>>, place: usize) -> Option<usize> {
        let index = self.the_block_at(holder, place)?;
        Some(self.h_structs.borrow().blocks[index].capacity)
    }
}

/// The memory a pointer names: a block the script allocated, a buffer whose
/// address the script asked for, the memory of a variable of the v1, or a
/// mirror of the machine.
fn the_memory_at(rt: &mut Runtime, address: i64, line: u32) -> Result<TheMemory, RuntimeFailure> {
    let mut owner = None;
    for block in &rt.h_structs.borrow().blocks {
        if let Some(cell) = buffer::live_cell(&block.memory) {
            let base = buffer::ptr_of_cell(&block.memory, &cell);
            let length = cell.borrow().len() as i64;
            if address >= base && address < base.saturating_add(length) {
                owner = Some((block.memory.clone(), cell, (address - base) as usize));
                break;
            }
        }
    }
    let (memory, cell, distance) = match owner {
        Some(found) => found,
        // The memory of a variable of the v1: `Struct("x,y",&pointMem)`.
        None if rt.the_variable_memory_at(address).is_some() => {
            let (found, distance) = rt.the_variable_buffer_at(address)
                .expect("the memory of the variable was just found");
            let cell = buffer::live_cell(&found).ok_or_else(|| {
                fail(line, "the memory a pointer of a Struct names is not a buffer")
            })?;
            (found, cell, distance)
        }
        None => {
            let memory = rt.the_buffer_at(address).or_else(|| {
                buffer::the_buffer_at(address, line).map(|(owner, _)| owner)
            });
            let Some(memory) = memory else {
                return Err(fail(
                    line,
                    format!(
                        "the pointer {address} names no memory of this script: give it memory with SetCapacity, or give the Struct a Buffer"
                    ),
                ));
            };
            let cell = buffer::live_cell(&memory).ok_or_else(|| {
                fail(line, "the memory a pointer of a Struct names is not a buffer")
            })?;
            let base = buffer::ptr_of_cell(&memory, &cell);
            let length = cell.borrow().len() as i64;
            if address < base || address >= base.saturating_add(length) {
                return Err(fail(
                    line,
                    format!("the pointer {address} names no memory of this script"),
                ));
            }
            (memory, cell, (address - base) as usize)
        }
    };
    let length = cell.borrow().len();
    Ok(TheMemory {
        memory,
        cell,
        distance,
        length: length.saturating_sub(distance),
    })
}

/// The pointer at an address.
fn the_pointer_at(rt: &mut Runtime, address: i64, line: u32) -> Result<i64, RuntimeFailure> {
    let memory = the_memory_at(rt, address, line)?;
    the_pointer_in(&memory.cell, memory.distance, line)
}

/// Give a pointer of the structure memory a block of `size` bytes.
///
/// The block is new when the pointer had less memory than that, and its
/// content is copied into the new one; the pointer does not change when the
/// memory was only reduced or kept, the way the page reads it.
fn set_capacity(
    rt: &mut Runtime,
    holder: SharedCell<Vec<u8>>,
    place: usize,
    size: usize,
    line: u32,
) -> Result<usize, RuntimeFailure> {
    let mut previous: Option<Value> = None;
    if let Some(index) = rt.the_block_at(&holder, place) {
        let mut state = rt.h_structs.borrow_mut();
        let held = buffer::live_cell(&state.blocks[index].memory)
            .map_or(0, |cell| cell.borrow().len());
        if size <= held {
            if size == 0 {
                state.blocks.remove(index);
                drop(state);
                buffer::write_number_to_cell(
                    &holder,
                    place as i64,
                    the_number_of_a_pointer(THE_POINTER_SIZE),
                    &Value::Int(0),
                    line,
                )?;
            } else {
                state.blocks[index].capacity = size;
            }
            return Ok(size);
        }
        previous = Some(state.blocks.remove(index).memory);
    }
    if size == 0 {
        buffer::write_number_to_cell(
            &holder,
            place as i64,
            the_number_of_a_pointer(THE_POINTER_SIZE),
            &Value::Int(0),
            line,
        )?;
        return Ok(0);
    }
    let bytes = buffer::try_a_block_of(size, 0, line)?;
    let memory = buffer::of_bytes(bytes);
    let Some(cell) = buffer::live_cell(&memory) else {
        return Err(fail(line, "the block of a pointer of a Struct is not a buffer"));
    };
    if let Some(old) = &previous
        && let Some(old_cell) = buffer::live_cell(old)
    {
        let from = old_cell.borrow();
        let count = from.len().min(size);
        cell.borrow_mut()[..count].copy_from_slice(&from[..count]);
    }
    let address = buffer::ptr_of_cell(&memory, &cell);
    buffer::write_number_to_cell(
        &holder,
        place as i64,
        the_number_of_a_pointer(THE_POINTER_SIZE),
        &Value::Int(address),
        line,
    )?;
    if size > 0 {
        rt.h_structs.borrow_mut().blocks.push(Block {
            holder,
            place,
            memory,
            capacity: size,
        });
    }
    Ok(size)
}

/// Make the memory a pointer holds at least `size` bytes, for an item that
/// lies past what it holds.
///
/// The memory is the block `SetCapacity` made for the pointer: it is made
/// bigger and its content is copied, so the pointer may change. A pointer
/// that is 0 gets a block of that size. A pointer that names memory made
/// elsewhere is refused: that memory is not the tree's to make bigger.
fn grow_the_pointer(
    rt: &mut Runtime,
    memory: &Value,
    place: usize,
    size: usize,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let holder = buffer::live_cell(memory)
        .ok_or_else(|| fail(line, "the memory that holds a pointer of a Struct is not a buffer"))?;
    let address = the_pointer_in(&holder, place, line)?;
    if address != 0 {
        let held = the_memory_at(rt, address, line)?.length;
        if held >= size {
            return Ok(());
        }
        if rt.the_block_at(&holder, place).is_none() {
            return Err(fail(
                line,
                format!(
                    "the item lies past the {held} bytes the pointer of a Struct names, and that memory was not made by SetCapacity"
                ),
            ));
        }
    }
    set_capacity(rt, holder, place, size, line).map(|_| ())
}

/// Write a text where a text pointer points: the memory is made for the
/// text and its terminator unless it is exactly that size already.
fn write_the_text_of_a_pointer(
    rt: &mut Runtime,
    view: &TheView,
    text: &str,
    wide: bool,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let bytes = the_bytes_of_a_text(text, wide, true);
    let needed = bytes.len();
    if rt.the_capacity_at(&view.cell, view.offset) != Some(needed) {
        set_capacity(rt, view.cell.clone(), view.offset, needed, line)?;
    }
    let Some(memory) = rt.the_block(&view.cell, view.offset) else {
        return Ok(());
    };
    let Some(cell) = buffer::live_cell(&memory) else {
        return Ok(());
    };
    let mut block = cell.borrow_mut();
    let count = needed.min(block.len());
    block[..count].copy_from_slice(&bytes[..count]);
    Ok(())
}

/// The view a pointer points at: the memory the pointer names, and an array
/// of the type it points at -- of as many items as the memory holds and one
/// at the very least when the definition gives no count.
///
/// The item is the type the pointer names, the way a field of it is: when
/// `MyStruct:="UInt[3]"`, `MyStruct *a` points at items of `UInt[3]`, so
/// `pt.a.1` is the first of them, and takes an array of three numbers.
fn the_pointed(view: &TheView, target: &Type, rt: &mut Runtime, line: u32) -> Result<TheView, RuntimeFailure> {
    let address = view.the_pointer(line)?;
    if address == 0 {
        // A pointer that is 0 reads as a view of its type over no memory:
        // `sizeof(pt.p)` answers before the pointer is given memory, and a
        // read or a write through the view is refused.
        let memory = buffer::of_bytes(Vec::new());
        let cell = buffer::live_cell(&memory)
            .ok_or_else(|| fail(line, "the memory of a Struct is not a buffer"))?;
        return Ok(TheView {
            memory,
            cell,
            offset: 0,
            type_: Rc::new(Type::Array(Box::new(target.clone()), 1)),
            bit_offset: 0,
            bits: 0,
            is_null: true,
            whole: true,
            slot: Some((view.memory.clone(), view.offset)),
        });
    }
    let memory = the_memory_at(rt, address, line)?;
    let width = target.size(THE_POINTER_SIZE).max(1);
    let count = (memory.length / width).max(1);
    Ok(TheView {
        memory: memory.memory,
        cell: memory.cell,
        offset: memory.distance,
        type_: Rc::new(Type::Array(Box::new(target.clone()), count)),
        bit_offset: 0,
        bits: 0,
        is_null: false,
        whole: true,
        slot: Some((view.memory.clone(), view.offset)),
    })
}

/// The view a key leads to: `None` when the view has no such key.
fn the_view_at(view: &TheView, key: Key<'_>, rt: &mut Runtime, line: u32) -> Result<Option<TheView>, RuntimeFailure> {
    match &*view.type_ {
        Type::Structure(layout) => Ok(match key {
            Key::Named(name) => layout.the_field(name).map(|field| view.the_field(field)),
            // An instance the script made bigger holds more items than the
            // one it was defined as: `pt[2].a` after `pt.SetCapacity(16)` on
            // `Struct("Uint a[2]")` -- "a structure object can be resized,
            // so you can even create array of a structure by increasing
            // allocated memory". The first item is the structure itself, a
            // field included; the ones behind it need the memory of a
            // whole instance.
            Key::Index(index) if index >= 1 && !view.is_null => {
                let size = view.type_.size(THE_POINTER_SIZE).max(1);
                let held = view.cell.borrow().len().saturating_sub(view.offset);
                let start = (index as usize - 1).saturating_mul(size);
                ((index == 1 || view.whole) && start.saturating_add(size) <= held)
                    .then(|| view.at(start, view.type_.clone()))
            }
            _ => None,
        }),
        Type::Array(element, count) => match key {
            Key::Index(index) => {
                // An instance the script made bigger holds more items
                // than its definition wrote. A field or an item holds what
                // its definition says: what lies past it is another field.
                let width = element.size(THE_POINTER_SIZE).max(1);
                let items = if view.whole && view.slot.is_none() {
                    let held = view.cell.borrow().len().saturating_sub(view.offset) / width;
                    (*count).max(held)
                } else {
                    *count
                };
                if index < 1 || index as usize > items {
                    return Err(fail(
                        line,
                        format!("the index {index} is outside the array of a Struct, which holds {items} items"),
                    ));
                }
                Ok(Some(view.at(
                    (index as usize - 1).saturating_mul(width),
                    Rc::new((**element).clone()),
                )))
            }
            // A structure in an array of one answers its fields directly:
            // `pt.p.x` reads the first `POINT` behind the pointer `p`.
            Key::Named(name) => Ok(match &**element {
                Type::Structure(inner) => inner.the_field(name).map(|field| view.the_field(field)),
                _ => None,
            }),
            _ => Ok(None),
        },
        Type::One(Kind::Pointer {
            target: Some(target),
            ..
        }) => match key {
            Key::Empty | Key::Other => Ok(None),
            _ => {
                let pointed = the_pointed(view, target, rt, line)?;
                the_view_at(&pointed, key, rt, line)
            }
        },
        Type::One(_) => Ok(None),
    }
}

/// Read the bits of a bit field.
fn read_the_bits(view: &TheView, number: crate::dll::NativeType, line: u32) -> Result<Value, RuntimeFailure> {
    let unit = buffer::read_number_from_cell(
        &view.cell,
        view.offset as i64,
        the_unsigned_of(number.width()),
        line,
    )?;
    let Value::Int(unit) = unit else {
        return Ok(Value::Int(0));
    };
    let bits = ((unit as u64) >> view.bit_offset) & the_mask(view.bits);
    if Kind::Number(number).is_signed() && bits >> (view.bits - 1) == 1 {
        return Ok(Value::Int((bits | !the_mask(view.bits)) as i64));
    }
    Ok(Value::Int(bits as i64))
}

/// Write the bits of a bit field.
fn write_the_bits(view: &TheView, value: &Value, line: u32) -> Result<(), RuntimeFailure> {
    let Type::One(Kind::Number(number)) = &*view.type_ else {
        return Err(fail(line, "a bit field of a Struct is a number"));
    };
    let number = *number;
    let whole = the_number(value, line)? as i64;
    let unit = buffer::read_number_from_cell(
        &view.cell,
        view.offset as i64,
        the_unsigned_of(number.width()),
        line,
    )?;
    let mask = the_mask(view.bits);
    let kept = match unit {
        Value::Int(unit) => (unit as u64) & !(mask << view.bit_offset),
        _ => 0,
    };
    let written = kept | (((whole as u64) & mask) << view.bit_offset);
    buffer::write_number_to_cell(
        &view.cell,
        view.offset as i64,
        the_unsigned_of(number.width()),
        &Value::Int(written as i64),
        line,
    )?;
    Ok(())
}

/// The value a view reads as: a number, a text, or the object of a view
/// that is a structure, an array or the target of a pointer.
fn the_value_of(view: &TheView, rt: &mut Runtime, line: u32) -> Result<Value, RuntimeFailure> {
    match &*view.type_ {
        Type::Structure(_) => Ok(view.the_object(rt)),
        Type::Array(element, _count) => match &**element {
            // Measured on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
            // an array of characters (e.g. `Char c[4]`, `TCHAR char[26]`) is a
            // Struct object view (`IsObject(s.c) == 1`, `s.c.1 == "D"`,
            // `s.c[1] == "D"`, `s.c[""] == s.GetAddress("c")`), not a plain String.
            Type::One(Kind::Char { .. }) => Ok(view.the_object(rt)),
            // What a text pointer points at reads as the text, however many
            // characters the memory holds.
            Type::One(Kind::Text { wide }) => {
                if view.is_null {
                    return Err(view.the_refusal_of_the_null(line));
                }
                Ok(Value::Text(view.the_text(*wide, usize::MAX).into()))
            }
            _ => Ok(view.the_object(rt)),
        },
        Type::One(_) if view.is_null => Err(view.the_refusal_of_the_null(line)),
        Type::One(kind) => match kind {
            Kind::Number(number) => {
                if view.bits > 0 {
                    read_the_bits(view, *number, line)
                } else {
                    buffer::read_number_from_cell(&view.cell, view.offset as i64, *number, line)
                }
            }
            Kind::Char { wide, .. } => Ok(Value::Text(
                the_char_of_a_unit(view.the_unit(*wide, line)?).into(),
            )),
            Kind::Text { wide } => Ok(Value::Text(view.the_text(*wide, usize::MAX).into())),
            Kind::Pointer { target: None, .. } => Ok(Value::Int(view.the_pointer(line)?)),
            Kind::Pointer {
                target: Some(target),
                ..
            } => {
                if view.is_null {
                    return Err(view.the_refusal_of_the_null(line));
                }
                let pointed = the_pointed(view, target, rt, line)?;
                the_value_of(&pointed, rt, line)
            }
        },
    }
}

/// Write the items of an object, a map or an array into the view: by name
/// into the fields of a structure, and by place into the items of an array.
fn assign_the_items(view: &TheView, value: &Value, rt: &mut Runtime, line: u32) -> Result<(), RuntimeFailure> {
    let pairs: Vec<(Value, Value)> = if let Some(pairs) = rt.the_own_pairs_of_an_object(value) {
        pairs
    } else if let Some(pairs) = crate::classes::map::the_pairs(value) {
        pairs
    } else if the_class_of(value).as_deref() == Some("array") {
        crate::classes::array::the_items(value)
            .into_iter()
            .enumerate()
            .map(|(index, item)| (Value::Int(index as i64 + 1), item))
            .collect()
    } else {
        // A value that cannot be walked is refused by the enumerator
        // itself: "Value not enumerable.".
        rt.the_pairs_of_a_value(value, line)?
    };
    for (key, item) in pairs {
        match the_view_at(view, the_key(&key), rt, line)? {
            Some(part) => assign(&part, &item, rt, line)?,
            None => {
                return Err(fail(
                    line,
                    format!("the Struct has no item {} to write", key.to_text()),
                ))
            }
        }
    }
    Ok(())
}

/// Write a value into a pointer: a number is the pointer, a text is written
/// where a text pointer points, a `Buffer` or a `Struct` gives its address,
/// and another object writes its items into the memory the pointer names.
fn assign_the_pointer(
    view: &TheView,
    target: Option<&Type>,
    value: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let write_the_pointer = |address: i64| {
        buffer::write_number_to_cell(
            &view.cell,
            view.offset as i64,
            the_number_of_a_pointer(THE_POINTER_SIZE),
            &Value::Int(address),
            line,
        )
        .map(|_| ())
    };
    match value {
        Value::Text(text) => {
            let text_pointer = match target {
                Some(Type::One(Kind::Text { wide })) => Some(*wide),
                _ => None,
            };
            match text_pointer {
                Some(wide) => write_the_text_of_a_pointer(rt, view, text.as_str(), wide, line),
                None => write_the_pointer(the_number(value, line)? as i64),
            }
        }
        Value::Int(address) => write_the_pointer(*address),
        Value::Float(_) => write_the_pointer(the_number(value, line)? as i64),
        Value::Object(_) => {
            if let Some(other) = the_view_of(value, rt, line)? {
                let address = other.the_address(rt);
                return write_the_pointer(address);
            }
            if buffer::live_cell(value).is_some() {
                let address = buffer::ptr_of(value, line)?;
                return write_the_pointer(address);
            }
            let target = target.ok_or_else(|| {
                fail(
                    line,
                    "a pointer of a Struct that names no type takes a number, and not an object",
                )
            })?;
            let pointed = the_pointed(view, target, rt, line)?;
            assign_the_items(&pointed, value, rt, line)
        }
        other => Err(fail(
            line,
            crate::runtime::expected_type(TypeName::Integer, other.type_name()),
        )),
    }
}

/// Write a value into a view.
fn assign(view: &TheView, value: &Value, rt: &mut Runtime, line: u32) -> Result<(), RuntimeFailure> {
    if view.is_null {
        return Err(view.the_refusal_of_the_null(line));
    }
    if view.bits > 0 {
        return write_the_bits(view, value, line);
    }
    match &*view.type_ {
        Type::One(Kind::Number(number)) => {
            let given = match value {
                Value::Int(whole) => Value::Int(*whole),
                other => Value::Float(the_number(other, line)?),
            };
            buffer::write_number_to_cell(&view.cell, view.offset as i64, *number, &given, line)
                .map(|_| ())
        }
        Type::One(Kind::Char { wide, .. }) => {
            let unit = match value {
                Value::Text(text) => the_unit_of_a_char(text.as_str(), *wide),
                other => the_number(other, line)? as i64 as u32,
            };
            if *wide {
                view.write(&u16::try_from(unit).unwrap_or(0).to_le_bytes(), line)
            } else {
                view.write(&[unit as u8], line)
            }
        }
        Type::One(Kind::Text { wide }) => match value {
            Value::Text(text) => view.write(&the_bytes_of_a_text(text.as_str(), *wide, true), line),
            other => Err(fail(
                line,
                crate::runtime::expected_type(TypeName::String, other.type_name()),
            )),
        },
        Type::One(Kind::Pointer { target, .. }) => {
            assign_the_pointer(view, target.as_deref(), value, rt, line)
        }
        Type::Array(element, count) => match (&**element, value) {
            // An array of characters holds a text and its terminator.
            (Type::One(Kind::Char { wide, .. }), Value::Text(text)) => {
                let bytes = the_bytes_of_a_text(text.as_str(), *wide, true);
                if bytes.len() > count.saturating_mul(usize::from(*wide) + 1) {
                    return Err(fail(
                        line,
                        format!(
                            "the text does not fit the {count} characters of the field of a Struct"
                        ),
                    ));
                }
                view.write(&bytes, line)
            }
            _ => assign_the_items(view, value, rt, line),
        },
        Type::Structure(_) => assign_the_items(view, value, rt, line),
    }
}

/// The part the first argument of a method names: a field by its name, an
/// item by its number, or the view itself when no argument is given.
fn the_part(view: &TheView, arguments: &[Value], rt: &mut Runtime, line: u32) -> Result<TheView, RuntimeFailure> {
    let Some(value) = arguments.first() else {
        return Ok(view.clone());
    };
    match the_key(value) {
        Key::Empty => Ok(view.clone()),
        key => match the_view_at(view, key, rt, line)? {
            Some(part) => Ok(part),
            None => Err(fail(
                line,
                format!("the Struct has no field named {}", value.to_text()),
            )),
        },
    }
}

/// The failure of a call of a method with a number of arguments the method
/// does not take.
fn the_arity(method: &str, count: usize, min: usize, max: usize, line: u32) -> Result<(), RuntimeFailure> {
    if count < min || count > max {
        let message = if count < min {
            "Too few parameters passed to function."
        } else {
            "Too many parameters passed to function."
        };
        return Err(crate::classes::the_arity_failure("struct", method, message, line));
    }
    Ok(())
}

/// The bytes of a size an argument of a method gives.
fn the_size_of_an_argument(value: &Value, line: u32) -> Result<usize, RuntimeFailure> {
    let size = the_number(value, line)?;
    if size < 0.0 || size > i32::MAX as f64 {
        return Err(fail(line, "the size of the memory of a Struct is a number of bytes"));
    }
    Ok(size as usize)
}

/// The name a method of the page spells.
fn is_a_method(method: &str) -> bool {
    matches!(
        method,
        "size" | "countof" | "encoding" | "getaddress" | "getcapacity" | "getpointer"
            | "ispointer" | "offset" | "setcapacity" | "clone" | "__enum" | "tostring"
    )
}

/// Make the memory of an instance another size: the content is copied, and
/// the instance holds the new memory from then on.
fn resize(this: &Value, view: &TheView, size: usize, line: u32) -> Result<SharedCell<Vec<u8>>, RuntimeFailure> {
    let bytes = buffer::try_a_block_of(size, 0, line)?;
    let memory = buffer::of_bytes(bytes);
    let cell = buffer::live_cell(&memory)
        .ok_or_else(|| fail(line, "the memory of a Struct is not a buffer"))?;
    let count = view.cell.borrow().len().min(size);
    cell.borrow_mut()[..count].copy_from_slice(&view.cell.borrow()[..count]);
    let Value::Object(object) = this else {
        return Err(fail(line, "the memory of an instance of a Struct cannot be made another size"));
    };
    object.borrow_mut().put(THE_MEMORY, memory);
    Ok(cell)
}

/// The pointer an argument of a method names: the memory that holds it and
/// the place of it in the memory.
///
/// With no argument it is the pointer the view is, or the one the view was
/// reached through. A name is a field, and the field has to be a pointer.
/// A number is an item of the array the view is -- behind a pointer the
/// same item the number reads, so `s.1.SetCapacity(2,8)` of `Struct("**UInt")`
/// gives memory to `s.1.2` -- and the item has to be a pointer. The one
/// exception is the first item behind a pointer when it is no pointer: it
/// has no memory of its own and names the memory the pointer holds, so
/// `int.1.SetCapacity(1,4)` of `Struct("*UInt")` and `pt.a.SetCapacity(1,100)`
/// of `MyStruct:="UInt[3]"` are read.
///
/// `grow` is the memory the item needs: an item past what the memory holds
/// is made room for -- in the instance the script holds, the way the page
/// reads `pt.SetCapacity(2,A_PtrSize)` on `Struct("*_POINT")`, "a structure
/// object can be resized, so you can even create array of a structure by
/// increasing allocated memory" -- and behind a pointer, in the block of the
/// pointer, the way `s.1.SetCapacity(2,8)` needs a second pointer where
/// `s.SetCapacity(1,8)` made room for one.
fn the_slot(
    rt: &mut Runtime,
    this: &Value,
    view: &TheView,
    arguments: &[Value],
    grow: Option<usize>,
    line: u32,
) -> Result<(SharedCell<Vec<u8>>, usize), RuntimeFailure> {
    let the_cell_of = |memory: &Value| {
        buffer::live_cell(memory)
            .ok_or_else(|| fail(line, "the memory a pointer of a Struct names is not a buffer"))
    };
    match arguments.first().map(the_key) {
        None | Some(Key::Empty) => {
            // The pointer the view was reached through, or the pointer the
            // view is.
            if let Some((memory, place)) = &view.slot {
                return Ok((the_cell_of(memory)?, *place));
            }
            if view.type_.is_a_pointer() {
                return Ok((view.cell.clone(), view.offset));
            }
            Err(fail(
                line,
                "the Struct is not a pointer: name the field that is",
            ))
        }
        Some(Key::Named(name)) => {
            let field = view.type_.the_field(name).ok_or_else(|| {
                fail(line, format!("the Struct has no field named {name}"))
            })?;
            if !field.type_.is_a_pointer() {
                return Err(fail(
                    line,
                    format!("the field {name} of the Struct is not a pointer"),
                ));
            }
            Ok((
                view.cell.clone(),
                view.offset.saturating_add(field.offset),
            ))
        }
        Some(Key::Index(index)) => {
            if index < 1 {
                return Err(fail(
                    line,
                    format!("the items of a Struct are numbered from 1, not {index}"),
                ));
            }
            let Type::Array(element, items) = &*view.type_ else {
                return Err(fail(
                    line,
                    "the Struct is not an array: its items are not numbered",
                ));
            };
            let item = index as usize;
            let width = element.size(THE_POINTER_SIZE);
            let place = (item - 1).saturating_mul(width);
            // The first item behind a pointer, when it is no pointer, is
            // the memory the pointer holds.
            if item == 1
                && !element.is_a_pointer()
                && let Some((memory, slot_place)) = &view.slot
            {
                return Ok((the_cell_of(memory)?, *slot_place));
            }
            if !element.is_a_pointer() {
                return Err(fail(
                    line,
                    format!("the item {index} of the Struct is not a pointer"),
                ));
            }
            let needed = place.saturating_add(width);
            let held = view.cell.borrow().len().saturating_sub(view.offset);
            if needed <= held {
                return Ok((view.cell.clone(), view.offset.saturating_add(place)));
            }
            // The item lies past what the memory holds: room is made for it.
            if let Some((memory, slot_place)) = &view.slot {
                grow_the_pointer(rt, memory, *slot_place, needed, line)?;
                let address = the_pointer_in(&the_cell_of(memory)?, *slot_place, line)?;
                let memory = the_memory_at(rt, address, line)?;
                return Ok((
                    memory.cell,
                    memory.distance.saturating_add(place),
                ));
            }
            if !is_a_root(this) {
                return Err(fail(
                    line,
                    format!(
                        "the item {index} is outside the array of a Struct, which holds {items} items"
                    ),
                ));
            }
            let cell = resize(
                this,
                view,
                grow.unwrap_or(0).max(needed).max(held),
                line,
            )?;
            Ok((cell, view.offset.saturating_add(place)))
        }
        Some(Key::Other) => Err(fail(
            line,
            "a method of a Struct names a field by its name or an item by its number",
        )),
    }
}

/// `Struct(Definition, StructMemory, InitObject)`: an instance over a memory.
pub(crate) fn make(rt: &mut Runtime, arguments: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let Some(Value::Text(definition)) = arguments.first() else {
        return Err(fail(line, "Struct needs a definition string"));
    };
    let type_ = rt
        .the_type_of_a_struct(definition.as_str())
        .map_err(|message| fail(line, message))?;
    let size = type_.size(THE_POINTER_SIZE);
    // The memory of the instance is its own when the script gives none;
    // the v1 writes an empty text for a parameter it leaves out.
    let own = || -> Result<(Value, usize), RuntimeFailure> {
        let bytes = buffer::try_a_block_of(size, 0, line)?;
        Ok((buffer::of_bytes(bytes), 0usize))
    };
    // The page writes the object of the initialization as the second
    // parameter as well: `Struct("UInt[10]",[9,8,7])`.
    let items = |value: &Value| {
        matches!(
            the_class_of(value).as_deref(),
            Some("array") | Some("map") | Some("object")
        )
    };
    let memory = match arguments.get(1) {
        None => own()?,
        Some(Value::Unset | Value::Skipped) => own()?,
        Some(Value::Text(text)) if text.is_empty() => own()?,
        Some(given) if items(given) => own()?,
        Some(Value::Object(_)) => {
            let given = &arguments[1];
            // The examples of the pages lay the fork's layouts over the
            // pointer `GetVar` answers. The tree answers a handle, and it
            // is not an address: the reason is given instead (the decision
            // D2 of the plan).
            if let Some(reason) = super::handles::the_reason_of_a_struct(given) {
                return Err(fail(line, reason));
            }
            if let Some(other) = the_view_of(given, rt, line)? {
                (other.memory, other.offset)
            } else if buffer::live_cell(given).is_some() {
                (given.clone(), 0)
            } else {
                return Err(fail(
                    line,
                    "the memory of a Struct is a Buffer, an address or another Struct",
                ));
            }
        }
        Some(given) => {
            let address = the_number(given, line)? as i64;
            if address == 0 && rt.dialect().is_the_v1() {
                own()?
            } else {
                let memory = the_memory_at(rt, address, line)?;
                (memory.memory, memory.distance)
            }
        }
    };
    let (memory, offset) = memory;
    let cell = buffer::live_cell(&memory)
        .ok_or_else(|| fail(line, "the memory of a Struct is not a buffer"))?;
    let held = cell.borrow().len().saturating_sub(offset);
    if size > held {
        return Err(fail(
            line,
            format!(
                "the memory given to the Struct holds {held} bytes where the structure begins, and the structure needs {size}",
            ),
        ));
    }
    let view = TheView {
        memory,
        cell,
        offset,
        type_,
        bit_offset: 0,
        bits: 0,
        is_null: false,
        whole: true,
        slot: None,
    };
    let init = match (arguments.get(1), arguments.get(2)) {
        (Some(first), None | Some(Value::Unset) | Some(Value::Skipped)) if items(first) => {
            Some(first)
        }
        (Some(_), Some(second)) => Some(second),
        _ => None,
    };
    if let Some(init) = init
        && !matches!(init, Value::Text(text) if text.is_empty())
    {
        assign(&view, init, rt, line)?;
    }
    let object = view.the_object(rt);
    if let Value::Object(cell) = &object {
        cell.borrow_mut().put(THE_ROOT, Value::Int(1));
    }
    Ok(object)
}

/// `sizeof(Definition, offset)`, or `sizeof(Struct)`: the padded size.
pub(crate) fn the_size_of(rt: &mut Runtime, values: &[Value], line: u32) -> Result<Value, RuntimeFailure> {
    let offset = match values.get(1) {
        None => 0,
        Some(Value::Text(text)) if text.is_empty() => 0,
        Some(value) => {
            let offset = the_number(value, line)?;
            if offset < 0.0 {
                return Err(fail(line, "the offset of sizeof may not be negative"));
            }
            offset as usize
        }
    };
    let size = match values.first() {
        Some(Value::Text(definition)) => {
            the_size_at(definition.as_str(), THE_POINTER_SIZE, offset, &mut |of, name| {
                the_definition_of_a_variable(rt, of, name)
            })
            .map_err(|message| fail(line, message))?
        }
        // The size of an instance is the size of its structure and the
        // offset that is given to it: the fork answers `mStructSize` plus
        // the offset (`script_object_bif.cpp:185`). A pointer view (`view.slot.is_some()`)
        // reports `THE_POINTER_SIZE` (measured on live `h-v1` and `h-v2`:
        // `sizeof(Int *p) == 8`, `sizeof(UInt[3] *a) == 8`).
        Some(object @ Value::Object(_)) => {
            let view = the_view(object, rt, line)?;
            let base = if view.slot.is_some() {
                THE_POINTER_SIZE
            } else {
                view.type_.size(THE_POINTER_SIZE)
            };
            base.saturating_add(offset)
        }
        _ => return Err(fail(line, "sizeof needs a Struct or a definition string")),
    };
    Ok(Value::Int(size as i64))
}

/// A field of an instance is read, or an item of an array of the definition
/// by its number.
pub(crate) fn property(
    name: &str,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    let key = the_key_of_a_name(name);
    Some((|| {
        let view = the_view(this, rt, line)?;
        // The page writes `pt.Size()` as a method; the first chunk of the
        // `Struct` answered the size to `pt.Size` as well, and a structure
        // that has a field of that name answers the field.
        if let Key::Named(word) = key
            && word.eq_ignore_ascii_case("size")
            && view.type_.the_field(word).is_none()
        {
            return Ok(Value::Int(view.type_.size(THE_POINTER_SIZE) as i64));
        }
        match the_view_at(&view, key, rt, line)? {
            Some(part) => the_value_of(&part, rt, line),
            None => match the_reserved_property(name, &view, rt) {
                Some(value) => Ok(value),
                None => Err(rt.no_property(this, name, line)),
            },
        }
    })())
}

/// The properties that every object carries, and that the page of the v1-H
/// says cannot be read with the point syntax: "Base and __Class are
/// properties and cannot be accessed using dot (.) syntax, use
/// MyStruct["base"] instead!".
///
/// The fork falls back to the main object of the structure
/// (`script_struct.cpp:1145`), and **the answer of the base was not measured
/// on a binary**: the tree answers it with the empty text, the way the fork
/// leaves the answer empty when the object has no base
/// (`script_object.cpp:586`).
///
/// **The class is measured on the binaries of the two forks**: the `__Class`
/// of an instance is "Struct" in the v2-H and the empty text in the v1-H,
/// which gives no class to an object. The pointer is the address of the
/// structure, the way the empty key answers it, and both forks answer a
/// number there.
fn the_reserved_property(name: &str, view: &TheView, rt: &mut Runtime) -> Option<Value> {
    if name.eq_ignore_ascii_case("base") {
        Some(Value::Text("".into()))
    } else if name.eq_ignore_ascii_case("__class") {
        Some(Value::Text(if rt.dialect().is_the_v1() {
            "".into()
        } else {
            "Struct".into()
        }))
    } else if name.eq_ignore_ascii_case("ptr") {
        Some(Value::Int(view.the_address(rt)))
    } else {
        None
    }
}

/// A field of an instance is written.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some(set_the_keys(
        this,
        &[Value::Text(name.to_string().into())],
        value,
        rt,
        line,
    ))
}

/// The value of an access by its keys: the first names a field or an item
/// of the instance, and every one after it goes into what that is.
///
/// The empty key asks for addresses: when the keys after the first are all
/// empty, one is the address of what the first key names, and every one
/// after it is the pointer at the address before -- `pt.y[""]` is the
/// address of `y`, and `s.str["",""]` the pointer the field holds.
pub(crate) fn the_keys(
    this: &Value,
    keys: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let view = the_view(this, rt, line)?;
    let Some((first, rest)) = keys.split_first() else {
        return Err(rt.no_property(this, "", line));
    };
    // The empty key alone is the instance itself: `MyStruct["",""]` reads
    // the pointer at the address of the structure.
    let first_key = the_key(first);
    let mut current = match first_key {
        Key::Empty => view.clone(),
        key => match the_view_at(&view, key, rt, line)? {
            Some(part) => part,
            None => match the_reserved_property(&first.to_text(), &view, rt) {
                Some(value) => return Ok(value),
                None => return Err(rt.no_property(this, &first.to_text(), line)),
            },
        },
    };
    if (!rest.is_empty() || matches!(first_key, Key::Empty))
        && rest.iter().all(|key| matches!(the_key(key), Key::Empty))
    {
        let mut address = current.the_address(rt);
        // A named key is followed by one empty key less than it has: the
        // first is the address of the field, the others the pointers.
        let derefs = if matches!(first_key, Key::Empty) {
            rest.len()
        } else {
            rest.len() - 1
        };
        for _ in 0..derefs {
            address = the_pointer_at(rt, address, line)?;
        }
        return Ok(Value::Int(address));
    }
    for key in rest {
        current = match the_view_at(&current, the_key(key), rt, line)? {
            Some(part) => part,
            None => return Err(rt.no_property(this, &key.to_text(), line)),
        };
    }
    the_value_of(&current, rt, line)
}

/// Write a value through an access by its keys.
pub(crate) fn set_the_keys(
    this: &Value,
    keys: &[Value],
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<(), RuntimeFailure> {
    let view = the_view(this, rt, line)?;
    let Some((first, rest)) = keys.split_first() else {
        return Err(rt.no_property(this, "", line));
    };
    let mut current = match the_view_at(&view, the_key(first), rt, line)? {
        Some(part) => part,
        None => return Err(rt.no_property(this, &first.to_text(), line)),
    };
    for key in rest {
        if let Key::Empty = the_key(key) {
            // The empty key is the address of the field, and the value goes
            // where that address is: into the pointer itself.
            continue;
        }
        current = match the_view_at(&current, the_key(key), rt, line)? {
            Some(part) => part,
            None => return Err(rt.no_property(this, &key.to_text(), line)),
        };
    }
    assign(&current, &value, rt, line)
}

/// The keys of an access that begins with the point: the name of the field
/// and the keys in the brackets after it.
fn the_keys_of_a_name(name: &str, params: &[Value]) -> Vec<Value> {
    let mut keys = Vec::with_capacity(params.len() + 1);
    keys.push(Value::Text(name.to_string().into()));
    keys.extend(params.iter().cloned());
    keys
}

/// A field of an instance that is read with the keys in the brackets after
/// it: `pt.y[""]`, `s.str["",""]` and `string.char[2]`.
pub(crate) fn property_with_params(
    name: &str,
    params: &[Value],
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some(the_keys(this, &the_keys_of_a_name(name, params), rt, line))
}

/// A field of an instance that is written with the keys in the brackets
/// after it: `string.char[2] := "A"`.
pub(crate) fn set_property_with_params(
    name: &str,
    params: &[Value],
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some(set_the_keys(
        this,
        &the_keys_of_a_name(name, params),
        value,
        rt,
        line,
    ))
}

/// The method a call names, on a field of an instance reached with the
/// point: `str.name.GetCapacity()` asks the field, and not the text the
/// field reads as.
///
/// `None` when the value is not an instance.
pub(crate) fn call_on(
    this: &Value,
    field: &str,
    method: &str,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some((|| {
        let view = the_view(this, rt, line)?;
        let part = match the_view_at(&view, the_key_of_a_name(field), rt, line)? {
            Some(part) => part,
            None => return Err(rt.no_property(this, field, line)),
        };
        let object = part.the_object(rt);
        match call(method, &object, arguments, rt, line) {
            Some(result) => result,
            None => Err(rt.no_method(this, method, line)),
        }
    })())
}

/// An item of an instance is read: an element of an array by its number, or
/// the address of the view by the empty key.
pub(crate) fn item(
    _class: &str,
    key: &Value,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some((|| {
        let view = the_view(this, rt, line)?;
        match the_key(key) {
            Key::Empty => Ok(Value::Int(view.the_address(rt))),
            key => match the_view_at(&view, key, rt, line)? {
                Some(part) => the_value_of(&part, rt, line),
                None => {
                    let name = the_text_of_a_key(key);
                    match the_reserved_property(&name, &view, rt) {
                        Some(value) => Ok(value),
                        None => Err(fail(line, format!("the Struct has no item {name}"))),
                    }
                }
            },
        }
    })())
}

/// An item of an instance is written: `pt[]:={x:10,y:20}` writes the
/// fields, and `u[3]:=1` one item.
pub(crate) fn set_item(
    _class: &str,
    key: &Value,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if !is_an_instance(this) {
        return None;
    }
    Some((|| {
        let view = the_view(this, rt, line)?;
        match the_key(key) {
            Key::Empty => assign(&view, &value, rt, line),
            key => match the_view_at(&view, key, rt, line)? {
                Some(part) => assign(&part, &value, rt, line),
                None => Err(fail(
                    line,
                    format!("the Struct has no item {}", the_text_of_a_key(key)),
                )),
            },
        }
    })())
}

/// The pairs the `__Enum` of an instance gives: the name of a field and its
/// value, or the place of an item and its value, in the order of the
/// definition. The dump of an object (`ObjDump`) reads a structure through
/// them as well.
pub(crate) fn the_pairs(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<Vec<(Value, Value)>, RuntimeFailure> {
    let view = the_view(this, rt, line)?;
    the_pairs_of_the_view(&view, rt, line)
}

/// The pairs of an instance behind a view.
fn the_pairs_of_the_view(
    view: &TheView,
    rt: &mut Runtime,
    line: u32,
) -> Result<Vec<(Value, Value)>, RuntimeFailure> {
    Ok(match &*view.type_ {
        Type::Structure(layout) => {
            let mut pairs = Vec::with_capacity(layout.fields.len());
            for field in &layout.fields {
                pairs.push((
                    Value::Text(field.name.clone().into()),
                    the_value_of(&view.the_field(field), rt, line)?,
                ));
            }
            pairs
        }
        Type::Array(element, items) => {
            let width = element.size(THE_POINTER_SIZE);
            let mut pairs = Vec::with_capacity(*items);
            for index in 0..*items {
                let part = view.at(index.saturating_mul(width), Rc::new((**element).clone()));
                pairs.push((Value::Int(index as i64 + 1), the_value_of(&part, rt, line)?));
            }
            pairs
        }
        Type::One(_) => Vec::new(),
    })
}

/// The methods of the page: `Clone`, `CountOf`, `Encoding`, `GetAddress`,
/// `GetCapacity`, `GetPointer`, `IsPointer`, `Offset`, `SetCapacity` and
/// `Size`, and the enumeration.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let method = method.to_lowercase();
    if !is_an_instance(this) || !is_a_method(&method) {
        return None;
    }
    Some((|| {
        let mut view = the_view(this, rt, line)?;
        // The method is called on a pointer field reached with the point,
        // `s.1.SetCapacity(2,8)`: an item number asks for what the pointer
        // points at, the way the same number reads it. With no number the
        // method asks the field itself, its pointer and its capacity.
        if let Some(value) = arguments.first()
            && matches!(the_key(value), Key::Index(_))
            && let Type::One(Kind::Pointer {
                target: Some(target),
                ..
            }) = &*view.type_
        {
            let target = target.clone();
            view = the_pointed(&view, &target, rt, line)?;
        }
        let count = arguments.len();
        match method.as_str() {
            "size" => {
                the_arity("Size", count, 0, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                // Measured on live AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
                // `s.Size(field)` returns the element size for arrays (`Int[4]` -> 4,
                // `Char[10]` -> 1, `WChar[5]` -> 2, `MyStruct[2]` -> 8) and the pointee
                // size for typed non-text pointers (`Int *p` -> 4, `POINT *p` -> 8),
                // while `LPTSTR`/`Ptr` remain pointer-sized (8) and `sizeof(...)`
                // returns the full field/array byte size.
                let size = if count == 1 {
                    match &*part.type_ {
                        Type::Array(element, _) => element.size(THE_POINTER_SIZE),
                        Type::One(Kind::Pointer {
                            target: Some(target),
                            ..
                        }) if !matches!(**target, Type::One(Kind::Text { .. })) => {
                            target.size(THE_POINTER_SIZE)
                        }
                        _ => part.type_.size(THE_POINTER_SIZE),
                    }
                } else if view.slot.is_some() {
                    THE_POINTER_SIZE
                } else {
                    part.type_.size(THE_POINTER_SIZE)
                };
                Ok(Value::Int(size as i64))
            }
            // The size of the array of the definition, and 0 when there is
            // none: `SetCapacity` does not change it.
            "countof" => {
                the_arity("CountOf", count, 0, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                Ok(Value::Int(match &*part.type_ {
                    Type::Array(_, items) => *items as i64,
                    _ => 0,
                }))
            }
            "encoding" => {
                the_arity("Encoding", count, 0, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                Ok(Value::Int(part.type_.the_encoding()))
            }
            "offset" => {
                the_arity("Offset", count, 1, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                Ok(Value::Int(part.offset.saturating_sub(view.offset) as i64))
            }
            "getaddress" => {
                the_arity("GetAddress", count, 0, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                Ok(Value::Int(part.the_address(rt)))
            }
            "ispointer" => {
                the_arity("IsPointer", count, 0, 1, line)?;
                let part = the_part(&view, arguments, rt, line)?;
                // Measured live on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
                // `IsPointer` is `1` for explicit `*` typed pointers (`UInt *q`, `Int *r`,
                // `Char *e`, `WChar *f`), and `0` for integer typedefs (`Ptr`, `HANDLE`,
                // `LPARAM`) and text pointer typedefs (`LPTSTR`, `LPCTSTR`, `PSTR`).
                let is_text_ptr = matches!(
                    &*part.type_,
                    Type::One(Kind::Pointer {
                        target: Some(target),
                        ..
                    }) if matches!(**target, Type::One(Kind::Text { .. }))
                );
                let is_typed_ptr = !is_text_ptr
                    && (matches!(
                        &*part.type_,
                        Type::One(Kind::Pointer { target: Some(_), .. })
                    ) || matches!(
                        &*part.type_,
                        Type::Array(element, 1)
                            if matches!(&**element, Type::One(Kind::Pointer { target: Some(_), .. }))
                    ));
                Ok(Value::Int(i64::from(
                    is_typed_ptr || (!is_text_ptr && part.slot.is_some()),
                )))
            }
            "getcapacity" => {
                the_arity("GetCapacity", count, 0, 1, line)?;
                // Measured live on AHK_H v1.1.37.02-H (`h-v1`) and v2.0-beta.1 (`h-v2`):
                // `s.GetCapacity()` returns `0` on non-pointer structs, and
                // `s.GetCapacity(field)` returns the capacity stored at that field.
                if (count == 0 || matches!(the_key(&arguments[0]), Key::Empty))
                    && view.slot.is_none()
                    && !view.type_.is_a_pointer()
                {
                    return Ok(Value::Int(0));
                }
                if count == 1
                    && let Key::Named(name) = the_key(&arguments[0])
                    && let Some(field) = view.type_.the_field(name)
                    && !field.type_.is_a_pointer()
                {
                    let place = view.offset.saturating_add(field.offset);
                    return Ok(Value::Int(
                        rt.the_capacity_at(&view.cell, place).unwrap_or(0) as i64,
                    ));
                }
                let (holder, place) = the_slot(rt, this, &view, arguments, None, line)?;
                Ok(Value::Int(
                    rt.the_capacity_at(&holder, place).unwrap_or(0) as i64,
                ))
            }
            "getpointer" => {
                the_arity("GetPointer", count, 0, 1, line)?;
                // With no field, the page answers "pointer of first item in
                // the structure": the first field, when it is a pointer.
                let arguments = if count == 0
                    && let Type::Structure(layout) = &*view.type_
                    && let Some(first) = layout.fields.first()
                {
                    & [Value::Text(first.name.clone().into())][..]
                } else {
                    arguments
                };
                let (holder, place) = the_slot(rt, this, &view, arguments, None, line)?;
                match buffer::read_number_from_cell(
                    &holder,
                    place as i64,
                    the_number_of_a_pointer(THE_POINTER_SIZE),
                    line,
                )? {
                    Value::Int(address) => Ok(Value::Int(address)),
                    _ => Ok(Value::Int(0)),
                }
            }
            "setcapacity" => {
                the_arity("SetCapacity", count, 1, 2, line)?;
                let size = the_size_of_an_argument(&arguments[count - 1], line)?;
                // A structure with only the size gives memory to itself: the
                // page reads it as a way to make an array of the structure.
                if count == 1
                    && matches!(&*view.type_, Type::Structure(_))
                    && view.slot.is_none()
                {
                    resize(this, &view, size, line)?;
                    return Ok(Value::Int(size as i64));
                }
                if count == 2
                    && let Key::Named(name) = the_key(&arguments[0])
                    && let Some(field) = view.type_.the_field(name)
                    && !field.type_.is_a_pointer()
                {
                    let place = view.offset.saturating_add(field.offset);
                    return Ok(Value::Int(
                        set_capacity(rt, view.cell.clone(), place, size, line)? as i64,
                    ));
                }
                let (holder, place) =
                    the_slot(rt, this, &view, &arguments[..count - 1], Some(size), line)?;
                Ok(Value::Int(
                    set_capacity(rt, holder, place, size, line)? as i64,
                ))
            }
            "clone" => {
                the_arity("Clone", count, 0, 0, line)?;
                // A new structure of the same type, over a copy of the memory.
                let slice = {
                    let borrowed = view.cell.borrow();
                    let start = view.offset.min(borrowed.len());
                    borrowed[start..].to_vec()
                };
                let memory = buffer::of_bytes(slice);
                let cell = buffer::live_cell(&memory)
                    .ok_or_else(|| fail(line, "the memory of a Struct is not a buffer"))?;
                let cloned = TheView {
                    memory,
                    cell,
                    offset: 0,
                    type_: view.type_.clone(),
                    bit_offset: 0,
                    bits: 0,
                    is_null: false,
                    whole: true,
                    slot: None,
                }
                .the_object(rt);
                if let Value::Object(object) = &cloned {
                    object.borrow_mut().put(THE_ROOT, Value::Int(1));
                }
                Ok(cloned)
            }
            "__enum" => {
                // The enumeration gives the name of a field and its value,
                // or the place of an item and its value, in the order of
                // the definition.
                let pairs = the_pairs_of_the_view(&view, rt, line)?;
                Ok(crate::classes::enumerator::make(
                    pairs,
                    crate::classes::enumerator::Alone::TheKey,
                ))
            }
            // v2 asks an object for `ToString` where a text is wanted: the
            // strings of the `Struct` answer their text.
            "tostring" if view.is_null => Err(view.the_refusal_of_the_null(line)),
            "tostring" => match &*view.type_ {
                Type::Array(element, _) if matches!(&**element, Type::One(Kind::Text { .. })) => {
                    let Type::One(Kind::Text { wide }) = &**element else {
                        unreachable!("the array was matched above")
                    };
                    Ok(Value::Text(view.the_text(*wide, usize::MAX).into()))
                }
                Type::Array(element, count) if matches!(&**element, Type::One(Kind::Char { .. })) => {
                    let Type::One(Kind::Char { wide, .. }) = &**element else {
                        unreachable!("the array was matched above")
                    };
                    Ok(Value::Text(view.the_text(*wide, *count).into()))
                }
                Type::One(Kind::Char { wide, .. }) => {
                    Ok(Value::Text(view.the_text(*wide, 1).into()))
                }
                Type::One(Kind::Text { wide }) => Ok(Value::Text(view.the_text(*wide, usize::MAX).into())),
                _ => Err(rt.no_method(this, "ToString", line)),
            },
            _ => Err(rt.no_method(this, &method, line)),
        }
    })())
}
