//! The pattern detector as a WebAssembly module of its own, next to the chart core: the web
//! host builds the chart without its `detect` feature and runs detections here. See
//! `docs/reference/detect-protocol.md`.
//!
//! The module takes the bars and the request in one command and answers with the chart's own
//! Detected event, byte for byte what the chart's Detect answers for the same bars.
//!
//! # Unsafe code
//!
//! None, as in `nxt-abi`: each exported function allows `unsafe_code` for the item only
//! because `#[no_mangle]` counts as unsafe, and forbids it again for the body.

#[path = "../../nxt-abi/src/table.rs"]
mod table;

use std::sync::{Mutex, MutexGuard, PoisonError};

use nxt_drawings::detect::{detect, window, Found};
use nxt_patterns::Bar;
use nxt_protocol::{EventList, Status};
use table::Table;

/// Version of the detector protocol. 0 until the first release.
pub const DETECT_PROTOCOL_VERSION: u32 = 0;
/// The largest buffer `nxd_input_reserve` gives: 128 MiB, about 2.7 million bars.
pub const MAX_INPUT_LEN: u32 = 1 << 27;
/// The largest submit after which the input buffer is kept for the next one: 64 KiB.
pub const KEEP_INPUT_LEN: u32 = 64 * 1024;
/// The tag of DetectRun, the one command.
pub const CMD_DETECT_RUN: u16 = 0x0070;
/// Bytes of a DetectRun before its bars.
pub const DETECT_RUN_HEAD_LEN: usize = 40;
/// Bytes of one bar, as in the chart's SetBars.
pub const BAR_LEN: usize = 48;
/// Every kind of the Detect mask.
pub const KINDS: u32 = 0x1F;

const HEADER_LEN: usize = 8;

/// One DetectRun, decoded and checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub request_id: u32,
    pub kinds: u32,
    pub from_ms: i64,
    pub to_ms: i64,
    pub sensitivity: f64,
    pub bars: Vec<Bar>,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    let mut word = [0; 8];
    word.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(word)
}

fn f64_at(b: &[u8], at: usize) -> f64 {
    f64::from_bits(u64_at(b, at))
}

/// Checks a DetectRun's payload and reads it.
fn run_at(payload: &[u8]) -> Result<Run, Status> {
    let bad = Err(Status::BadPayload);
    if payload.len() < DETECT_RUN_HEAD_LEN {
        return bad;
    }
    let kinds = u32_at(payload, 4);
    let from_ms = u64_at(payload, 8) as i64;
    let to_ms = u64_at(payload, 16) as i64;
    let sensitivity = f64_at(payload, 24);
    let count = u32_at(payload, 32) as usize;
    if kinds == 0
        || kinds & !KINDS != 0
        || to_ms < from_ms
        || !(0.0..=1.0).contains(&sensitivity)
        || u32_at(payload, 36) != 0
        || count.checked_mul(BAR_LEN) != Some(payload.len() - DETECT_RUN_HEAD_LEN)
    {
        return bad;
    }
    let mut bars: Vec<Bar> = Vec::with_capacity(count);
    // The length was checked above: there is no remainder.
    let (chunks, _) = payload[DETECT_RUN_HEAD_LEN..].as_chunks::<BAR_LEN>();
    for chunk in chunks {
        let chunk = &chunk[..];
        let bar = Bar {
            time: u64_at(chunk, 0) as i64,
            open: f64_at(chunk, 8),
            high: f64_at(chunk, 16),
            low: f64_at(chunk, 24),
            close: f64_at(chunk, 32),
            volume: f64_at(chunk, 40),
        };
        let numbers = [bar.open, bar.high, bar.low, bar.close, bar.volume];
        if !numbers.iter().all(|v| v.is_finite()) || bars.last().is_some_and(|b| b.time >= bar.time)
        {
            return bad;
        }
        bars.push(bar);
    }
    Ok(Run {
        request_id: u32_at(payload, 0),
        kinds,
        from_ms,
        to_ms,
        sensitivity,
        bars,
    })
}

/// Decodes a whole buffer of commands. The checks of one message run in the chart's order:
/// the header runs past the end (`Truncated`), `payload_len` is not a multiple of 8
/// (`BadPayload`), the payload runs past the end (`Truncated`), the tag (`UnknownTag`), the
/// flags and the payload (`BadPayload`).
pub fn decode(buf: &[u8]) -> Result<Vec<Run>, Status> {
    let mut runs = Vec::new();
    let mut at = 0;
    while at < buf.len() {
        let Some(header) = buf.get(at..at + HEADER_LEN) else {
            return Err(Status::Truncated);
        };
        let tag = u16::from_le_bytes([header[0], header[1]]);
        let flags = u16::from_le_bytes([header[2], header[3]]);
        let len = u32_at(header, 4) as usize;
        if !len.is_multiple_of(8) {
            return Err(Status::BadPayload);
        }
        let start = at + HEADER_LEN;
        let Some(payload) = buf.get(start..start + len) else {
            return Err(Status::Truncated);
        };
        if tag != CMD_DETECT_RUN {
            return Err(Status::UnknownTag);
        }
        if flags != 0 {
            return Err(Status::BadPayload);
        }
        runs.push(run_at(payload)?);
        at = start + len;
    }
    Ok(runs)
}

/// Runs one detection and appends its Detected event to `events`.
pub fn answer(run: &Run, events: &mut EventList) {
    let bars = window(&run.bars, run.from_ms, run.to_ms);
    let found = detect(bars, run.kinds, run.sensitivity);
    let specs: Vec<_> = found.iter().map(Found::spec).collect();
    events.detected(run.request_id, &specs);
}

/// Checks the whole buffer, then answers each DetectRun in order. `events` is cleared first:
/// after a refused buffer it is empty.
pub fn submit(buf: &[u8], events: &mut EventList) -> Status {
    events.clear();
    match decode(buf) {
        Ok(runs) => {
            for run in &runs {
                answer(run, events);
            }
            if u32::try_from(events.as_bytes().len()).is_err() {
                events.clear();
                return Status::TooLarge;
            }
            Status::Ok
        }
        Err(status) => status,
    }
}

struct State {
    input: Vec<u8>,
    events: EventList,
}

static ENGINES: Mutex<Table<State>> = Mutex::new(Table::new());

fn engines() -> MutexGuard<'static, Table<State>> {
    // A panic while the lock was held poisons it. The table is taken anyway: refusing every
    // later call would turn one failed call into a dead detector.
    ENGINES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Version of the detector protocol this module speaks.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_abi_version() -> u32 {
    #[forbid(unsafe_code)]
    {
        DETECT_PROTOCOL_VERSION
    }
}

/// Creates a detector and returns its handle, or 0 if 65,536 are alive or the table cannot
/// grow. Release it with [`nxd_engine_free`].
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_engine_new() -> u32 {
    #[forbid(unsafe_code)]
    {
        engines().insert(State {
            input: Vec::new(),
            events: EventList::new(),
        })
    }
}

/// Destroys a detector and its buffers. An invalid handle is ignored.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_engine_free(engine: u32) {
    #[forbid(unsafe_code)]
    {
        engines().remove(engine);
    }
}

/// Returns a zero-filled buffer of exactly `len` bytes for the host to write commands into,
/// valid until the next call to this function or to [`nxd_engine_free`] with the same
/// handle. Null if the handle is invalid, `len` is above [`MAX_INPUT_LEN`], or the memory
/// cannot be allocated; the old buffer is gone either way.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_input_reserve(engine: u32, len: u32) -> *mut u8 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return std::ptr::null_mut();
        };
        state.input.clear();
        if len > MAX_INPUT_LEN {
            return std::ptr::null_mut();
        }
        let len = len as usize;
        if state.input.try_reserve_exact(len).is_err() {
            return std::ptr::null_mut();
        }
        state.input.resize(len, 0);
        state.input.as_mut_ptr()
    }
}

/// Checks the first `len` bytes of the reserved buffer, runs its detections, closes the
/// events buffer and returns a [`Status`] as `u32`. `len` greater than what was reserved is
/// `Truncated`. A buffer of at most [`KEEP_INPUT_LEN`] bytes is kept and can be submitted
/// again; a larger one is released.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_input_submit(engine: u32, len: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return Status::BadEngine as u32;
        };
        let status = match state.input.get(..len as usize) {
            Some(commands) => submit(commands, &mut state.events),
            None => {
                state.events.clear();
                Status::Truncated
            }
        };
        if status != Status::Truncated && len > KEEP_INPUT_LEN {
            state.input = Vec::new();
        }
        status as u32
    }
}

/// Length of the events buffer of the last submit: 0 for an invalid handle, before the first
/// submit, or after a submit that was refused.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_events_len(engine: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        engines()
            .get_mut(engine)
            .and_then(|state| u32::try_from(state.events.as_bytes().len()).ok())
            .unwrap_or(0)
    }
}

/// Address of the events buffer, or null for an invalid handle. Valid until the next
/// [`nxd_input_submit`] or [`nxd_engine_free`] with the same handle. With no events the
/// address is unspecified and must not be read.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxd_events_ptr(engine: u32) -> *const u8 {
    #[forbid(unsafe_code)]
    {
        engines()
            .get_mut(engine)
            .map_or(std::ptr::null(), |state| state.events.as_bytes().as_ptr())
    }
}
