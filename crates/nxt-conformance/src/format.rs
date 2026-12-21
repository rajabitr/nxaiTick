//! The file format of a conformance case: plain little-endian binary, the same on every
//! platform. See `conformance/README.md`.
//!
//! ```text
//! header   16 bytes   "NXTCASE\0", u32 format version (0), u32 number of steps
//! step     16 bytes   u32 kind, u32 a, u32 b, u32 c, then the step's bytes
//!   kind 1 submit:  a = length of the commands, b = the status nxt_input_submit returns,
//!                   c = 0; then the commands, zero-padded to a multiple of 8
//!   kind 2 render:  a = the status nxt_render returns, b = display length, c = events
//!                   length; then the display list and then the events, each zero-padded
//!                   to a multiple of 8
//! ```

/// The first eight bytes of a case file.
pub const MAGIC: [u8; 8] = *b"NXTCASE\0";

/// The version of this file format.
pub const FORMAT_VERSION: u32 = 0;

/// Step kind: submit commands.
pub const KIND_SUBMIT: u32 = 1;

/// Step kind: render a frame and compare it and its events.
pub const KIND_RENDER: u32 = 2;

/// One step of a case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Write `commands` into the input buffer and submit them; the core returns `status`.
    Submit { commands: Vec<u8>, status: u32 },
    /// Render; the core returns `status` and exactly these display and events bytes.
    Render {
        status: u32,
        display: Vec<u8>,
        events: Vec<u8>,
    },
}

/// `len` rounded up to a multiple of 8.
fn pad8(len: usize) -> usize {
    len.div_ceil(8) * 8
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_padded(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(bytes);
    out.resize(out.len() + pad8(bytes.len()) - bytes.len(), 0);
}

/// The bytes of a case file holding `steps`.
pub fn encode(steps: &[Step]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    put_u32(&mut out, FORMAT_VERSION);
    put_u32(&mut out, len_u32(steps.len()));
    for step in steps {
        match step {
            Step::Submit { commands, status } => {
                put_u32(&mut out, KIND_SUBMIT);
                put_u32(&mut out, len_u32(commands.len()));
                put_u32(&mut out, *status);
                put_u32(&mut out, 0);
                put_padded(&mut out, commands);
            }
            Step::Render {
                status,
                display,
                events,
            } => {
                put_u32(&mut out, KIND_RENDER);
                put_u32(&mut out, *status);
                put_u32(&mut out, len_u32(display.len()));
                put_u32(&mut out, len_u32(events.len()));
                put_padded(&mut out, display);
                put_padded(&mut out, events);
            }
        }
    }
    out
}

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).expect("a case is far smaller than 4 GiB")
}

/// Reads bytes from the front of a case file.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(len)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| format!("the file ends inside a step at byte {}", self.at))?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// `len` bytes and the zero bytes that pad them to a multiple of 8.
    fn padded(&mut self, len: usize) -> Result<Vec<u8>, String> {
        let slice = self.take(pad8(len))?;
        if slice[len..].iter().any(|&byte| byte != 0) {
            return Err(format!("padding that is not zero before byte {}", self.at));
        }
        Ok(slice[..len].to_vec())
    }
}

/// Reads a case file. Every byte is checked: the magic, the version, each step's kind and
/// padding, and that nothing follows the last step.
pub fn decode(bytes: &[u8]) -> Result<Vec<Step>, String> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.take(8)? != MAGIC {
        return Err("not a case file: the magic is wrong".into());
    }
    let version = reader.u32()?;
    if version != FORMAT_VERSION {
        return Err(format!(
            "format version {version}, expected {FORMAT_VERSION}"
        ));
    }
    let count = reader.u32()? as usize;
    let mut steps = Vec::with_capacity(count.min(1 << 16));
    for index in 0..count {
        let (kind, a, b, c) = (reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?);
        let step = match kind {
            KIND_SUBMIT if c == 0 => Step::Submit {
                commands: reader.padded(a as usize)?,
                status: b,
            },
            KIND_RENDER => {
                let display = reader.padded(b as usize)?;
                let events = reader.padded(c as usize)?;
                Step::Render {
                    status: a,
                    display,
                    events,
                }
            }
            _ => return Err(format!("step {index}: unknown kind {kind} or a bad field")),
        };
        steps.push(step);
    }
    if reader.at != bytes.len() {
        return Err(format!(
            "{} bytes after the last step",
            bytes.len() - reader.at
        ));
    }
    Ok(steps)
}

/// FNV-1a, 64 bits: the checksum of a case file in the index.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
