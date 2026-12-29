//! `#![no_std]` zero-dependency performance primitives distilled from `bpath` /
//! `bpath-simd` (`0.2.1`) and `tanukijson` (`0.8.0`).
//!
//! All types in this module work under `#![no_std]` + `alloc` with zero
//! external dependencies, keeping `crates/ahk` portable to bare-metal targets
//! such as `x86_64-unknown-none` and `thumbv7em-none-eabihf`:
//!
//! - [`fast_vec_push`] / [`fast_extend_bytes`] / [`fast_push_str`] / [`vec_reserve_cold`]:
//!   `#[cold]`-outlined slow-path vector and string growth
//! - [`f64_to_ord64`] / [`ord64_to_f64`] / [`pos_f64_to_ord64`] / [`f32_to_ord32`] /
//!   [`ord32_to_f32`] / [`i64_to_ord64`] / [`ord64_to_i64`]: branchless IEEE-754 & integer
//!   SWAR total-order bijections
//! - [`GenStamp`]: $O(1)$-reset generation-stamped membership array with collision-free growth
//!   (`bpath` `0.2.1` fix) and dynamic out-of-bounds auto-grow
//! - [`GenPosTable`]: generation-stamped 64-bit SWAR `(epoch_u32 << 32) | pos_u32` dedup table
//! - [`SmallBuf`]: stack-resident inline buffer with `needs_drop::<T>()` fast-drop and heap spill
//! - [`Heap4`]: SoA 4-ary min-heap with branchless 2-level SWAR `min4_u64` tournament & `push_top_k`
//! - [`SwarBucketArena`]: `Dial2`-style flat 64-bit SWAR `(next_u32 << 32) | payload_u32` bucket chains
//! - [`coalesce_extents_dag`]: exact $O(m)$ Monge shortest-path DAG coalescer for sorted extents

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use core::mem::MaybeUninit;
use core::ops::{Deref, DerefMut};
use core::ptr;

/// Cold reallocation path kept out-of-line so hot push loops stay compact and
/// register-light (`bpath::queue::push_grow`).
#[cold]
#[inline(never)]
fn push_grow<T>(v: &mut Vec<T>, item: T) {
    v.reserve(v.len().max(16));
    v.push(item);
}

/// Fast `Vec::push` whose growth path is marked `#[cold] #[inline(never)]`
/// (`bpath::queue::fast_vec_push`).
#[inline(always)]
pub(crate) fn fast_vec_push<T>(v: &mut Vec<T>, item: T) {
    let len = v.len();
    if len < v.capacity() {
        // SAFETY: `len < v.capacity()`, so `as_mut_ptr().add(len)` points to
        // writable allocated capacity within `v`, and advancing `len` by 1
        // maintains the initialized prefix invariant.
        unsafe {
            v.as_mut_ptr().add(len).write(item);
            v.set_len(len + 1);
        }
    } else {
        push_grow(v, item);
    }
}

/// Cold outlined `Vec::reserve` helper so hot `#[inline(always)]` functions never inline
/// capacity growth or allocator panic paths (`tanukijson::bpath_prim::vec_reserve_cold`).
#[allow(dead_code)]
#[cold]
#[inline(never)]
pub(crate) fn vec_reserve_cold<T>(v: &mut Vec<T>, additional: usize) {
    v.reserve(additional);
}

#[cold]
#[inline(never)]
fn extend_bytes_grow(v: &mut Vec<u8>, src: &[u8]) {
    v.reserve(src.len().max(v.len().min(4096)));
    v.extend_from_slice(src);
}

/// Fast-path `Vec<u8>::extend_from_slice` with `#[cold]`-outlined slow growth
/// (`tanukijson::bpath_prim::fast_extend_bytes`).
#[inline(always)]
pub(crate) fn fast_extend_bytes(v: &mut Vec<u8>, src: &[u8]) {
    let len = v.len();
    let n = src.len();
    if v.capacity() - len >= n {
        // SAFETY: `v.capacity() - len >= n`, and `v` (`&mut`) cannot alias `src` (`&`).
        unsafe {
            ptr::copy_nonoverlapping(src.as_ptr(), v.as_mut_ptr().add(len), n);
            v.set_len(len + n);
        }
    } else {
        extend_bytes_grow(v, src);
    }
}

/// Fast-path `String::push_str` backed by [`fast_extend_bytes`].
#[inline(always)]
pub(crate) fn fast_push_str(out: &mut String, src: &str) {
    // SAFETY: `src.as_bytes()` is valid UTF-8, preserving `String`'s invariant.
    fast_extend_bytes(unsafe { out.as_mut_vec() }, src.as_bytes());
}

/// Branchless SWAR IEEE-754 total-order bijection (`f64 -> u64`) for finite
/// and infinite doubles (`bpath::queue::f64_to_ord64`).
///
/// Normalizes `-0.0` to `+0.0` so negative and positive zero sort identically.
#[inline(always)]
pub(crate) fn f64_to_ord64(x: f64) -> u64 {
    let u = (x + 0.0).to_bits();
    u ^ (((u as i64) >> 63) as u64 | (1u64 << 63))
}

/// Inverse of [`f64_to_ord64`] (`bpath::queue::ord64_to_f64`).
#[allow(dead_code)]
#[inline(always)]
pub(crate) fn ord64_to_f64(o: u64) -> f64 {
    f64::from_bits(o ^ (((!(o as i64)) >> 63) as u64 | (1u64 << 63)))
}

/// Fast total-order key for non-negative finite IEEE-754 doubles (`>= 0.0`), canonicalizing `-0.0`.
#[allow(dead_code)]
#[inline(always)]
pub(crate) fn pos_f64_to_ord64(x: f64) -> u64 {
    (x + 0.0).to_bits()
}

/// Branchless SWAR IEEE-754 total-order bijection (`f32 -> u32`) for signed floats
/// (`bpath::compact` `f32` key mapping).
#[allow(dead_code)]
#[inline(always)]
pub(crate) fn f32_to_ord32(x: f32) -> u32 {
    let u = (x + 0.0).to_bits();
    u ^ (((u as i32) >> 31) as u32 | (1u32 << 31))
}

/// Inverse of [`f32_to_ord32`].
#[allow(dead_code)]
#[inline(always)]
pub(crate) fn ord32_to_f32(o: u32) -> f32 {
    f32::from_bits(o ^ (((!(o as i32)) >> 31) as u32 | (1u32 << 31)))
}

/// Canonical `u64` key for signed `i64` preserving strict `<` under unsigned `u64` ordering.
#[allow(dead_code)]
#[inline(always)]
pub(crate) const fn i64_to_ord64(x: i64) -> u64 {
    (x as u64) ^ (1u64 << 63)
}

/// Inverse of [`i64_to_ord64`].
#[allow(dead_code)]
#[inline(always)]
pub(crate) const fn ord64_to_i64(o: u64) -> i64 {
    (o ^ (1u64 << 63)) as i64
}

/// O(1)-reset generation-stamped membership table (`bpath::workspace::GenStamp`, `0.2.1`).
///
/// Each call to [`GenStamp::next`] increments a 32-bit generation counter
/// instead of zeroing the backing `Vec<u32>`, clearing only once every
/// `u32::MAX` generations and never resetting `cur` on resize (avoiding
/// generation collisions with prior stamps in `0..old_len`).
#[derive(Debug, Clone, Default)]
pub(crate) struct GenStamp {
    stamp: Vec<u32>,
    cur: u32,
}

impl GenStamp {
    /// Start a new generation covering at least `n` indices in O(1) amortized time.
    #[inline]
    pub(crate) fn next(&mut self, n: usize) -> u32 {
        if self.stamp.len() < n {
            self.stamp.resize(n, 0);
        }
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            self.stamp.fill(0);
            self.cur = 1;
        }
        self.cur
    }

    /// Return `true` if `idx` is already stamped in generation `gen_id`.
    #[allow(dead_code)]
    #[inline(always)]
    pub(crate) fn is_stamped(&self, idx: usize, gen_id: u32) -> bool {
        self.stamp.get(idx).copied() == Some(gen_id)
    }

    #[cold]
    #[inline(never)]
    fn grow_for(&mut self, idx: usize) {
        let new_len = idx
            .checked_add(1)
            .and_then(usize::checked_next_power_of_two)
            .unwrap_or(idx.saturating_add(1))
            .max(64);
        self.stamp.resize(new_len, 0);
    }

    /// Stamp `idx` in generation `gen_id`, auto-growing capacity if `idx >= len`.
    ///
    /// Returns `true` if `idx` was **not** yet stamped (newly visited), or
    /// `false` if it was already stamped in this generation.
    #[inline(always)]
    pub(crate) fn mark(&mut self, idx: usize, gen_id: u32) -> bool {
        if idx >= self.stamp.len() {
            self.grow_for(idx);
        }
        // SAFETY: `grow_for` guarantees `idx < self.stamp.len()`.
        let slot = unsafe { self.stamp.get_unchecked_mut(idx) };
        if *slot == gen_id {
            return false;
        }
        *slot = gen_id;
        true
    }
}

/// Generation-stamped 64-bit SWAR table `(epoch_u32 << 32) | pos_u32` for $O(1)$-reset
/// in-place deduplication without `O(cap)` `memset` (`tanukijson::bpath_prim::GenPosTable`).
#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub(crate) struct GenPosTable {
    entries: Vec<u64>,
    cur: u32,
}

#[allow(dead_code)]
impl GenPosTable {
    #[inline]
    pub(crate) fn begin(&mut self, cap_pow2: usize) -> u32 {
        debug_assert!(cap_pow2.is_power_of_two());
        if self.entries.len() < cap_pow2 {
            self.entries.resize(cap_pow2, 0);
        }
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            self.entries.fill(0);
            self.cur = 1;
        }
        self.cur
    }

    #[inline(always)]
    pub(crate) fn entries_mut(&mut self) -> &mut [u64] {
        &mut self.entries
    }
}

/// Inline-first buffer storing up to `N` elements on the stack and spilling
/// transparently to a heap `Vec<T>` only if length exceeds `N`.
///
/// Distilled from `tanukijson::bpath_prim::SmallBuf` / `bpath-rs` inline
/// scratch buffers to eliminate per-call and per-backtrack heap allocations.
pub(crate) enum SmallBuf<T, const N: usize> {
    Inline {
        buf: [MaybeUninit<T>; N],
        len: usize,
    },
    Heap(Vec<T>),
}

impl<T, const N: usize> SmallBuf<T, N> {
    /// Create an empty inline buffer (zero heap allocations).
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Self::Inline {
            buf: [const { MaybeUninit::uninit() }; N],
            len: 0,
        }
    }

    /// Create an empty buffer pre-allocated on the heap only when `cap > N`.
    #[inline]
    pub(crate) fn with_capacity(cap: usize) -> Self {
        if cap <= N {
            Self::new()
        } else {
            Self::Heap(Vec::with_capacity(cap))
        }
    }

    /// Create a buffer of length `len` filled with `value` (`Inline` when `len <= N`).
    #[inline(always)]
    pub(crate) fn filled(len: usize, value: T) -> Self
    where
        T: Copy,
    {
        if len <= N {
            Self::Inline {
                buf: [MaybeUninit::new(value); N],
                len,
            }
        } else {
            Self::Heap(vec![value; len])
        }
    }

    /// Number of elements stored.
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Inline { len, .. } => *len,
            Self::Heap(v) => v.len(),
        }
    }

    /// Whether the buffer contains no elements.
    #[allow(dead_code)]
    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrow stored elements as a contiguous slice.
    #[inline(always)]
    pub(crate) fn as_slice(&self) -> &[T] {
        match self {
            Self::Inline { buf, len } => {
                // SAFETY: Elements `0..*len` are initialized and `*len <= N`.
                unsafe { core::slice::from_raw_parts(buf.as_ptr() as *const T, *len) }
            }
            Self::Heap(v) => v.as_slice(),
        }
    }

    /// Mutably borrow stored elements as a contiguous slice.
    #[inline(always)]
    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        match self {
            Self::Inline { buf, len } => {
                // SAFETY: Elements `0..*len` are initialized and `*len <= N`.
                unsafe { core::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut T, *len) }
            }
            Self::Heap(v) => v.as_mut_slice(),
        }
    }

    #[cold]
    #[inline(never)]
    fn spill_and_push(&mut self, item: T) {
        let mut vec = Vec::with_capacity((N * 2).max(N + 1));
        if let Self::Inline { buf, len } = self {
            let count = *len;
            *len = 0;
            // SAFETY: Elements `0..count` are initialized; reading them out and
            // setting `*len = 0` transfers ownership into `vec` without double-drop.
            unsafe {
                ptr::copy_nonoverlapping(buf.as_ptr() as *const T, vec.as_mut_ptr(), count);
                vec.set_len(count);
            }
        }
        vec.push(item);
        *self = Self::Heap(vec);
    }

    /// Append one element, spilling to the heap only if `len == N`.
    #[inline(always)]
    pub(crate) fn push(&mut self, item: T) {
        match self {
            Self::Inline { buf, len } if *len < N => {
                // SAFETY: `*len < N` guarantees `buf[*len]` is in bounds.
                unsafe {
                    buf.get_unchecked_mut(*len).write(item);
                }
                *len += 1;
            }
            Self::Inline { .. } => self.spill_and_push(item),
            Self::Heap(v) => fast_vec_push(v, item),
        }
    }

    /// Remove and return the last element, if any.
    #[allow(dead_code)]
    #[inline(always)]
    pub(crate) fn pop(&mut self) -> Option<T> {
        match self {
            Self::Inline { buf, len } => {
                if *len == 0 {
                    return None;
                }
                *len -= 1;
                // SAFETY: Element at the new `*len` was initialized and is no
                // longer tracked as part of `0..*len`.
                Some(unsafe { buf.get_unchecked(*len).assume_init_read() })
            }
            Self::Heap(v) => v.pop(),
        }
    }

    /// Remove all elements, dropping them in place when `T` needs drop.
    #[allow(dead_code)]
    #[inline]
    pub(crate) fn clear(&mut self) {
        match self {
            Self::Inline { buf, len } => {
                let count = *len;
                *len = 0;
                if core::mem::needs_drop::<T>() && count > 0 {
                    // SAFETY: Elements `0..count` were initialized and `*len` is
                    // now 0 so they will not be dropped again even if a destructor panics.
                    unsafe {
                        ptr::drop_in_place(ptr::slice_from_raw_parts_mut(
                            buf.as_mut_ptr() as *mut T,
                            count,
                        ));
                    }
                }
            }
            Self::Heap(v) => v.clear(),
        }
    }

    /// Shorten the buffer to `new_len`, dropping excess elements when `T` needs drop.
    #[allow(dead_code)]
    #[inline]
    pub(crate) fn truncate(&mut self, new_len: usize) {
        match self {
            Self::Inline { buf, len } => {
                if new_len < *len {
                    let old_len = *len;
                    *len = new_len;
                    if core::mem::needs_drop::<T>() {
                        // SAFETY: Elements `new_len..old_len` were initialized and
                        // are now outside `0..*len`.
                        unsafe {
                            ptr::drop_in_place(ptr::slice_from_raw_parts_mut(
                                (buf.as_mut_ptr() as *mut T).add(new_len),
                                old_len - new_len,
                            ));
                        }
                    }
                }
            }
            Self::Heap(v) => v.truncate(new_len),
        }
    }

    #[cold]
    #[inline(never)]
    fn resize_spill(&mut self, new_len: usize, value: T)
    where
        T: Clone,
    {
        let mut vec = Vec::with_capacity(new_len);
        if let Self::Inline { buf, len } = self {
            let count = *len;
            *len = 0;
            // SAFETY: Moves `0..count` initialized items into `vec`.
            unsafe {
                ptr::copy_nonoverlapping(buf.as_ptr() as *const T, vec.as_mut_ptr(), count);
                vec.set_len(count);
            }
        }
        vec.resize(new_len, value);
        *self = Self::Heap(vec);
    }

    /// Resize the buffer to `new_len`, filling new slots with clones of `value`.
    #[inline]
    pub(crate) fn resize(&mut self, new_len: usize, value: T)
    where
        T: Clone,
    {
        let cur = self.len();
        if new_len <= cur {
            self.truncate(new_len);
            return;
        }
        match self {
            Self::Inline { buf, len } if new_len <= N => {
                while *len < new_len {
                    // Increment `*len` after each write so a panic in `T::clone`
                    // drops every element initialized so far (zero leaks).
                    buf[*len].write(value.clone());
                    *len += 1;
                }
            }
            Self::Inline { .. } => self.resize_spill(new_len, value),
            Self::Heap(v) => v.resize(new_len, value),
        }
    }

    /// Construct a `SmallBuf` by cloning all items from `slice`.
    #[allow(dead_code)]
    #[inline]
    pub(crate) fn from_slice(slice: &[T]) -> Self
    where
        T: Clone,
    {
        if slice.len() <= N {
            let mut out = Self::new();
            for src in slice {
                out.push(src.clone());
            }
            out
        } else {
            Self::Heap(slice.to_vec())
        }
    }

    /// Convert into an owned `Vec<T>`, reusing the heap allocation if already spilled.
    #[inline]
    pub(crate) fn into_vec(mut self) -> Vec<T> {
        match &mut self {
            Self::Inline { buf, len } => {
                let count = *len;
                *len = 0;
                let mut vec = Vec::with_capacity(count);
                // SAFETY: Moves `0..count` initialized elements into `vec`;
                // `*len = 0` prevents `Drop` on `self` from dropping them again.
                unsafe {
                    ptr::copy_nonoverlapping(buf.as_ptr() as *const T, vec.as_mut_ptr(), count);
                    vec.set_len(count);
                }
                vec
            }
            Self::Heap(v) => core::mem::take(v),
        }
    }
}

impl<T, const N: usize> Default for SmallBuf<T, N> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Drop for SmallBuf<T, N> {
    #[inline]
    fn drop(&mut self) {
        if let Self::Inline { buf, len } = self {
            let count = *len;
            *len = 0;
            if core::mem::needs_drop::<T>() && count > 0 {
                // SAFETY: Elements `0..count` are initialized and owned by `self`.
                unsafe {
                    ptr::drop_in_place(ptr::slice_from_raw_parts_mut(
                        buf.as_mut_ptr() as *mut T,
                        count,
                    ));
                }
            }
        }
    }
}

impl<T: Clone, const N: usize> Clone for SmallBuf<T, N> {
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Self::Inline { buf, len } => {
                // SAFETY: Elements `0..*len` are initialized.
                let slice = unsafe { core::slice::from_raw_parts(buf.as_ptr() as *const T, *len) };
                let mut out = Self::new();
                for src in slice {
                    out.push(src.clone());
                }
                out
            }
            Self::Heap(v) => Self::Heap(v.clone()),
        }
    }
}

impl<T, const N: usize> Deref for SmallBuf<T, N> {
    type Target = [T];

    #[inline(always)]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T, const N: usize> DerefMut for SmallBuf<T, N> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a SmallBuf<T, N> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a mut SmallBuf<T, N> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;

    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for SmallBuf<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl<T: PartialEq, const N: usize> PartialEq for SmallBuf<T, N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq, const N: usize> Eq for SmallBuf<T, N> {}

impl<T, const N: usize> FromIterator<T> for SmallBuf<T, N> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let (lower, _) = iter.size_hint();
        let mut out = Self::with_capacity(lower);
        for item in iter {
            out.push(item);
        }
        out
    }
}

/// `Dial2`-style flat 64-bit SWAR linked-list arena `(next_u32 << 32) | payload_u32`
/// (`bpath::queue::Dial2` / `tanukijson::bpath_prim::SwarBucketArena`).
///
/// Groups `u32` payloads into `num_buckets` FIFO chains inside one contiguous `Vec<u64>`,
/// eliminating per-bucket `Vec` heap allocations.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct SwarBucketArena {
    heads: Vec<u32>,
    tails: Vec<u32>,
    /// Packed `(next_u32 << 32) | payload_u32`; slot 0 is the NIL sentinel.
    nodes: Vec<u64>,
}

impl Default for SwarBucketArena {
    fn default() -> Self {
        Self {
            heads: Vec::new(),
            tails: Vec::new(),
            nodes: vec![0],
        }
    }
}

#[allow(dead_code)]
impl SwarBucketArena {
    pub(crate) fn with_buckets(num_buckets: usize, expected_items: usize) -> Self {
        let mut nodes = Vec::with_capacity(expected_items.saturating_add(1));
        nodes.push(0);
        Self {
            heads: vec![0u32; num_buckets],
            tails: vec![0u32; num_buckets],
            nodes,
        }
    }

    /// Ensure bucket `b` exists and append `payload` in FIFO order ($O(1)$ amortized).
    #[inline(always)]
    pub(crate) fn push_fifo(&mut self, b: usize, payload: u32) {
        if self.nodes.is_empty() {
            self.nodes.push(0);
        }
        if b >= self.heads.len() {
            let new_len = b + 1;
            self.heads.resize(new_len, 0);
            self.tails.resize(new_len, 0);
        }
        debug_assert!(self.nodes.len() < u32::MAX as usize);
        let id = self.nodes.len() as u32;
        fast_vec_push(&mut self.nodes, u64::from(payload));
        let tail = unsafe { *self.tails.get_unchecked(b) };
        if tail == 0 {
            unsafe {
                *self.heads.get_unchecked_mut(b) = id;
                *self.tails.get_unchecked_mut(b) = id;
            }
        } else {
            unsafe {
                let prev = self.nodes.get_unchecked_mut(tail as usize);
                *prev = (*prev & 0xFFFF_FFFF) | (u64::from(id) << 32);
                *self.tails.get_unchecked_mut(b) = id;
            }
        }
    }

    #[inline(always)]
    pub(crate) fn iter_bucket(&self, b: usize) -> SwarBucketIter<'_> {
        let cur = self.heads.get(b).copied().unwrap_or(0);
        SwarBucketIter {
            nodes: &self.nodes,
            cur,
        }
    }

    #[inline(always)]
    pub(crate) fn is_bucket_empty(&self, b: usize) -> bool {
        self.heads.get(b).copied().unwrap_or(0) == 0
    }
}

#[allow(dead_code)]
pub(crate) struct SwarBucketIter<'a> {
    nodes: &'a [u64],
    cur: u32,
}

impl Iterator for SwarBucketIter<'_> {
    type Item = u32;

    #[inline(always)]
    fn next(&mut self) -> Option<u32> {
        if self.cur == 0 {
            return None;
        }
        let w = unsafe { *self.nodes.get_unchecked(self.cur as usize) };
        self.cur = (w >> 32) as u32;
        Some(w as u32)
    }
}

/// Structure-of-Arrays 4-ary comparison min-heap (`bpath::queue::Heap4`) over `u64` ordered keys
/// with branchless 2-level SWAR `min4_u64` 4-child minimum selection.
#[derive(Clone, Debug)]
pub(crate) struct Heap4<V> {
    keys: Vec<u64>,
    vals: Vec<V>,
}

impl<V> Default for Heap4<V> {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            vals: Vec::new(),
        }
    }
}

#[allow(dead_code)]
impl<V> Heap4<V> {
    pub(crate) fn with_capacity(cap: usize) -> Self {
        Self {
            keys: Vec::with_capacity(cap),
            vals: Vec::with_capacity(cap),
        }
    }

    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.keys.len()
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    #[inline(always)]
    pub(crate) fn peek_key(&self) -> Option<u64> {
        self.keys.first().copied()
    }

    /// Consume the heap into its underlying unordered values vector in $O(1)$.
    #[inline(always)]
    pub(crate) fn into_values(self) -> Vec<V> {
        self.vals
    }

    #[inline(always)]
    pub(crate) fn push(&mut self, key: u64, val: V) {
        let mut idx = self.keys.len();
        fast_vec_push(&mut self.keys, key);
        fast_vec_push(&mut self.vals, val);
        unsafe {
            let kp = self.keys.as_mut_ptr();
            let vp = self.vals.as_mut_ptr();
            let hole_val = ptr::read(vp.add(idx));
            while idx > 0 {
                let p = (idx - 1) >> 2;
                let pk = *kp.add(p);
                if pk <= key {
                    break;
                }
                *kp.add(idx) = pk;
                ptr::copy_nonoverlapping(vp.add(p), vp.add(idx), 1);
                idx = p;
            }
            *kp.add(idx) = key;
            ptr::write(vp.add(idx), hole_val);
        }
    }

    /// Replace the root (minimum) with `(key, val)` and sift down in one pass (Top-$K$ hot path).
    #[inline(always)]
    pub(crate) fn replace_root(&mut self, key: u64, val: V) {
        debug_assert!(!self.keys.is_empty());
        // Read out the old root before sifting so `self.vals` is restored to a
        // fully initialized state BEFORE `drop(old)` runs — preventing double-drop
        // UB if `V::drop` panics.
        let old = unsafe {
            let old = ptr::read(self.vals.as_ptr());
            self.sift_down_hole(0, key, val);
            old
        };
        drop(old);
    }

    #[inline(always)]
    pub(crate) fn pop(&mut self) -> Option<(u64, V)> {
        if self.keys.is_empty() {
            return None;
        }
        unsafe {
            let min_k = *self.keys.get_unchecked(0);
            let last_k = self.keys.pop().unwrap_unchecked();
            let last_v = self.vals.pop().unwrap_unchecked();
            if self.keys.is_empty() {
                return Some((min_k, last_v));
            }
            let min_v = ptr::read(self.vals.as_ptr());
            self.sift_down_hole(0, last_k, last_v);
            Some((min_k, min_v))
        }
    }

    /// Sift `(key, val)` down from an uninitialized value slot at `idx`.
    #[inline(always)]
    unsafe fn sift_down_hole(&mut self, mut idx: usize, key: u64, val: V) {
        let nlen = self.keys.len();
        let kp = self.keys.as_mut_ptr();
        let vp = self.vals.as_mut_ptr();
        unsafe {
            while (idx << 2) + 1 < nlen {
                let c1 = (idx << 2) + 1;
                let (best, best_k) = if c1 + 3 < nlen {
                    min4_u64(kp.add(c1), c1)
                } else {
                    let mut b = c1;
                    let mut bk = *kp.add(c1);
                    let mut j = c1 + 1;
                    while j < nlen {
                        let ck = *kp.add(j);
                        if ck < bk {
                            bk = ck;
                            b = j;
                        }
                        j += 1;
                    }
                    (b, bk)
                };
                if key <= best_k {
                    break;
                }
                *kp.add(idx) = best_k;
                ptr::copy_nonoverlapping(vp.add(best), vp.add(idx), 1);
                idx = best;
            }
            *kp.add(idx) = key;
            ptr::write(vp.add(idx), val);
        }
    }

    /// Push into a bounded Top-$K$ max-keeping min-heap (retains the $K$ items with largest `u64` keys).
    #[inline(always)]
    pub(crate) fn push_top_k(&mut self, k: usize, key: u64, val: V) {
        if k == 0 {
            return;
        }
        if self.keys.len() < k {
            self.push(key, val);
        } else if key > unsafe { *self.keys.get_unchecked(0) } {
            self.replace_root(key, val);
        }
    }
}

#[inline(always)]
unsafe fn min4_u64(ptr: *const u64, c1: usize) -> (usize, u64) {
    // Branchless 2-level SWAR tournament (compiles to 3 cmov pairs on x86_64/aarch64 with zero
    // GP->XMM domain crossing, matching `bpath::queue::Heap4`).
    unsafe {
        let (d0, d1, d2, d3) = (*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3));
        let (b01, m01) = if d1 < d0 { (c1 + 1, d1) } else { (c1, d0) };
        let (b23, m23) = if d3 < d2 { (c1 + 3, d3) } else { (c1 + 2, d2) };
        if m23 < m01 { (b23, m23) } else { (b01, m01) }
    }
}

/// Exact $O(m)$ Monge shortest-path DAG coalescer for sorted byte extents `(start, end)`
/// (`tanukijson::bpath_prim::coalesce_extents_dag`).
#[allow(dead_code)]
pub(crate) fn coalesce_extents_dag(
    extents: &[(u64, u64)],
    alpha_gap: u64,
    max_unit: u64,
) -> Vec<(usize, usize)> {
    let m = extents.len();
    if m == 0 {
        return Vec::new();
    }
    let mut groups = Vec::new();
    let mut run_start = 0usize;
    while run_start < m {
        let mut run_end = run_start + 1;
        let mut cur_max_end = extents[run_start].1;
        while run_end < m {
            let (s, e) = extents[run_end];
            if s < extents[run_end - 1].0 || s.saturating_sub(cur_max_end) > alpha_gap {
                break;
            }
            cur_max_end = cur_max_end.max(e);
            run_end += 1;
        }
        let len = run_end - run_start;
        if len == 1 || extents[run_end - 1].1.saturating_sub(extents[run_start].0) <= max_unit {
            groups.push((run_start, run_end));
            run_start = run_end;
            continue;
        }
        let mut dp = vec![0u128; len + 1];
        let mut prev = vec![0usize; len + 1];
        let mut pref_end = vec![0u64; len + 1];
        for t in 0..len {
            pref_end[t + 1] = pref_end[t].max(extents[run_start + t].1);
        }
        let mut dq: VecDeque<(usize, i128)> = VecDeque::with_capacity(len.min(64));
        dq.push_back((0, -(extents[run_start].0 as i128)));
        for j in 1..=len {
            let end_j = pref_end[j];
            while let Some(&(i, _)) = dq.front() {
                if i + 1 < j && end_j.saturating_sub(extents[run_start + i].0) > max_unit {
                    dq.pop_front();
                } else {
                    break;
                }
            }
            let (best_i, best_val) = dq.front().copied().unwrap_or((
                j - 1,
                dp[j - 1] as i128 - extents[run_start + j - 1].0 as i128,
            ));
            let cost = (best_val + (end_j as i128) + (alpha_gap as i128)).max(0) as u128;
            dp[j] = cost;
            prev[j] = best_i;
            if j < len {
                let key_j = dp[j] as i128 - extents[run_start + j].0 as i128;
                while let Some(&(_, back_val)) = dq.back() {
                    if back_val >= key_j {
                        dq.pop_back();
                    } else {
                        break;
                    }
                }
                dq.push_back((j, key_j));
            }
        }
        let base_len = groups.len();
        let mut cur = len;
        while cur > 0 {
            let p = prev[cur];
            groups.push((run_start + p, run_start + cur));
            cur = p;
        }
        groups[base_len..].reverse();
        run_start = run_end;
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::rc::Rc;
    use core::cell::Cell;

    #[test]
    fn f64_f32_i64_ord_bijections_preserve_total_order_and_roundtrip() {
        let samples = [
            f64::NEG_INFINITY,
            -1e300,
            -100.5,
            -1.0,
            -1e-300,
            -0.0,
            0.0,
            1e-300,
            1.0,
            100.5,
            1e300,
            f64::INFINITY,
        ];
        let keys: Vec<u64> = samples.iter().copied().map(f64_to_ord64).collect();
        for w in keys.windows(2) {
            assert!(w[0] <= w[1], "order violated: {} > {}", w[0], w[1]);
        }
        assert_eq!(f64_to_ord64(-0.0), f64_to_ord64(0.0));
        assert_eq!(pos_f64_to_ord64(-0.0), pos_f64_to_ord64(0.0));
        for &x in &samples {
            if x != 0.0 {
                assert_eq!(ord64_to_f64(f64_to_ord64(x)).to_bits(), x.to_bits());
            } else {
                assert_eq!(ord64_to_f64(f64_to_ord64(x)), 0.0);
            }
        }

        let f32_samples = [f32::NEG_INFINITY, -12.5, -0.0, 0.0, 3.25, f32::INFINITY];
        for w in f32_samples.windows(2) {
            assert!(f32_to_ord32(w[0]) <= f32_to_ord32(w[1]));
            assert_eq!(ord32_to_f32(f32_to_ord32(w[0])), if w[0] == 0.0 { 0.0 } else { w[0] });
        }

        let i64_samples = [i64::MIN, -999, -1, 0, 1, 999, i64::MAX];
        for w in i64_samples.windows(2) {
            assert!(i64_to_ord64(w[0]) < i64_to_ord64(w[1]));
            assert_eq!(ord64_to_i64(i64_to_ord64(w[0])), w[0]);
        }
        assert_eq!(ord64_to_i64(i64_to_ord64(i64::MAX)), i64::MAX);
    }

    #[test]
    fn gen_stamp_o1_resets_wraparound_and_dynamic_grow() {
        let mut gs = GenStamp::default();
        let g1 = gs.next(16);
        assert!(gs.mark(3, g1));
        assert!(!gs.mark(3, g1));
        assert!(gs.is_stamped(3, g1));
        assert!(!gs.is_stamped(4, g1));

        // Out-of-bounds index dynamically grows backing table and records stamp.
        assert!(gs.mark(200, g1));
        assert!(!gs.mark(200, g1));
        assert!(gs.is_stamped(200, g1));

        let g2 = gs.next(16);
        assert!(!gs.is_stamped(3, g2));
        assert!(!gs.is_stamped(200, g2));
        assert!(gs.mark(3, g2));

        // Simulate u32::MAX wraparound cleanly.
        gs.cur = u32::MAX;
        let g3 = gs.next(16);
        assert_eq!(g3, 1);
        assert!(!gs.is_stamped(3, g3));
        assert!(gs.mark(3, g3));
        // Growing the backing stamp table must not reset `cur` to 0 and
        // collide with existing generation-1 stamps in `0..old_len`
        // (`bpath` 0.2.1 `next_gen` fix).
        let g4 = gs.next(512);
        assert_ne!(g4, g3);
        assert!(!gs.is_stamped(3, g4));
        assert!(gs.mark(3, g4));
        assert!(gs.mark(511, g4));
    }

    #[test]
    fn small_buf_inline_spill_filled_clone_resize_and_drop_exact() {
        #[derive(Clone)]
        struct Tracked(Rc<Cell<usize>>);
        impl Drop for Tracked {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }

        let drops = Rc::new(Cell::new(0));
        {
            let mut b: SmallBuf<Tracked, 4> = SmallBuf::new();
            for _ in 0..4 {
                b.push(Tracked(drops.clone()));
            }
            assert!(matches!(b, SmallBuf::Inline { .. }));
            let c = b.clone();
            assert!(matches!(c, SmallBuf::Inline { .. }));
            drop(c);
            assert_eq!(drops.get(), 4);

            // Spill to heap on 5th push.
            b.push(Tracked(drops.clone()));
            assert!(matches!(b, SmallBuf::Heap(_)));
            assert_eq!(b.len(), 5);
            let popped = b.pop().unwrap();
            drop(popped);
            assert_eq!(drops.get(), 5);
            b.truncate(2);
            assert_eq!(drops.get(), 7);
        }
        assert_eq!(drops.get(), 9);

        let f_in: SmallBuf<u32, 8> = SmallBuf::filled(6, 0xDEAD_BEEF);
        assert!(matches!(f_in, SmallBuf::Inline { .. }));
        assert_eq!(f_in.as_slice(), &[0xDEAD_BEEF; 6]);
        let f_hp: SmallBuf<u32, 4> = SmallBuf::filled(6, 7);
        assert!(matches!(f_hp, SmallBuf::Heap(_)));
        assert_eq!(f_hp.as_slice(), &[7; 6]);
    }

    #[test]
    fn small_buf_resize_and_into_vec() {
        let mut b: SmallBuf<Option<usize>, 8> = SmallBuf::new();
        b.resize(6, None);
        assert!(matches!(b, SmallBuf::Inline { .. }));
        b[0] = Some(10);
        b[5] = Some(50);
        b.resize(12, None);
        assert!(matches!(b, SmallBuf::Heap(_)));
        assert_eq!(b[0], Some(10));
        assert_eq!(b[5], Some(50));
        assert_eq!(b[11], None);
        let v = b.into_vec();
        assert_eq!(v.len(), 12);
        assert_eq!(v[5], Some(50));
    }

    #[test]
    fn fast_vec_push_extend_heap4_swar_buckets_and_dag_coalesce() {
        let mut v = Vec::new();
        for i in 0..1024usize {
            fast_vec_push(&mut v, i);
        }
        assert_eq!(v.len(), 1024);
        assert_eq!(v[0], 0);
        assert_eq!(v[1023], 1023);

        let mut s = String::new();
        fast_push_str(&mut s, "bpath ");
        fast_push_str(&mut s, "0.2.1");
        assert_eq!(s, "bpath 0.2.1");

        // Verify Heap4 Drop safety with non-Copy String values in push_top_k & pop.
        let drops = Rc::new(Cell::new(0));
        struct DropItem(u64, Rc<Cell<usize>>);
        impl Drop for DropItem {
            fn drop(&mut self) {
                self.1.set(self.1.get() + 1);
            }
        }
        let mut h = Heap4::with_capacity(4);
        let inputs = [10u64, 50, 20, 90, 30, 70, 5, 100, 60, 80, 40, 110];
        for &k in &inputs {
            h.push_top_k(3, k, DropItem(k, drops.clone()));
        }
        let mut top = Vec::new();
        while let Some((k, item)) = h.pop() {
            assert_eq!(k, item.0);
            top.push(k);
        }
        assert_eq!(top, vec![90, 100, 110]);
        assert_eq!(drops.get(), inputs.len());

        let mut arena = SwarBucketArena::with_buckets(4, 8);
        arena.push_fifo(2, 10);
        arena.push_fifo(0, 20);
        arena.push_fifo(2, 30);
        assert_eq!(arena.iter_bucket(2).collect::<Vec<_>>(), vec![10, 30]);
        assert_eq!(arena.iter_bucket(0).collect::<Vec<_>>(), vec![20]);
        assert!(arena.is_bucket_empty(1));

        // Default-constructed SwarBucketArena preserves the slot-0 NIL sentinel.
        let mut def_arena = SwarBucketArena::default();
        def_arena.push_fifo(0, 77);
        assert!(!def_arena.is_bucket_empty(0));
        assert_eq!(def_arena.iter_bucket(0).collect::<Vec<_>>(), vec![77]);

        let ext = [(0, 40), (50, 90), (100, 140), (150, 190)];
        assert_eq!(coalesce_extents_dag(&ext, 30, 100), vec![(0, 2), (2, 4)]);
    }

    #[cfg(feature = "std")]
    #[test]
    fn heap4_replace_root_and_small_buf_clone_are_unwind_safe() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // 1. Heap4::replace_root: a panic in `V::drop` must NEVER double-drop any element.
        static HEAP_DROPS: AtomicUsize = AtomicUsize::new(0);
        struct BombDrop {
            id: u64,
            explode: bool,
        }
        impl Drop for BombDrop {
            fn drop(&mut self) {
                HEAP_DROPS.fetch_add(1, Ordering::SeqCst);
                if self.explode {
                    panic!("drop bomb {}", self.id);
                }
            }
        }
        HEAP_DROPS.store(0, Ordering::SeqCst);
        let res = std::panic::catch_unwind(|| {
            let mut h = Heap4::with_capacity(2);
            h.push(1, BombDrop { id: 1, explode: true });
            h.push(5, BombDrop { id: 5, explode: false });
            h.replace_root(10, BombDrop { id: 10, explode: false });
        });
        assert!(res.is_err());
        // Exactly 3 items created (id 1, 5, 10) -> must be dropped exactly 3 times (no double-drop!).
        assert_eq!(HEAP_DROPS.load(Ordering::SeqCst), 3);

        // 2. SmallBuf::clone: a panic mid-clone must drop all already-cloned elements (zero leaks).
        static CLONE_DROPS: AtomicUsize = AtomicUsize::new(0);
        static CLONE_COUNT: AtomicUsize = AtomicUsize::new(0);
        struct BombClone;
        impl Clone for BombClone {
            fn clone(&self) -> Self {
                let n = CLONE_COUNT.fetch_add(1, Ordering::SeqCst);
                if n == 2 {
                    panic!("clone bomb");
                }
                BombClone
            }
        }
        impl Drop for BombClone {
            fn drop(&mut self) {
                CLONE_DROPS.fetch_add(1, Ordering::SeqCst);
            }
        }
        CLONE_DROPS.store(0, Ordering::SeqCst);
        CLONE_COUNT.store(0, Ordering::SeqCst);
        let mut sb: SmallBuf<BombClone, 4> = SmallBuf::new();
        sb.push(BombClone);
        sb.push(BombClone);
        sb.push(BombClone);
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = sb.clone();
        }));
        assert!(res.is_err());
        // 2 clones succeeded before the 3rd panicked -> both must have been dropped on unwind.
        assert_eq!(CLONE_DROPS.load(Ordering::SeqCst), 2);
        drop(sb);
        assert_eq!(CLONE_DROPS.load(Ordering::SeqCst), 5);
    }
}
