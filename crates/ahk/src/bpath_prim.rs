//! `#![no_std]` zero-dependency performance primitives distilled from `bpath-rs`
//! (`0.2.0`) and `tanukijson` (`0.6.0`).
//!
//! All types in this module work under `#![no_std]` + `alloc` with zero
//! external dependencies, keeping `crates/ahk` portable to bare-metal targets
//! such as `x86_64-unknown-none`.

use alloc::vec::Vec;
use core::fmt;
use core::mem::MaybeUninit;
use core::ops::{Deref, DerefMut};
use core::ptr;

/// Cold reallocation path kept out-of-line so hot push loops stay compact and
/// register-light (`bpath-rs::queue::push_grow`).
#[cold]
#[inline(never)]
fn push_grow<T>(v: &mut Vec<T>, item: T) {
    v.reserve(v.len().max(16));
    v.push(item);
}

/// Fast `Vec::push` whose growth path is marked `#[cold] #[inline(never)]`
/// (`bpath-rs::queue::fast_vec_push`).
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

/// Branchless SWAR IEEE-754 total-order bijection (`f64 -> u64`) for finite
/// and infinite doubles (`bpath-rs::queue::f64_to_ord64`).
///
/// Normalizes `-0.0` to `+0.0` so negative and positive zero sort identically.
#[inline(always)]
pub(crate) fn f64_to_ord64(x: f64) -> u64 {
    let u = (x + 0.0).to_bits();
    u ^ (((u as i64) >> 63) as u64 | (1u64 << 63))
}

/// Inverse of [`f64_to_ord64`] (`bpath-rs::queue::ord64_to_f64`).
#[allow(dead_code)]
#[inline(always)]
pub(crate) fn ord64_to_f64(o: u64) -> f64 {
    f64::from_bits(o ^ (((!(o as i64)) >> 63) as u64 | (1u64 << 63)))
}

/// O(1)-reset generation-stamped membership table (`bpath-rs::workspace::GenStamp`).
///
/// Each call to [`GenStamp::next`] increments a 32-bit generation counter
/// instead of zeroing the backing `Vec<u32>`, clearing only once every
/// `u32::MAX` generations or when growing capacity.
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
            self.cur = 0;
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

    /// Stamp `idx` in generation `gen_id`.
    ///
    /// Returns `true` if `idx` was **not** yet stamped (newly visited), or
    /// `false` if it was already stamped in this generation.
    #[inline(always)]
    pub(crate) fn mark(&mut self, idx: usize, gen_id: u32) -> bool {
        let Some(slot) = self.stamp.get_mut(idx) else {
            return true;
        };
        if *slot == gen_id {
            return false;
        }
        *slot = gen_id;
        true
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

    /// Remove all elements, dropping them in place.
    #[allow(dead_code)]
    #[inline]
    pub(crate) fn clear(&mut self) {
        match self {
            Self::Inline { buf, len } => {
                let count = *len;
                *len = 0;
                // SAFETY: Elements `0..count` were initialized and `*len` is
                // now 0 so they will not be dropped again even if a destructor panics.
                unsafe {
                    ptr::drop_in_place(ptr::slice_from_raw_parts_mut(
                        buf.as_mut_ptr() as *mut T,
                        count,
                    ));
                }
            }
            Self::Heap(v) => v.clear(),
        }
    }

    /// Shorten the buffer to `new_len`, dropping excess elements.
    #[allow(dead_code)]
    #[inline]
    pub(crate) fn truncate(&mut self, new_len: usize) {
        match self {
            Self::Inline { buf, len } => {
                if new_len < *len {
                    let old_len = *len;
                    *len = new_len;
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
            Self::Heap(v) => v.truncate(new_len),
        }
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
                for slot in &mut buf[*len..new_len] {
                    slot.write(value.clone());
                }
                *len = new_len;
            }
            Self::Inline { .. } => {
                let mut vec = Vec::with_capacity(new_len);
                if let Self::Inline { buf, len } = self {
                    let count = *len;
                    *len = 0;
                    // SAFETY: Moves `0..count` initialized items into `vec`.
                    unsafe {
                        ptr::copy_nonoverlapping(
                            buf.as_ptr() as *const T,
                            vec.as_mut_ptr(),
                            count,
                        );
                        vec.set_len(count);
                    }
                }
                vec.resize(new_len, value);
                *self = Self::Heap(vec);
            }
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
            let mut buf = [const { MaybeUninit::uninit() }; N];
            for (dst, src) in buf.iter_mut().zip(slice.iter()) {
                dst.write(src.clone());
            }
            Self::Inline {
                buf,
                len: slice.len(),
            }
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
            if count > 0 {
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
                let mut out = [const { MaybeUninit::uninit() }; N];
                // SAFETY: Elements `0..*len` are initialized.
                let slice = unsafe { core::slice::from_raw_parts(buf.as_ptr() as *const T, *len) };
                for (dst, src) in out.iter_mut().zip(slice.iter()) {
                    dst.write(src.clone());
                }
                Self::Inline {
                    buf: out,
                    len: *len,
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::rc::Rc;
    use core::cell::Cell;

    #[test]
    fn f64_ord64_preserves_total_order_and_roundtrips() {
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
        for &x in &samples {
            if x != 0.0 {
                assert_eq!(ord64_to_f64(f64_to_ord64(x)).to_bits(), x.to_bits());
            } else {
                assert_eq!(ord64_to_f64(f64_to_ord64(x)), 0.0);
            }
        }
    }

    #[test]
    fn gen_stamp_o1_resets_and_wraparound() {
        let mut gs = GenStamp::default();
        let g1 = gs.next(16);
        assert!(gs.mark(3, g1));
        assert!(!gs.mark(3, g1));
        assert!(gs.is_stamped(3, g1));
        assert!(!gs.is_stamped(4, g1));

        let g2 = gs.next(16);
        assert!(!gs.is_stamped(3, g2));
        assert!(gs.mark(3, g2));

        // Simulate u32::MAX wraparound cleanly.
        gs.cur = u32::MAX;
        let g3 = gs.next(16);
        assert_eq!(g3, 1);
        assert!(!gs.is_stamped(3, g3));
        assert!(gs.mark(3, g3));
    }

    #[test]
    fn small_buf_inline_spill_clone_resize_and_drop_exact() {
        struct Tracked(Rc<Cell<usize>>);
        impl Drop for Tracked {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        impl Clone for Tracked {
            fn clone(&self) -> Self {
                Self(self.0.clone())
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
    fn fast_vec_push_grows_accurately() {
        let mut v = Vec::new();
        for i in 0..1024usize {
            fast_vec_push(&mut v, i);
        }
        assert_eq!(v.len(), 1024);
        assert_eq!(v[0], 0);
        assert_eq!(v[1023], 1023);
    }
}
