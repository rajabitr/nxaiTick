//! The framing every buffer shares: the 8-byte header, little-endian fields, padded
//! strings, and the walk from one message to the next. The same rules as the chart's
//! protocol (`docs/reference/protocol.md`, "Encoding").

/// Size of a message header in bytes.
pub const HEADER_LEN: usize = 8;

/// Message tags. Commands are `0x0060..=0x0068`, events `0x0260..=0x0267`: no tag of the
/// chart's protocol, so a buffer of one is never taken for the other.
pub mod tag {
    pub const CMD_SIM_CONFIGURE: u16 = 0x0060;
    pub const CMD_SIM_BARS: u16 = 0x0061;
    pub const CMD_SIM_TICK: u16 = 0x0062;
    pub const CMD_ORDER_PLACE: u16 = 0x0063;
    pub const CMD_ORDER_MODIFY: u16 = 0x0064;
    pub const CMD_ORDER_CANCEL: u16 = 0x0065;
    pub const CMD_POSITION_CLOSE: u16 = 0x0066;
    pub const CMD_BACKTEST_RUN: u16 = 0x0067;
    pub const CMD_STRATEGY_REPLY: u16 = 0x0068;

    pub const EVENT_ORDER_UPDATE: u16 = 0x0260;
    pub const EVENT_FILL: u16 = 0x0261;
    pub const EVENT_POSITION_UPDATE: u16 = 0x0262;
    pub const EVENT_ACCOUNT_UPDATE: u16 = 0x0263;
    pub const EVENT_BACKTEST_PROGRESS: u16 = 0x0264;
    pub const EVENT_BACKTEST_RESULT: u16 = 0x0265;
    pub const EVENT_STRATEGY_CALL: u16 = 0x0266;
    pub const EVENT_SIM_REJECTED: u16 = 0x0267;
}

/// Status code of `nxs_input_submit` and `nxs_step`. The values are those of the chart's
/// ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Status {
    /// The call did what it was asked to do.
    Ok = 0,
    /// A header or payload runs past the end of the buffer, or more bytes were submitted
    /// than were reserved.
    Truncated = 1,
    /// A command tag this core does not know.
    UnknownTag = 2,
    /// A `payload_len` that is not a multiple of 8 or is wrong for the tag, a flag or a
    /// reserved field that is not 0, or a value that breaks a rule of its message.
    BadPayload = 3,
    /// The engine handle is 0, was freed, or was never issued.
    BadEngine = 4,
    /// The events buffer is too long for its length to be reported as a `u32`.
    TooLarge = 5,
}

/// Why a buffer was rejected. The checks of one message run in this order: the header
/// runs past the end (`Truncated`), `payload_len` is not a multiple of 8 (`BadPayload`), the
/// payload runs past the end (`Truncated`), the tag (`UnknownTag`, commands only), the
/// flags and the payload (`BadPayload`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    UnknownTag,
    BadPayload,
}

impl From<DecodeError> for Status {
    fn from(error: DecodeError) -> Status {
        match error {
            DecodeError::Truncated => Status::Truncated,
            DecodeError::UnknownTag => Status::UnknownTag,
            DecodeError::BadPayload => Status::BadPayload,
        }
    }
}

/// `len` rounded up to a multiple of 8.
pub(crate) fn pad8(len: usize) -> usize {
    (len + 7) & !7
}

/// Appends a header with `flags` 0.
pub(crate) fn put_header(out: &mut Vec<u8>, tag: u16, payload_len: usize) {
    debug_assert!(payload_len & 7 == 0, "payload_len must be a multiple of 8");
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(payload_len as u32).to_le_bytes());
}

pub(crate) fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_i64(out: &mut Vec<u8>, value: i64) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Appends `text` and zero bytes up to the next multiple of 8.
pub(crate) fn put_padded_str(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.resize(out.len() + pad8(text.len()) - text.len(), 0);
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

pub(crate) fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u32_at(bytes, at)) | (u64::from(u32_at(bytes, at + 4)) << 32)
}

pub(crate) fn i64_at(bytes: &[u8], at: usize) -> i64 {
    u64_at(bytes, at) as i64
}

/// The strings that follow the `head` bytes of a payload, one after the other, each of
/// `lens[k]` bytes of UTF-8 padded with zero bytes to a multiple of 8, and nothing after
/// the last.
pub(crate) fn padded_strs_at<const N: usize>(
    payload: &[u8],
    head: usize,
    lens: [u32; N],
) -> Result<[&str; N], DecodeError> {
    let total: u64 = lens.iter().map(|&n| (u64::from(n) + 7) & !7).sum();
    if head as u64 + total != payload.len() as u64 {
        return Err(DecodeError::BadPayload);
    }
    let mut out = [""; N];
    let mut at = head;
    for (slot, &len) in out.iter_mut().zip(&lens) {
        let len = len as usize;
        let padded = pad8(len);
        let (text, padding) = payload[at..at + padded].split_at(len);
        if padding.iter().any(|&byte| byte != 0) {
            return Err(DecodeError::BadPayload);
        }
        *slot = std::str::from_utf8(text).map_err(|_| DecodeError::BadPayload)?;
        at += padded;
    }
    Ok(out)
}

/// One message: `(tag, flags, payload)`.
pub(crate) type Message<'a> = (u16, u16, &'a [u8]);

/// The messages of a buffer whose framing is valid.
pub(crate) struct Messages<'a> {
    pub(crate) buf: &'a [u8],
    pub(crate) at: usize,
}

impl<'a> Messages<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Messages<'a> {
        Messages { buf, at: 0 }
    }

    /// The next message, or the framing error that stops the walk.
    pub(crate) fn next_message(&mut self) -> Option<Result<Message<'a>, DecodeError>> {
        let rest = self.buf.get(self.at..)?;
        if rest.is_empty() {
            return None;
        }
        if rest.len() < HEADER_LEN {
            return Some(Err(DecodeError::Truncated));
        }
        let tag = u16::from_le_bytes([rest[0], rest[1]]);
        let flags = u16::from_le_bytes([rest[2], rest[3]]);
        let len = u32_at(rest, 4) as usize;
        if !len.is_multiple_of(8) {
            return Some(Err(DecodeError::BadPayload));
        }
        let Some(payload) = HEADER_LEN
            .checked_add(len)
            .and_then(|end| rest.get(HEADER_LEN..end))
        else {
            return Some(Err(DecodeError::Truncated));
        };
        self.at += HEADER_LEN + len;
        Some(Ok((tag, flags, payload)))
    }
}
