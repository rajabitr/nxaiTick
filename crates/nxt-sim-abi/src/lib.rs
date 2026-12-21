//! The simulated broker and the backtester behind a C ABI: the same handle table, buffer
//! rules and 8-byte message framing as the chart core, with its own tags. See
//! `docs/reference/sim-protocol.md`.
//!
//! - [`commands`] and [`events`]: the wire format, with encoders and decoders.
//! - [`Engine`]: one simulator, as a Rust value.
//! - The `nxs_*` functions: the C ABI over a table of engines.
//!
//! # Unsafe code
//!
//! None, as in `nxt-abi`: each exported function allows `unsafe_code` for the item only
//! because `#[no_mangle]` counts as unsafe, and forbids it again for the body.

pub mod commands;
mod engine;
pub mod events;
pub mod json;
#[path = "../../nxt-abi/src/table.rs"]
mod table;
pub mod wire;

pub use engine::Engine;
pub use wire::{DecodeError, Status};

use std::sync::{Mutex, MutexGuard, PoisonError};
use table::Table;

/// Version of the simulator protocol. 0 until the first release.
pub const SIM_PROTOCOL_VERSION: u32 = 0;
/// The largest buffer `nxs_input_reserve` gives: 128 MiB, about 2.7 million bars.
pub const MAX_INPUT_LEN: u32 = 1 << 27;
/// The largest submit after which the input buffer is kept for the next one: 64 KiB.
pub const KEEP_INPUT_LEN: u32 = 64 * 1024;

struct State {
    engine: Engine,
    input: Vec<u8>,
}

static ENGINES: Mutex<Table<State>> = Mutex::new(Table::new());

fn engines() -> MutexGuard<'static, Table<State>> {
    // A panic while the lock was held poisons it. The table is taken anyway: refusing every
    // later call would turn one failed call into a dead simulator.
    ENGINES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Version of the simulator protocol this module speaks.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_abi_version() -> u32 {
    #[forbid(unsafe_code)]
    {
        SIM_PROTOCOL_VERSION
    }
}

/// Creates a simulator and returns its handle, or 0 if 65,536 are alive or the table cannot
/// grow. Release it with [`nxs_engine_free`].
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_engine_new() -> u32 {
    #[forbid(unsafe_code)]
    {
        engines().insert(State {
            engine: Engine::new(),
            input: Vec::new(),
        })
    }
}

/// Destroys a simulator and its buffers. An invalid handle is ignored.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_engine_free(engine: u32) {
    #[forbid(unsafe_code)]
    {
        engines().remove(engine);
    }
}

/// Returns a zero-filled buffer of exactly `len` bytes for the host to write commands into,
/// valid until the next call to this function or to [`nxs_engine_free`] with the same
/// handle. Null if the handle is invalid, `len` is above [`MAX_INPUT_LEN`], or the memory
/// cannot be allocated; the old buffer is gone either way.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_input_reserve(engine: u32, len: u32) -> *mut u8 {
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

/// Applies the first `len` bytes of the reserved buffer and returns a [`Status`] as `u32`.
/// `len` greater than what was reserved is `Truncated`. A buffer of at most
/// [`KEEP_INPUT_LEN`] bytes is kept and can be submitted again; a larger one is released.
/// The events the commands produce wait for the next [`nxs_step`].
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_input_submit(engine: u32, len: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return Status::BadEngine as u32;
        };
        let status = match state.input.get(..len as usize) {
            Some(commands) => state.engine.submit(commands),
            None => Status::Truncated,
        };
        if status != Status::Truncated && len > KEEP_INPUT_LEN {
            state.input = Vec::new();
        }
        status as u32
    }
}

/// Runs the backtest in progress for at most `max_bars` bars (0: until it ends or waits
/// for a StrategyReply), then closes the events buffer, and returns a [`Status`] as `u32`:
/// `TooLarge` if the events buffer's length does not fit in a `u32`.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_step(engine: u32, max_bars: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return Status::BadEngine as u32;
        };
        state.engine.step(max_bars) as u32
    }
}

/// Length of the events buffer closed by the last [`nxs_step`]: 0 for an invalid handle,
/// before the first step, with no events, or when that step returned `TooLarge`.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_events_len(engine: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        engines()
            .get_mut(engine)
            .and_then(|state| u32::try_from(state.engine.events_bytes().len()).ok())
            .unwrap_or(0)
    }
}

/// Address of the events buffer, or null for an invalid handle. Valid until the next
/// [`nxs_step`] or [`nxs_engine_free`] with the same handle. With no events the address is
/// unspecified and must not be read.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxs_events_ptr(engine: u32) -> *const u8 {
    #[forbid(unsafe_code)]
    {
        engines().get_mut(engine).map_or(std::ptr::null(), |state| {
            state.engine.events_bytes().as_ptr()
        })
    }
}
