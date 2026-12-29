// SPDX-License-Identifier: AGPL-3.0-only
//! The machine memory of the buffers of a script.
//!
//! The bytes of a `Buffer` live in a cell that the script and the machine
//! share: the address of the cell is the `Ptr` of the buffer, and the
//! machine writes into it while a native call goes on. `NumGet` reads the
//! same bytes, so what the machine left there is seen by the script
//! without a copy in between.
//!
//! The table below holds the buffers whose address was asked for: a
//! script that reads the memory of an address asks for the buffer that
//! holds it, and the address of a buffer is the address of its own bytes.
//!
//! The table belongs to one run of one thread: the script runs on its
//! own thread (the callbacks re-enter it there), and when the run is
//! over the table is let go, so the addresses of a run are not the
//! addresses of the next one.

use alloc::vec::Vec;
use std::cell::{Cell, RefCell};

use crate::runtime::{Object, SharedCell, Value, WeakCell};

/// One buffer the machine has the address of: the bytes of it and the
/// object of the script it belongs to.
struct Mirror {
    bytes: WeakCell<Vec<u8>>,
    owner: Option<WeakCell<Object>>,
}

impl Mirror {
    fn owner_is_alive(&self) -> bool {
        self.owner.as_ref().is_none_or(WeakCell::is_alive)
    }

    fn matches_owner(&self, owner: Option<&WeakCell<Object>>, bytes: &WeakCell<Vec<u8>>) -> bool {
        match (&self.owner, owner) {
            (Some(a), Some(b)) => WeakCell::ptr_eq(a, b),
            (None, None) => WeakCell::ptr_eq(&self.bytes, bytes),
            _ => false,
        }
    }
}

/// One thread's table of buffer mirrors and its most-recently-hit index.
struct MirrorTable {
    entries: RefCell<Vec<Mirror>>,
    last: Cell<usize>,
}

thread_local! {
    static MIRRORS: MirrorTable = const {
        MirrorTable {
            entries: RefCell::new(Vec::new()),
            last: Cell::new(0),
        }
    };
}

/// The address of the machine memory of a buffer.
///
/// The address is the address of the bytes of the buffer: the machine
/// writes into them, and the script reads them, and there is no copy of
/// the bytes in between. The mirror is made when the address is asked for
/// the first time; the later asks answer the same address while the size
/// is the same.
pub fn the_address_of_a_buffer(owner: &Value, bytes: &SharedCell<Vec<u8>>) -> i64 {
    let address = bytes.borrow().as_ptr() as i64;
    let owner_weak = match owner {
        Value::Object(owner_cell) => Some(owner_cell.downgrade()),
        _ => None,
    };
    let bytes_weak = bytes.downgrade();
    MIRRORS.with(|table| {
        let last = table.last.get();
        let mut mirrors = table.entries.borrow_mut();
        if let Some(mirror) = mirrors.get_mut(last)
            && mirror.matches_owner(owner_weak.as_ref(), &bytes_weak)
        {
            if !WeakCell::ptr_eq(&mirror.bytes, &bytes_weak) {
                mirror.bytes = bytes_weak;
            }
            return address;
        }
        mirrors.retain(|mirror| mirror.owner_is_alive() && mirror.bytes.is_alive());
        for (index, mirror) in mirrors.iter_mut().enumerate() {
            if mirror.matches_owner(owner_weak.as_ref(), &bytes_weak) {
                // The bytes of the buffer may be a new block: the buffer was
                // made of another size, and the address of it is another one.
                if !WeakCell::ptr_eq(&mirror.bytes, &bytes_weak) {
                    mirror.bytes = bytes_weak;
                }
                table.last.set(index);
                return address;
            }
        }
        let index = mirrors.len();
        mirrors.push(Mirror {
            bytes: bytes_weak,
            owner: owner_weak,
        });
        table.last.set(index);
        address
    })
}

/// The buffer whose bytes hold the address, and the distance from the
/// start of them.
///
/// The address of a mirror is the address of its bytes, and the address
/// of a script is the address of its buffer plus the distance from the
/// start of it.
pub fn the_mirror_at(address: i64) -> Option<(Value, usize)> {
    MIRRORS.with(|table| {
        let mirrors = table.entries.borrow();
        let last = table.last.get();
        let check = |mirror: &Mirror| -> Option<(Value, usize)> {
            let cell = mirror.bytes.upgrade()?;
            let owner = match &mirror.owner {
                Some(weak) => Value::Object(weak.upgrade()?),
                None => Value::Unset,
            };
            let block = cell.borrow();
            let base = block.as_ptr() as i64;
            let end = base + block.len() as i64;
            if address >= base && address < end {
                Some((owner, (address - base) as usize))
            } else {
                None
            }
        };
        if let Some(mirror) = mirrors.get(last)
            && let Some(hit) = check(mirror)
        {
            return Some(hit);
        }
        for (index, mirror) in mirrors.iter().enumerate() {
            if index == last {
                continue;
            }
            if let Some(hit) = check(mirror) {
                table.last.set(index);
                return Some(hit);
            }
        }
        None
    })
}

/// Read `width` bytes directly from the mirror holding `address`, at
/// `address + offset`, without cloning the owner `Value` or borrowing the
/// owner's property table.
///
/// Returns `None` if no mirror holds `address`, `Some(Err(reason))` if the
/// range is out of bounds, or `Some(Ok(answer))` with the decoded value.
pub fn read_bytes_at<R>(
    address: i64,
    offset: i64,
    width: usize,
    read: impl Fn(&[u8]) -> R,
) -> Option<Result<R, &'static str>> {
    MIRRORS.with(|table| {
        let mirrors = table.entries.borrow();
        let last = table.last.get();
        let check = |mirror: &Mirror| -> Option<Result<R, &'static str>> {
            let cell = mirror.bytes.upgrade()?;
            if !mirror.owner_is_alive() {
                return None;
            }
            let block = cell.borrow();
            let base = block.as_ptr() as i64;
            let end_addr = base + block.len() as i64;
            if address < base || address >= end_addr {
                return None;
            }
            let target = (address - base).checked_add(offset);
            let Some(start) = target.filter(|&n| n >= 0).map(|n| n as usize) else {
                return Some(Err("the offset of a buffer may not be negative."));
            };
            let end = start.saturating_add(width);
            if end > block.len() {
                return Some(Err("the bytes do not fit in the buffer."));
            }
            Some(Ok(read(&block[start..end])))
        };
        if let Some(mirror) = mirrors.get(last)
            && let Some(result) = check(mirror) {
                return Some(result);
            }
        for (index, mirror) in mirrors.iter().enumerate() {
            if index == last {
                continue;
            }
            if let Some(result) = check(mirror) {
                table.last.set(index);
                return Some(result);
            }
        }
        None
    })
}

/// Find the shared byte cell of the mirror holding `address`, if any.
///
/// Used by the fast loop executor to cache a buffer's backing cell across
/// iterations without re-entering thread-local storage on every `NumGet`.
pub fn find_mirror_cell(address: i64) -> Option<SharedCell<Vec<u8>>> {
    MIRRORS.with(|table| {
        let mirrors = table.entries.borrow();
        let last = table.last.get();
        let check = |mirror: &Mirror| -> Option<SharedCell<Vec<u8>>> {
            let cell = mirror.bytes.upgrade()?;
            if !mirror.owner_is_alive() {
                return None;
            }
            let block = cell.borrow();
            let base = block.as_ptr() as i64;
            let end = base + block.len() as i64;
            if address >= base && address < end {
                Some(cell.clone())
            } else {
                None
            }
        };
        if let Some(mirror) = mirrors.get(last)
            && let Some(hit) = check(mirror)
        {
            return Some(hit);
        }
        for (index, mirror) in mirrors.iter().enumerate() {
            if index == last {
                continue;
            }
            if let Some(hit) = check(mirror) {
                table.last.set(index);
                return Some(hit);
            }
        }
        None
    })
}

/// Snapshot the remaining bytes of the live buffer mirror starting at `address`.
///
/// Used when marshaling a host `Buffer` pointer (`"Ptr", Buf` or `"Ptr", Buf.Ptr`)
/// across an out-of-process Windows guest (raven/Wine). Returns `None` if `address`
/// does not point into a registered `Buffer` (e.g. a raw guest pointer or null).
pub fn snapshot_mirror_slice(address: i64) -> Option<Vec<u8>> {
    if address == 0 {
        return None;
    }
    MIRRORS.with(|table| {
        let mirrors = table.entries.borrow();
        let last = table.last.get();
        let check = |mirror: &Mirror| -> Option<Vec<u8>> {
            let cell = mirror.bytes.upgrade()?;
            if !mirror.owner_is_alive() {
                return None;
            }
            let block = cell.borrow();
            let base = block.as_ptr() as i64;
            let end = base + block.len() as i64;
            if address >= base && address < end {
                let offset = (address - base) as usize;
                return Some(block[offset..].to_vec());
            }
            None
        };
        if let Some(mirror) = mirrors.get(last)
            && let Some(slice) = check(mirror) {
                return Some(slice);
            }
        for (index, mirror) in mirrors.iter().enumerate() {
            if index == last {
                continue;
            }
            if let Some(slice) = check(mirror) {
                table.last.set(index);
                return Some(slice);
            }
        }
        None
    })
}

/// Write mutated bytes returned by an out-of-process guest back into the live
/// buffer mirror starting at `address`.
pub fn write_back_mirror_slice(address: i64, bytes: &[u8]) {
    if address == 0 || bytes.is_empty() {
        return;
    }
    MIRRORS.with(|table| {
        let mirrors = table.entries.borrow();
        let last = table.last.get();
        let apply = |mirror: &Mirror| -> bool {
            let Some(cell) = mirror.bytes.upgrade() else {
                return false;
            };
            if !mirror.owner_is_alive() {
                return false;
            }
            let mut block = cell.borrow_mut();
            let base = block.as_ptr() as i64;
            let end = base + block.len() as i64;
            if address >= base && address < end {
                let offset = (address - base) as usize;
                let count = bytes.len().min(block.len().saturating_sub(offset));
                block[offset..offset + count].copy_from_slice(&bytes[..count]);
                return true;
            }
            false
        };
        if let Some(mirror) = mirrors.get(last)
            && apply(mirror) {
                return;
            }
        for (index, mirror) in mirrors.iter().enumerate() {
            if index == last {
                continue;
            }
            if apply(mirror) {
                table.last.set(index);
                return;
            }
        }
    });
}

/// Let the mirrors of a run go: the addresses of a run do not outlive it.
pub fn forget_all() {
    MIRRORS.with(|table| {
        table.entries.borrow_mut().clear();
        table.last.set(0);
    });
}
