//! Shared by the test files. Each test file is its own program and uses only some of this.
#![allow(dead_code)]

/// A message written byte by byte. `payload_len` is taken as given, so it may disagree with
/// the bytes that follow.
pub fn raw(tag: u16, flags: u16, payload_len: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// A well-framed message: `payload_len` is the length of `payload`.
pub fn message(tag: u16, payload: &[u8]) -> Vec<u8> {
    raw(tag, 0, payload.len() as u32, payload)
}

/// `buf` with the `u32` at byte `at` replaced.
pub fn with_u32(buf: &[u8], at: usize, value: u32) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
    out
}

/// `buf` with the `f32` at byte `at` replaced.
pub fn with_f32(buf: &[u8], at: usize, value: f32) -> Vec<u8> {
    with_u32(buf, at, value.to_bits())
}

/// `buf` with the `f64` at byte `at` replaced.
pub fn with_f64(buf: &[u8], at: usize, value: f64) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
    out
}

/// `buf` with the `i64` at byte `at` replaced.
pub fn with_i64(buf: &[u8], at: usize, value: i64) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
    out
}

/// `buf` with the byte at `at` replaced.
pub fn with_u8(buf: &[u8], at: usize, value: u8) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[at] = value;
    out
}

/// `buf` with the flags of its first header replaced.
pub fn with_flags(buf: &[u8], flags: u16) -> Vec<u8> {
    let mut out = buf.to_vec();
    out[2..4].copy_from_slice(&flags.to_le_bytes());
    out
}

/// Every `f32` that is not a finite number.
pub const NOT_FINITE_F32: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

/// Every `f64` that is not a finite number.
pub const NOT_FINITE_F64: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

/// A small deterministic generator (xorshift64*), so a failure can be reproduced from its
/// seed. Not for anything but tests.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// A number in `0..n`. `n` must not be 0.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    pub fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    /// A finite `f32` from a mix of small values, fractions and extremes.
    pub fn f32(&mut self) -> f32 {
        match self.below(8) {
            0 => 0.0,
            1 => -0.0,
            2 => f32::MAX,
            3 => f32::MIN_POSITIVE,
            4 => -(self.below(100_000) as f32) / 8.0,
            _ => self.below(100_000) as f32 / 8.0,
        }
    }

    /// A finite `f64` from a mix of small values, fractions and extremes.
    pub fn f64(&mut self) -> f64 {
        match self.below(8) {
            0 => 0.0,
            1 => f64::MAX,
            2 => f64::MIN,
            3 => -(self.below(1_000_000) as f64) / 64.0,
            _ => self.below(1_000_000) as f64 / 64.0,
        }
    }

    /// A short string that mixes ASCII, multi-byte characters, quotes and control characters.
    pub fn string(&mut self) -> String {
        const CHARS: [char; 16] = [
            'a', 'Z', '0', '9', '.', ':', ' ', '"', '\\', '\n', '\0', 'é', '€', '日', '🙂',
            '\u{7f}',
        ];
        let len = self.below(20);
        (0..len).map(|_| self.pick(&CHARS)).collect()
    }
}
