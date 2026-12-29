//! The random number generator of the v1: the Mersenne Twister of
//! `mt19937ar-cok.cpp`, of the source of v1.1.37.02.
//!
//! The `Random` command of the v1 seeds it with `init_genrand` and reads
//! `genrand_int32`, `genrand_int31` and `genrand_real1` out of it, and
//! the `Sort` of the v1 gives every item one `genrand_int31` before it
//! sorts the items by that number.

const N: usize = 624;
const M: usize = 397;
const MATRIX_A: u32 = 0x9908_b0df;
const UMASK: u32 = 0x8000_0000;
const LMASK: u32 = 0x7fff_ffff;

/// The state of the Mersenne Twister of the v1.
pub(crate) struct TheRandomOfTheV1 {
    state: [u32; N],
    left: i32,
    index: usize,
    seeded: bool,
}

impl TheRandomOfTheV1 {
    /// A generator that has not been seeded yet.
    pub(crate) const fn new() -> Self {
        Self {
            state: [0; N],
            left: 1,
            index: 0,
            seeded: false,
        }
    }

    /// `init_genrand`: seed the state with a 32-bit number.
    pub(crate) fn seed(&mut self, seed: u32) {
        self.state[0] = seed;
        for at in 1..N {
            let previous = self.state[at - 1];
            self.state[at] = 1_812_433_253u32
                .wrapping_mul(previous ^ (previous >> 30))
                .wrapping_add(at as u32);
        }
        self.left = 1;
        self.seeded = true;
    }

    /// The next 32-bit number of the generator.
    ///
    /// The generator seeds itself from `the_time` the first time it is
    /// read when no `seed` came before, as the `GetTickCount` of the v1.
    fn next_int32(&mut self, the_time: impl FnOnce() -> u32) -> u32 {
        if !self.seeded {
            let seed = the_time();
            self.seed(seed);
        }
        self.left -= 1;
        if self.left == 0 {
            self.next_state();
        }
        let mut y = self.state[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    /// `genrand_int32`: the number on the `0..=0xFFFFFFFF` interval.
    pub(crate) fn int32(&mut self, the_time: impl FnOnce() -> u32) -> u32 {
        self.next_int32(the_time)
    }

    /// `genrand_int31`: the number on the `0..=0x7FFFFFFF` interval.
    pub(crate) fn int31(&mut self, the_time: impl FnOnce() -> u32) -> u32 {
        self.next_int32(the_time) >> 1
    }

    /// `genrand_real1`: the number on the closed `[0, 1]` interval.
    pub(crate) fn real1(&mut self, the_time: impl FnOnce() -> u32) -> f64 {
        self.next_int32(the_time) as f64 * (1.0 / 4_294_967_295.0)
    }

    fn next_state(&mut self) {
        self.left = N as i32;
        self.index = 0;
        let state = &mut self.state;
        let twist = |u: u32, v: u32| -> u32 {
            let mixed = (u & UMASK) | (v & LMASK);
            (mixed >> 1) ^ if v & 1 != 0 { MATRIX_A } else { 0 }
        };
        let mut p = 0usize;
        for _ in 0..N - M {
            let u = state[p];
            let v = state[p + 1];
            let far = state[p + M];
            state[p] = far ^ twist(u, v);
            p += 1;
        }
        for _ in 0..M - 1 {
            let u = state[p];
            let v = state[p + 1];
            let far = state[p - (N - M)];
            state[p] = far ^ twist(u, v);
            p += 1;
        }
        let u = state[p];
        let first = state[0];
        let far = state[p - (N - M)];
        state[p] = far ^ twist(u, first);
    }
}
