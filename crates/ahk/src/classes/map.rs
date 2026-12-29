//! The `Map` class.
//!
//! A map is a table of keys and values. The key may be any value, and
//! the order of the entries is the order of the v2: the integer keys
//! first, then the keys that are objects, then the texts, and each group
//! in its own order.
//!
//! Measured on the binary of v2.0.33: the map of the keys "delta",
//! "alpha", "charlie" and "bravo" enumerates them as alpha, bravo,
//! charlie, delta, and the map of the keys "text", 42 and 7 enumerates
//! them as 7, 42, "text".

use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::classes::enumerator;
use crate::runtime::{Object, Runtime, RuntimeError, RuntimeFailure, SharedCell, Value, put};

#[cfg(feature = "std")]
type KeyMap<K> = std::collections::HashMap<K, usize, crate::fast_hash::FastHasherBuilder>;
#[cfg(not(feature = "std"))]
type KeyMap<K> = alloc::collections::BTreeMap<K, usize>;

/// Lowercase only ASCII uppercase letters, borrowing `s` when none are present.
#[inline]
fn ascii_lower_borrowed(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(s.to_ascii_lowercase())
    } else {
        Cow::Borrowed(s)
    }
}

/// The key the state of a map lives under.
///
/// The name is not one a script can write: the name of a property in a
/// script is always an identifier, and this one is not. It is not a
/// property of the map either, so it stays out of the answers about the
/// properties.
pub(crate) const STATE: &str = "map state";

/// The properties a map owns.
const PROPERTIES: [&str; 4] = ["count", "capacity", "casesense", "__item"];

/// The methods a map has: the ones of the class, and the ones every
/// object has.
const METHODS: [&str; 17] = [
    "set",
    "get",
    "has",
    "delete",
    "clear",
    "clone",
    "__new",
    "__enum",
    "ownprops",
    "hasownprop",
    "defineprop",
    "deleteprop",
    "getownpropdesc",
    "hasprop",
    "hasmethod",
    "getmethod",
    "hasbase",
];

/// The names a map answers: its properties and its methods.
pub(crate) fn names() -> Vec<&'static str> {
    PROPERTIES.iter().chain(METHODS.iter()).copied().collect()
}

/// How the keys of a map are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaseSense {
    /// The letters are different from their lowercase: the default.
    On,
    /// The letters are the same, whatever their case.
    Off,
    /// The letters are the same, by the rules of the locale.
    Locale,
}

/// Backing O(1) indexed storage for a `Map`.
///
/// The entries are kept where they were put in, and the order of the v2 is
/// kept beside them: `order` holds the places of the entries, in the order
/// of the v2. The indexes answer the place of a key in O(1), and the order
/// answers the place of a key in the order of the v2.
#[derive(Debug, Clone)]
pub struct MapData {
    entries: Vec<Option<(Value, Value)>>,
    /// The places of the entries, in the order of the v2.
    order: Vec<usize>,
    /// Whether `order` has pending unsorted inserts or tombstones.
    order_dirty: bool,
    live_count: usize,
    int_index: KeyMap<i64>,
    text_index: KeyMap<crate::runtime::Text>,
    obj_index: KeyMap<usize>,
    sense: CaseSense,
    capacity: i64,
    /// Whether the entries keep the order they were put in, and not the
    /// order of the v2: the `UMap` of the AHK_H.
    unsorted: bool,
}

impl PartialEq for MapData {
    fn eq(&self, other: &Self) -> bool {
        if self.live_count != other.live_count
            || self.sense != other.sense
            || self.capacity != other.capacity
            || self.unsorted != other.unsorted
        {
            return false;
        }
        let mut left = self.clone();
        left.ensure_sorted();
        let mut right = other.clone();
        right.ensure_sorted();
        left.order.len() == right.order.len()
            && left
                .order
                .iter()
                .zip(right.order.iter())
                .all(|(a, b)| left.entries[*a] == right.entries[*b])
    }
}

impl MapData {
    fn new(sense: CaseSense, capacity: i64) -> Self {
        Self {
            entries: Vec::new(),
            order: Vec::new(),
            order_dirty: false,
            live_count: 0,
            int_index: KeyMap::default(),
            text_index: KeyMap::default(),
            obj_index: KeyMap::default(),
            sense,
            capacity,
            unsorted: false,
        }
    }

    /// A map that keeps its entries in the order they are put in: the
    /// `UMap` of the AHK_H.
    fn unsorted_new(sense: CaseSense, capacity: i64) -> Self {
        Self {
            unsorted: true,
            ..Self::new(sense, capacity)
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.live_count
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.live_count == 0
    }

    #[inline]
    pub(crate) fn get_int(&self, key: i64) -> Option<Value> {
        let slot = *self.int_index.get(&key)?;
        self.entries[slot].as_ref().map(|(_, v)| v.clone())
    }

    #[inline]
    pub(crate) fn get_value(&self, key: &Value) -> Option<Value> {
        self.get(key)
    }

    #[inline]
    pub(crate) fn set_int(&mut self, key: i64, value: Value) {
        #[cfg(feature = "std")]
        {
            use std::collections::hash_map::Entry;
            match self.int_index.entry(key) {
                Entry::Occupied(occ) => {
                    let slot = *occ.get();
                    if let Some(entry) = self.entries[slot].as_mut() {
                        entry.1 = value;
                        return;
                    }
                }
                Entry::Vacant(vac) => {
                    let slot = self.entries.len();
                    vac.insert(slot);
                    self.entries.push(Some((Value::Int(key), value)));
                    self.order.push(slot);
                    if !self.unsorted {
                        self.order_dirty = true;
                    }
                    self.live_count += 1;
                    let count = self.live_count as i64;
                    if count > self.capacity {
                        self.capacity = count;
                    }
                    return;
                }
            }
        }
        self.set(&Value::Int(key), value);
    }

    #[inline]
    pub(crate) fn set_value(&mut self, key: &Value, value: Value) {
        self.set(key, value);
    }

    fn lookup_slot(&self, key: &Value) -> Option<usize> {
        // The v2 does not keep the exact type of the key: a key that is
        // not an object and not an integer is a text.
        match key {
            Value::Int(n) => self.int_index.get(n).copied(),
            Value::Object(obj) => self.obj_index.get(&obj.identity()).copied(),
            Value::Text(s) => match self.sense {
                CaseSense::On => self.text_index.get(s.as_str()).copied(),
                CaseSense::Off => {
                    let norm = ascii_lower_borrowed(s.as_str());
                    self.text_index.get(&*norm).copied()
                }
                CaseSense::Locale => self.text_index.get(s.to_lowercase().as_str()).copied(),
            },
            other => {
                let s = other.to_text();
                match self.sense {
                    CaseSense::On => self.text_index.get(s.as_str()).copied(),
                    CaseSense::Off => {
                        let norm = ascii_lower_borrowed(s.as_str());
                        self.text_index.get(&*norm).copied()
                    }
                    CaseSense::Locale => self.text_index.get(s.to_lowercase().as_str()).copied(),
                }
            }
        }
    }

    fn ensure_sorted(&mut self) {
        if !self.order_dirty {
            return;
        }
        let entries = &self.entries;
        self.order
            .retain(|slot| matches!(entries.get(*slot), Some(Some(_))));
        if !self.unsorted {
            let sense = self.sense;
            self.order
                .sort_unstable_by(|a, b| match (entries[*a].as_ref(), entries[*b].as_ref()) {
                    (Some((left, _)), Some((right, _))) => the_order_of(left, right, sense),
                    _ => Ordering::Equal,
                });
        }
        self.order_dirty = false;
    }

    fn get(&self, key: &Value) -> Option<Value> {
        let slot = self.lookup_slot(key)?;
        self.entries[slot].as_ref().map(|(_, v)| v.clone())
    }

    fn set(&mut self, key: &Value, value: Value) {
        // The v2 does not keep the exact type of the key: a key that is
        // not an object and not an integer becomes a text, and it is the
        // text that the map keeps and that the enumeration hands out.
        //
        // Measured on the binary of v2.0.33: the key of `m[1.5] := "x"` is
        // the text "1.5" when the map is enumerated, and not the float.
        if let Some(slot) = self.lookup_slot(key)
            && let Some(entry) = self.entries[slot].as_mut()
        {
            entry.1 = value;
            return;
        }
        let key = match key {
            Value::Int(n) => Value::Int(*n),
            Value::Object(obj) => Value::Object(obj.clone()),
            Value::Text(s) => Value::Text(s.clone()),
            other => Value::Text(other.to_text().into()),
        };
        let slot = self.entries.len();
        match &key {
            Value::Int(n) => {
                self.int_index.insert(*n, slot);
            }
            Value::Object(obj) => {
                self.obj_index.insert(obj.identity(), slot);
            }
            Value::Text(s) => {
                let norm = match self.sense {
                    CaseSense::On => s.clone(),
                    CaseSense::Off => match ascii_lower_borrowed(s.as_str()) {
                        Cow::Borrowed(_) => s.clone(),
                        Cow::Owned(lowered) => crate::runtime::Text::from(lowered),
                    },
                    CaseSense::Locale => s.to_lowercase().into(),
                };
                self.text_index.insert(norm, slot);
            }
            _ => {}
        }
        self.entries.push(Some((key, value)));
        // The place of the entry in the order of the v2, or at the end of
        // the entries when the map keeps the order they were put in.
        self.order.push(slot);
        if !self.unsorted {
            self.order_dirty = true;
        }
        self.live_count += 1;
        let count = self.live_count as i64;
        if count > self.capacity {
            self.capacity = count;
        }
    }

    fn delete(&mut self, key: &Value) -> Option<Value> {
        let slot = match key {
            Value::Int(n) => self.int_index.remove(n),
            Value::Object(obj) => self.obj_index.remove(&obj.identity()),
            Value::Text(s) => match self.sense {
                CaseSense::On => self.text_index.remove(s.as_str()),
                CaseSense::Off => {
                    let norm = ascii_lower_borrowed(s.as_str());
                    self.text_index.remove(&*norm)
                }
                CaseSense::Locale => self.text_index.remove(s.to_lowercase().as_str()),
            },
            other => {
                let s = other.to_text();
                match self.sense {
                    CaseSense::On => self.text_index.remove(s.as_str()),
                    CaseSense::Off => {
                        let norm = ascii_lower_borrowed(s.as_str());
                        self.text_index.remove(&*norm)
                    }
                    CaseSense::Locale => self.text_index.remove(s.to_lowercase().as_str()),
                }
            }
        }?;
        let (_, value) = self.entries[slot].take()?;
        if self.unsorted {
            if let Some(at) = self.order.iter().position(|place| *place == slot) {
                self.order.remove(at);
            }
        } else {
            self.order_dirty = true;
        }
        self.live_count -= 1;
        if self.live_count == 0 {
            self.entries.clear();
            self.order.clear();
            self.order_dirty = false;
        } else if self.entries.len() > 64 && self.live_count * 4 < self.entries.len() {
            self.compact();
        }
        Some(value)
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.order_dirty = false;
        self.live_count = 0;
        self.int_index.clear();
        self.text_index.clear();
        self.obj_index.clear();
    }

    fn compact(&mut self) {
        let mut compacted = Vec::with_capacity(self.live_count);
        self.int_index.clear();
        self.text_index.clear();
        self.obj_index.clear();
        for entry in self.entries.drain(..).flatten() {
            let slot = compacted.len();
            match &entry.0 {
                Value::Int(n) => {
                    self.int_index.insert(*n, slot);
                }
                Value::Object(obj) => {
                    self.obj_index.insert(obj.identity(), slot);
                }
                Value::Text(s) => {
                    let norm = match self.sense {
                        CaseSense::On => s.clone(),
                        CaseSense::Off => match ascii_lower_borrowed(s.as_str()) {
                            Cow::Borrowed(_) => s.clone(),
                            Cow::Owned(lowered) => lowered.into(),
                        },
                        CaseSense::Locale => s.to_lowercase().into(),
                    };
                    self.text_index.insert(norm, slot);
                }
                _ => {}
            }
            compacted.push(Some(entry));
        }
        self.entries = compacted;
        // The places of the entries have changed, and the order of the v2 is
        // built again with the new ones. A map that keeps the order the
        // entries were put in walks the new places as they are: the
        // compaction keeps them in the order of the old ones, which is the
        // order they were put in.
        if self.unsorted {
            self.order = (0..self.entries.len()).collect();
            self.order_dirty = false;
            return;
        }
        let sense = self.sense;
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_unstable_by(|a, b| {
            let left = self.entries[*a].as_ref().map(|(key, _)| key);
            let right = self.entries[*b].as_ref().map(|(key, _)| key);
            match (left, right) {
                (Some(left), Some(right)) => the_order_of(left, right, sense),
                _ => Ordering::Equal,
            }
        });
        self.order = order;
        self.order_dirty = false;
    }

    fn pairs(&mut self) -> Vec<(Value, Value)> {
        self.ensure_sorted();
        let mut out = Vec::with_capacity(self.live_count);
        for place in &self.order {
            if let Some(entry) = self.entries[*place].as_ref() {
                out.push(entry.clone());
            }
        }
        out
    }
}

/// The order of two keys, the way the v2 keeps the entries of a map.
///
/// The v2 keeps the entries of a map in a sorted array: the integer keys
/// first, then the keys that are objects, then the texts, and each group in
/// its own order.
///
/// Measured on the binary of v2.0.33: the map of the keys "text", 42 and 7
/// enumerates them as 7, 42, "text".
fn the_order_of(a: &Value, b: &Value, sense: CaseSense) -> Ordering {
    let rank = |key: &Value| match key {
        Value::Int(_) => 0,
        Value::Object(_) => 1,
        _ => 2,
    };
    let (x, y) = (rank(a), rank(b));
    if x != y {
        return x.cmp(&y);
    }
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        (Value::Object(x), Value::Object(y)) => x.identity().cmp(&y.identity()),
        (Value::Text(x), Value::Text(y)) => the_order_of_the_texts(x, y, sense),
        _ => Ordering::Equal,
    }
}

/// The order of two texts, the way the case of the map says.
///
/// The v2 compares the texts by their code units when the case matters,
/// and by their folded selves when it does not.
///
/// Measured on the binary of v2.0.33: the map of the keys "B", "a" and "C"
/// enumerates them as B, C, a, and the map of the same keys with the case
/// off enumerates them as a, B, C.
fn the_order_of_the_texts(
    a: &crate::runtime::Text,
    b: &crate::runtime::Text,
    sense: CaseSense,
) -> Ordering {
    match sense {
        CaseSense::On => a.as_str().cmp(b.as_str()),
        CaseSense::Off => {
            if a.is_ascii_fast() && b.is_ascii_fast() {
                a.as_str()
                    .as_bytes()
                    .iter()
                    .map(u8::to_ascii_lowercase)
                    .cmp(b.as_str().as_bytes().iter().map(u8::to_ascii_lowercase))
            } else {
                a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase())
            }
        }
        CaseSense::Locale => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// The object a `Map` makes.
///
/// The pairs of the constructor go in, the way `Set` puts them in. The
/// `Map(obj)` of the AHK_H takes one object instead, and the page says that
/// the object can be an object, a map or an array.
pub(crate) fn construct(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    // The `Map(obj)` of the fork: the pairs of the object go in. The v2
    // refuses a call with one argument, and so does the fork for a value
    // that is not an object, a map or an array.
    if rt.dialect().carries_the_map_from_an_object()
        && arguments.len() == 1
        && let Some(pairs) = the_pairs_of_the_object_of_the_fork(&arguments[0], rt, line)
    {
        let map = crate::classes::object_with(
            "map",
            vec![(STATE, Value::MapData(SharedCell::new(MapData::new(the_sense_of(rt), 0))))],
        );
        if let Some(cell) = state(&map) {
            let mut data = cell.borrow_mut();
            for (key, value) in pairs {
                data.set(&key, value);
            }
        }
        return Ok(map);
    }
    if !arguments.len().is_multiple_of(2) {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid number of parameters.".into(),
            line,
        }));
    }
    let map = crate::classes::object_with(
        "map",
        vec![(STATE, Value::MapData(SharedCell::new(MapData::new(the_sense_of(rt), 0))))],
    );
    if !arguments.is_empty()
        && let Some(cell) = state(&map) {
            let mut data = cell.borrow_mut();
            for pair in arguments.chunks(2) {
                if matches!(pair[0], Value::Unset | Value::Skipped)
                    || matches!(pair[1], Value::Unset | Value::Skipped)
                {
                    continue;
                }
                data.set(&pair[0], pair[1].clone());
            }
        }
    Ok(map)
}

/// Allocate an empty `Map` with pre-reserved internal storage for `expected` entries.
pub(crate) fn new_empty_with_capacity(expected: usize, rt: &Runtime) -> Value {
    let mut data = MapData::new(the_sense_of(rt), 0);
    if expected > 0 {
        data.entries.reserve(expected);
        data.order.reserve(expected);
    }
    crate::classes::object_with("map", vec![(STATE, Value::MapData(SharedCell::new(data)))])
}

/// Insert an owned `(key, value)` pair into an existing `Map` without cloning.
#[inline]
pub(crate) fn insert_owned(map: &Value, key: Value, value: Value) {
    if let Some(cell) = state(map) {
        cell.borrow_mut().set(&key, value);
    }
}

/// Ensure a subclass instance of `Map` carries initialized internal map storage.
pub(crate) fn init_state(target: &Value, rt: &Runtime) {
    let Value::Object(object) = target else {
        return;
    };
    let mut borrowed = object.borrow_mut();
    if borrowed.value_of(STATE).is_none() {
        put(
            &mut borrowed.properties,
            STATE,
            Value::MapData(SharedCell::new(MapData::new(the_sense_of(rt), 0))),
        );
    }
}

/// The way the keys of a new map are compared: what the `#MapCaseSense` of
/// the AHK_H asked for, and the case that matters when it asked for nothing.
fn the_sense_of(rt: &Runtime) -> CaseSense {
    rt.the_case_sense_of_the_maps().unwrap_or(CaseSense::On)
}

/// Whether the map keeps its entries and its properties in the order they
/// were written: the `UMap` of the AHK_H.
///
/// The flag lives in the state of the map, so the fast paths of one property
/// stay.
pub(crate) fn is_unsorted_of(object: &Object) -> bool {
    match object.value_ref(STATE) {
        Some(Value::MapData(data)) => data.borrow().unsorted,
        _ => false,
    }
}

/// The object a `UMap` makes: the pairs go in the way `Map` puts them in,
/// and the entries keep the order they were put in.
pub(crate) fn construct_unsorted(
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    if !arguments.len().is_multiple_of(2) {
        return Err(RuntimeFailure::Error(RuntimeError {
            message: "Invalid number of parameters.".into(),
            line,
        }));
    }
    let map = crate::classes::object_with(
        "map",
        vec![(
            STATE,
            Value::MapData(SharedCell::new(MapData::unsorted_new(the_sense_of(rt), 0))),
        )],
    );
    if !arguments.is_empty()
        && let Some(cell) = state(&map) {
            let mut data = cell.borrow_mut();
            for pair in arguments.chunks(2) {
                if matches!(pair[0], Value::Unset | Value::Skipped)
                    || matches!(pair[1], Value::Unset | Value::Skipped)
                {
                    continue;
                }
                data.set(&pair[0], pair[1].clone());
            }
        }
    Ok(map)
}

/// The pairs of the object that the `Map(obj)` of the AHK_H takes.
///
/// **Measured on the binary of the v2-H:** the fork takes an object alone --
/// `Map({z: 1, a: 2})` is a map of two entries -- and refuses a map, an array
/// and a text with "Invalid number of parameters.". `None` is the answer for
/// a value that is not an object: the call then keeps the refusal of the v2.
fn the_pairs_of_the_object_of_the_fork(
    source: &Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Vec<(Value, Value)>> {
    let Value::Object(object) = source else {
        return None;
    };
    let class = object.borrow().class.clone();
    match class.as_str() {
        "object" => rt.the_own_pairs_of_an_object(source),
        _ => None,
    }
}

/// A method of a `Map`.
pub(crate) fn call(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let method = method.to_lowercase();
    let failure = |message: &str| {
        Some(Err(RuntimeFailure::Error(RuntimeError {
            message: message.to_string(),
            line,
        })))
    };
    // The failure of a member that complains about a value carries the
    // value in the `Extra` of the error.
    let failure_with = |message: &str, extra: &str| {
        Some(Err(crate::classes::the_failure_with(message, extra, line)))
    };
    // The member that the KeySharp extension adds: none of its names is
    // a method of the v2.
    if rt
        .dialect()
        .carries_the_member_of_the_extension("map", &method)
    {
        if method == "tostring" {
            return Some(the_extension_tostring(this, rt, line));
        }
        return None;
    }
    match method.as_str() {
        // `Set` and `__New` are the same thing in v2: both put the pairs
        // in, and both answer the map, so that the calls can be chained.
        "set" | "__new" => {
            if !arguments.len().is_multiple_of(2) {
                return failure("Invalid number of parameters.");
            }
            let cell = state(this).unwrap_or_else(|| {
                let fresh = SharedCell::new(MapData::new(CaseSense::On, 0));
                if let Value::Object(object) = this {
                    put(
                        &mut object.borrow_mut().properties,
                        STATE,
                        Value::MapData(fresh.clone()),
                    );
                }
                fresh
            });
            let mut data = cell.borrow_mut();
            for pair in arguments.chunks(2) {
                if matches!(pair[0], Value::Unset | Value::Skipped)
                    || matches!(pair[1], Value::Unset | Value::Skipped)
                {
                    continue;
                }
                data.set(&pair[0], pair[1].clone());
            }
            Some(Ok(this.clone()))
        }
        "get" => {
            let Some(key) = arguments.first() else {
                return failure("Too few parameters passed to function.");
            };
            let found = find(this, key).filter(|value| !matches!(value, Value::Unset));
            match found {
                Some(value) => Some(Ok(value)),
                // The default of the call comes first, and then the default
                // the script gave to the map.
                None => match arguments.get(1) {
                    Some(default) => Some(Ok(default.clone())),
                    None => match default_property(this, rt, line) {
                        Some(default) => Some(Ok(default)),
                        None if rt.the_v2_1_mode_is_carried() => Some(Ok(Value::Unset)),
                        None => failure_with("Item has no value.", &key.to_text()),
                    },
                },
            }
        }
        "has" => {
            let Some(key) = arguments.first() else {
                return failure("Too few parameters passed to function.");
            };
            Some(Ok(Value::Int(find(this, key).is_some() as i64)))
        }
        "delete" => {
            let Some(key) = arguments.first() else {
                return failure("Too few parameters passed to function.");
            };
            let Some(cell) = state(this) else {
                if rt.the_v2_1_mode_is_carried() {
                    return Some(Ok(Value::Unset));
                }
                return failure("Item has no value.");
            };
            let mut data = cell.borrow_mut();
            let Some(value) = data.delete(key) else {
                if rt.the_v2_1_mode_is_carried() {
                    return Some(Ok(Value::Unset));
                }
                return failure_with("Item has no value.", &key.to_text());
            };
            Some(Ok(value))
        }
        "clear" => {
            if let Some(cell) = state(this) {
                cell.borrow_mut().clear();
            }
            Some(Ok(Value::Text("".into())))
        }
        "clone" => Some(Ok(clone(this))),
        // The enumeration of a map is the keys, in the order the entries
        // were put in, and with two variables it is the key and the value
        // under it. Measured on the binary of v2.0.19: the
        // enumeration of v2 is an enumerator, and it gives the key when
        // the caller wants one value.
        "__enum" => {
            let Some(cell) = state(this) else {
                return Some(Ok(enumerator::make(Vec::new(), enumerator::Alone::TheKey)));
            };
            // The enumeration is live: the entries that the body of the
            // loop writes are seen by it, the way the v2 sees them.
            //
            // Measured on the binary of v2.0.33: the `for` over a map sees
            // the entry that the body of the loop writes to it.
            let max_params = arguments
                .first()
                .and_then(|v| v.to_number())
                .map(|n| (n as i64).max(0))
                .unwrap_or(0);
            Some(Ok(enumerator::with_max_params(
                enumerator::make_of_a_map(cell, enumerator::Alone::TheKey),
                max_params,
            )))
        }
        _ => base_method(&method, this, arguments, rt, line),
    }
}

/// Write an item of a map: `map[key] := value`.
///
/// The item of a map is its entry, and the map knows how to write one.
pub(crate) fn set_item(
    key: &Value,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    _line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    if matches!(value, Value::Unset)
        && rt.dialect().the_absent_value_may_be_the_class_of_the_is()
    {
        if let Some(cell) = state(this) {
            cell.borrow_mut().delete(key);
        }
        return Some(Ok(()));
    }
    set_pair(this, key, value);
    Some(Ok(()))
}

/// A property of a `Map`.
pub(crate) fn property(
    name: &str,
    this: &Value,
    _rt: &mut Runtime,
    _line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let cell = state(this)?;
    let data = cell.borrow();
    match name {
        "count" => Some(Ok(Value::Int(data.live_count as i64))),
        "capacity" => Some(Ok(Value::Int(data.capacity))),
        "casesense" => Some(Ok(Value::Text(case_sense_text(data.sense).into()))),
        _ => None,
    }
}

/// A property of a `Map` that is written.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let failure = |message: &str| {
        Some(Err(RuntimeFailure::Error(RuntimeError {
            message: message.to_string(),
            line,
        })))
    };
    // The failure of a member that complains about a value carries the
    // value in the `Extra` of the error.
    let failure_with = |message: &str, extra: &str| {
        Some(Err(crate::classes::the_failure_with(message, extra, line)))
    };
    match name {
        "capacity" => {
            let wanted = match rt.integer_truncating(&value, line) {
                Ok(number) => number,
                Err(failure) => return Some(Err(failure)),
            };
            // The capacity of a map is a number of v2 that does not go
            // below zero: a value that is out of the range wraps around,
            // the way a number of thirty-two bits does.
            let wanted = wanted as u32 as i64;
            let cell = state(this)?;
            let mut data = cell.borrow_mut();
            // A capacity below the number of the entries is the number of
            // the entries: the map cannot hold less than it has.
            let count = data.live_count as i64;
            data.capacity = wanted.max(count);
            Some(Ok(()))
        }
        "casesense" => {
            let Some(sense) = case_sense_of(&value) else {
                return failure_with("Invalid value.", &value.to_text());
            };
            let cell = state(this)?;
            let mut data = cell.borrow_mut();
            // The keys are compared as the map says, and the map has keys
            // already: the setting cannot change under them.
            if data.live_count > 0 {
                return failure("Map must be empty");
            }
            data.sense = sense;
            Some(Ok(()))
        }
        _ => None,
    }
}

/// The item of a `Map`: the `__Item` of the class.
///
/// The item of a key that is not there is an error, unless the script
/// gave the map a default.
pub(crate) fn item(
    key: &Value,
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let found = find(this, key).filter(|value| !matches!(value, Value::Unset));
    match found {
        Some(value) => Some(Ok(value)),
        None => match default_property(this, rt, line) {
            Some(default) => Some(Ok(default)),
            // The default value of the AHK_H answers for a key that the map
            // does not have. The mechanism of the fork takes the place of an
            // error.
            None => match rt.the_default_value_of_an_object(this) {
                Some(default) => Some(Ok(default)),
                None if rt.the_v2_1_mode_is_carried() && rt.is_no_value_tolerated() => {
                    Some(Ok(Value::Unset))
                }
                None => Some(Err(crate::classes::the_failure_with(
                    "Item has no value.",
                    &key.to_text(),
                    line,
                ))),
            },
        },
    }
}

// -- the state ----------------------------------------------------------------

/// The pair of the place-th entry of a map that is there, and the place
/// of the next one.
///
/// The entries of a map are walked in the order of the v2, and the walk is
/// by place: an entry that the body of the loop puts in the map moves the
/// entries that come after it, the same as the v2, whose entries are a
/// sorted array.
pub(crate) fn the_pair_at(
    cell: &SharedCell<MapData>,
    place: usize,
) -> Option<(Value, Value, usize)> {
    if cell.borrow().order_dirty {
        cell.borrow_mut().ensure_sorted();
    }
    let data = cell.borrow();
    let slot = *data.order.get(place)?;
    let entry = data.entries.get(slot)?.as_ref()?;
    Some((entry.0.clone(), entry.1.clone(), place + 1))
}

/// The number of the entries of a map that are there from the place.
pub(crate) fn the_count_of_the_entries(cell: &SharedCell<MapData>, place: usize) -> usize {
    if cell.borrow().order_dirty {
        cell.borrow_mut().ensure_sorted();
    }
    let data = cell.borrow();
    data.order.len().saturating_sub(place)
}

/// The state of a map.
#[inline]
fn state(map: &Value) -> Option<SharedCell<MapData>> {
    let Value::Object(object) = map else {
        return None;
    };
    match object.borrow().value_ref(STATE)? {
        Value::MapData(data) => Some(data.clone()),
        _ => None,
    }
}

/// Backing `MapData` handle when `map` is a plain `Map` instance with no own
/// properties (`Default`, `__Item`, `__Enum`, `__Class`, or `DefineProp`
/// overrides).
#[inline]
pub(crate) fn plain_state(map: &Value) -> Option<SharedCell<MapData>> {
    let Value::Object(object) = map else {
        return None;
    };
    let borrowed = object.borrow();
    if borrowed.class != "map" || borrowed.properties.len() != 1 {
        return None;
    }
    match borrowed.value_ref(STATE)? {
        Value::MapData(data) => Some(data.clone()),
        _ => None,
    }
}

/// The way the keys are compared, as the script reads it.
fn case_sense_text(sense: CaseSense) -> &'static str {
    match sense {
        CaseSense::On => "On",
        CaseSense::Off => "Off",
        CaseSense::Locale => "Locale",
    }
}

/// The way the keys are compared, from the value the script wrote.
pub(crate) fn case_sense_of(value: &Value) -> Option<CaseSense> {
    match value {
        Value::Int(1) => Some(CaseSense::On),
        Value::Int(0) => Some(CaseSense::Off),
        other => {
            let setting = other.to_text().to_lowercase();
            match setting.as_str() {
                "on" | "1" => Some(CaseSense::On),
                "off" | "0" => Some(CaseSense::Off),
                "locale" => Some(CaseSense::Locale),
                _ => None,
            }
        }
    }
}

/// The value of a key, when the map has it.
#[inline]
fn find(map: &Value, key: &Value) -> Option<Value> {
    let cell = state(map)?;
    cell.borrow().get(key)
}

/// The default of a map: the value the script gave to the `Default`
/// property, when it gave one.
fn default_property(map: &Value, rt: &mut Runtime, line: u32) -> Option<Value> {
    let Value::Object(object) = map else {
        return None;
    };
    if let Some(value) = object.borrow().value_of("default") {
        if let Ok(Some(answer)) = rt.the_value_of_the_descriptor(&value, map, "Default", line) {
            return Some(answer);
        }
        return Some(value);
    }
    rt.read_inherited_property(map, "Default", line)
}

/// Put a value in, under a key.
///
/// A key that is already there keeps its place: the order of the entries
/// is the order they were put in.
#[inline]
fn set_pair(map: &Value, key: &Value, value: Value) {
    let Some(cell) = state(map) else { return };
    cell.borrow_mut().set(key, value);
}

/// A copy of a map: the same entries, in the same order, and the same
/// properties.
///
/// The values are copied the way a script copies them: a value that is
/// an object is the same object in the copy.
fn clone(map: &Value) -> Value {
    let cloned_data = match state(map) {
        Some(cell) => {
            if cell.borrow().order_dirty {
                cell.borrow_mut().ensure_sorted();
            }
            cell.borrow().clone()
        }
        None => MapData::new(CaseSense::On, 0),
    };
    let mut properties = BTreeMap::new();
    put(&mut properties, STATE, Value::MapData(SharedCell::new(cloned_data)));
    // The properties the script gave the map are copied as well.
    if let Value::Object(object) = map {
        for (name, property) in object.borrow().properties.iter() {
            if name != STATE {
                properties.insert(name.clone(), property.clone());
            }
        }
    }
    let class = match map {
        Value::Object(object) => {
            let cls = object.borrow().class.clone();
            if cls.is_empty() {
                "map".to_string()
            } else {
                cls
            }
        }
        _ => "map".to_string(),
    };
    Value::Object(SharedCell::new(Object { class, properties }))
}

// -- the base object ----------------------------------------------------------

/// The methods of the base object, answered for a map.
///
/// The runtime answers them for the classes of the script, and it knows
/// nothing of the class types of the runtime: a map has no method of the
/// script, and the entries of a map are not properties of it.
fn base_method(
    method: &str,
    this: &Value,
    arguments: &[Value],
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let Value::Object(object) = this else {
        return None;
    };
    let failure = |message: &str| {
        Some(Err(RuntimeFailure::Error(RuntimeError {
            message: message.to_string(),
            line,
        })))
    };
    let name = arguments
        .first()
        .map(|value| value.to_text())
        .unwrap_or_default();
    let key = name.to_lowercase();
    match method {
        "ownprops" => {
            // Measured on the binary of v2.0.19: the own
            // properties of v2 are an enumerator, and it gives the name
            // when the caller wants one value.
            let borrowed = object.borrow();
            let pairs: Vec<(Value, Value)> =
                crate::runtime::the_properties_in_the_order_of_the_object(&borrowed)
                    .into_iter()
                    .filter(|(name, _)| name.as_str() != STATE && !name.starts_with('\u{1}'))
                    .map(|(_, property)| {
                        (
                            Value::Text(property.name.clone().into()),
                            property.value.clone(),
                        )
                    })
                    .collect();
            Some(Ok(enumerator::make_own_props(
                this.clone(),
                pairs,
                enumerator::Alone::TheKey,
            )))
        }
        "hasownprop" => Some(Ok(Value::Int(own_property(object, &key) as i64))),
        "hasprop" => Some(Ok(Value::Int(
            (PROPERTIES.contains(&key.as_str())
                // The methods of the class are the properties of the value.
                //
                // Measured on the binary of v2.0.19:
                // `m.HasProp("Get")` answers 1.
                || METHODS.contains(&key.as_str())
                || own_property(object, &key)
                // Every value carries its class, and the base object has
                // the property of it.
                || key == "__class"
                // Every class has an initialiser, and every object has a
                // base.
                //
                // Measured on the binary of v2.0.19:
                // `m.HasProp("__Init")` and `m.HasProp("Base")` answer 1.
                || key == "__init"
                || key == "base"
                || rt
                    .dialect()
                    .carries_the_member_of_the_extension("map", &key)
                || rt.has_prop_on_base(this, &key)) as i64,
        ))),
        "hasmethod" => {
            let method_key = match arguments.first() {
                None | Some(Value::Unset | Value::Skipped) => "call".to_string(),
                Some(_) => key.clone(),
            };
            let own_method = object.borrow().value_of(&method_key).is_some_and(|v| {
                rt.is_a_function(&v)
                    || rt
                        .the_members_of_a_descriptor(&v)
                        .is_some_and(|members| members.contains_key("call"))
            });
            Some(Ok(Value::Int(
                (own_method
                    || METHODS.contains(&method_key.as_str())
                    || rt
                        .dialect()
                        .carries_the_member_of_the_extension("map", &method_key)
                    // Every class has an initialiser.
                    //
                    // Measured on the binary of v2.0.19:
                    // `m.HasMethod("__Init")` answers 1.
                    || method_key == "__init"
                    || rt.has_method_on_base(this, &method_key)) as i64,
            )))
        }
        "getownpropdesc" => {
            let name = arguments
                .first()
                .map(|value| value.to_text())
                .unwrap_or_default();
            let value = object.borrow().value_of(&key);
            match value {
                Some(value) => {
                    // Measured on the binary of v2.0.19: the
                    // descriptor that comes back is an object with the
                    // members of it.
                    let table = match rt.the_members_of_a_descriptor(&value) {
                        Some(members) => members,
                        None => {
                            let mut table = BTreeMap::new();
                            put(&mut table, "value", value);
                            table
                        }
                    };
                    Some(Ok(Value::Object(SharedCell::new(Object {
                        class: "object".to_string(),
                        properties: table,
                    }))))
                }
                // The property is not there: v2 says so.
                None => Some(Err(rt.no_property(this, &name, line))),
            }
        }
        "defineprop" => {
            if key == STATE {
                return failure("the state of a map is not a property of it.");
            }
            // Measured on the binary of v2.0.19: the second
            // parameter is a descriptor, and a value that is not one is
            // refused with the reason.
            let descriptor = match rt.the_descriptor(arguments.get(1), line) {
                Ok(descriptor) => descriptor,
                Err(failure) => return Some(Err(failure)),
            };
            put(&mut object.borrow_mut().properties, &name, descriptor);
            // The answer of v2 is the object itself.
            Some(Ok(this.clone()))
        }
        "deleteprop" => {
            if key == STATE {
                return Some(Ok(Value::Text("".into())));
            }
            let gone = object
                .borrow_mut()
                .properties
                .remove(&key)
                .map(|property| property.value);
            // Measured on the binary of v2.0.19: the answer
            // is the value of the property that is taken away, and an
            // empty text when there was none. The alpha.29 answers the
            // absent value there in the v2.1 mode.
            Some(Ok(match gone {
                None => rt.the_blank_unset(),
                Some(value) => match rt.the_value_of_the_descriptor(&value, this, &name, line) {
                    Ok(Some(value)) => value,
                    _ => value,
                },
            }))
        }
        _ => None,
    }
}

/// Whether the map has a property of that name.
///
/// The state of the map is not a property of it: it is the inside of the
/// map, and the script never wrote it.
fn own_property(object: &SharedCell<Object>, key: &str) -> bool {
    key != STATE && object.borrow().properties.contains_key(key)
}

/// The pairs of a map, in the order they were put in.
///
/// The built-ins that take a Map of options read it through here: the
/// entries are the data of the class, and only the module of the map
/// touches them. The answer is nothing when the value is not a map.
pub(crate) fn the_pairs(this: &Value) -> Option<Vec<(Value, Value)>> {
    let cell = state(this)?;
    Some(cell.borrow_mut().pairs())
}

/// The text the `ToString` of a `Map` is written with.
///
/// The documentation of KeySharp writes it as `[key: value, ...]`, and says
/// the keys and the values are formatted the way `Array.ToString()` formats
/// its elements: a text between quotes, a place without a value as `unset`.
fn the_extension_tostring(
    this: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Result<Value, RuntimeFailure> {
    let Some(cell) = state(this) else {
        return Ok(Value::Text("[]".into()));
    };
    let entries = cell.borrow_mut().pairs();
    let mut out = String::new();
    out.push('[');
    for (index, (key, value)) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push_str(&super::array::the_text_of_a_value(key, rt, line));
        out.push_str(": ");
        out.push_str(&super::array::the_text_of_a_value(value, rt, line));
    }
    out.push(']');
    Ok(Value::Text(out.into()))
}
