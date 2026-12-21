//! What every kind of buffer shares: the message header, little-endian fields, padded
//! strings and the walk from one message to the next.

use crate::{DecodeError, HEADER_LEN};

/// Declares an enum whose values are numbers on the wire, with the conversion from a number
/// and the name the text dumps use.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $value:literal => $text:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum $name {
            $($(#[$variant_meta])* $variant = $value,)+
        }

        impl $name {
            /// The value that has this number on the wire, or `None` if none has.
            pub fn from_wire(value: u32) -> Option<Self> {
                match value {
                    $($value => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// A short lower-case name, as the text dumps print it.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }
    };
}
pub(crate) use wire_enum;

/// `len` rounded up to a multiple of 8.
pub(crate) fn pad8(len: usize) -> usize {
    (len + 7) & !7
}

/// Appends a header with `flags = 0`.
pub(crate) fn put_header(out: &mut Vec<u8>, tag: u16, payload_len: usize) {
    put_header_with_flags(out, tag, 0, payload_len);
}

/// As [`put_header`], with `flags` in the header.
pub(crate) fn put_header_with_flags(out: &mut Vec<u8>, tag: u16, flags: u16, payload_len: usize) {
    debug_assert!(payload_len & 7 == 0, "payload_len must be a multiple of 8");
    debug_assert!(
        u32::try_from(payload_len).is_ok(),
        "payload_len must fit in u32"
    );
    // One copy of eight bytes: the display list writes a header for every operation.
    let [t0, t1] = tag.to_le_bytes();
    let [f0, f1] = flags.to_le_bytes();
    let [l0, l1, l2, l3] = (payload_len as u32).to_le_bytes();
    out.extend_from_slice(&[t0, t1, f0, f1, l0, l1, l2, l3]);
}

pub(crate) fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Appends every value of `values`, little-endian. The display list is written this way on
/// every frame, and at opt-level "s" a call per field cost a tenth of a frame. Short runs
/// (a command's fixed fields) are appended in place: growing and zero-filling first made
/// them 10% slower natively. Long runs (point and quad arrays) grow the buffer once and
/// then fill it, which keeps the loop to plain stores.
pub(crate) fn put_u32s(out: &mut Vec<u8>, values: &[u32]) {
    put_words(out, values, |value| value);
}

/// As [`put_u32s`], for `f32` values.
pub(crate) fn put_f32s(out: &mut Vec<u8>, values: &[f32]) {
    put_words(out, values, f32::to_bits);
}

fn put_words<T: Copy>(out: &mut Vec<u8>, values: &[T], bits: impl Fn(T) -> u32) {
    if values.len() <= 16 {
        out.reserve(values.len() * 4);
        for &value in values {
            out.extend_from_slice(&bits(value).to_le_bytes());
        }
        return;
    }
    let start = out.len();
    out.resize(start + values.len() * 4, 0);
    let (slots, _) = out[start..].as_chunks_mut::<4>();
    for (slot, &value) in slots.iter_mut().zip(values) {
        *slot = bits(value).to_le_bytes();
    }
}

pub(crate) fn put_f64(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Appends the bytes of `text`, then zero bytes up to the next multiple of 8. A string whose
/// length is already a multiple of 8 gets no padding; there is no terminator.
pub(crate) fn put_padded_str(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.resize(out.len() + pad8(text.len()) - text.len(), 0);
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

pub(crate) fn f32_at(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(bytes, at))
}

pub(crate) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32_at(bytes, at)) | (u64::from(u32_at(bytes, at + 4)) << 32)
}

pub(crate) fn i64_at(bytes: &[u8], at: usize) -> i64 {
    u64_at(bytes, at) as i64
}

pub(crate) fn f64_at(bytes: &[u8], at: usize) -> f64 {
    f64::from_bits(u64_at(bytes, at))
}

/// Four `f32` in a row, as rectangles and line segments are stored.
pub(crate) fn quad_at(bytes: &[u8; 16]) -> [f32; 4] {
    [
        f32_at(bytes, 0),
        f32_at(bytes, 4),
        f32_at(bytes, 8),
        f32_at(bytes, 12),
    ]
}

/// The fixed-size items that follow the `head` bytes of a payload, if `count` of them fill
/// the rest of it exactly.
pub(crate) fn items_at<const N: usize>(
    payload: &[u8],
    head: usize,
    count: u32,
) -> Result<&[[u8; N]], DecodeError> {
    // In `u64` the product cannot wrap, whatever the width of `usize`.
    let expected = head as u64 + u64::from(count) * N as u64;
    if expected != payload.len() as u64 {
        return Err(DecodeError::BadPayload);
    }
    // The check above guarantees a whole number of items, so the remainder is empty.
    let (items, _) = payload[head..].as_chunks::<N>();
    Ok(items)
}

/// The string that follows the `head` bytes of a payload: `byte_len` bytes of UTF-8, then
/// zero bytes up to the next multiple of 8, and nothing after that.
pub(crate) fn padded_str_at(
    payload: &[u8],
    head: usize,
    byte_len: u32,
) -> Result<&str, DecodeError> {
    // In `u64` the rounding cannot wrap, whatever `byte_len` is.
    let padded = (u64::from(byte_len) + 7) & !7;
    if head as u64 + padded != payload.len() as u64 {
        return Err(DecodeError::BadPayload);
    }
    // The check above also shows that the payload is at least `head` bytes long and that
    // `byte_len` is no longer than what follows them, so it fits in `usize`.
    let (text, padding) = payload[head..].split_at(byte_len as usize);
    if padding.iter().any(|&byte| byte != 0) {
        return Err(DecodeError::BadPayload);
    }
    std::str::from_utf8(text).map_err(|_| DecodeError::BadPayload)
}

/// Walks a buffer one message at a time, yielding `(tag, flags, payload)`.
///
/// Checks the framing only: that each header and payload lies inside the buffer and that
/// `payload_len` is a multiple of 8. The first error ends the walk. Borrows the buffer and
/// allocates nothing.
#[derive(Debug, Clone)]
pub(crate) struct Messages<'a> {
    rest: &'a [u8],
}

impl<'a> Messages<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Self { rest: buf }
    }

    /// Bytes not walked yet. The offset of the next message is the buffer length minus this.
    pub(crate) fn remaining(&self) -> usize {
        self.rest.len()
    }
}

impl<'a> Iterator for Messages<'a> {
    type Item = Result<(u16, u16, &'a [u8]), DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        // Taking the remainder leaves the walk finished if this message turns out invalid.
        let rest = std::mem::take(&mut self.rest);
        if rest.is_empty() {
            return None;
        }
        if rest.len() < HEADER_LEN {
            return Some(Err(DecodeError::Truncated));
        }
        let (header, body) = rest.split_at(HEADER_LEN);
        let payload_len = u32_at(header, 4);
        if payload_len & 7 != 0 {
            return Some(Err(DecodeError::BadPayload));
        }
        // A `u32` always fits in `usize` on 32-bit and 64-bit targets, and the length is
        // compared with what is left of the buffer rather than added to an offset, so this
        // cannot overflow and behaves the same on wasm32 as on a 64-bit machine.
        let payload_len = payload_len as usize;
        if payload_len > body.len() {
            return Some(Err(DecodeError::Truncated));
        }
        let (payload, rest) = body.split_at(payload_len);
        self.rest = rest;
        Some(Ok((u16_at(header, 0), u16_at(header, 2), payload)))
    }
}
