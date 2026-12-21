//! The C ABI. A host calls these ten functions and nothing else. See
//! `docs/reference/protocol.md`.
//!
//! A host names an engine by a `u32` handle, never by a pointer. No function here takes a
//! pointer, so none is `unsafe`, and a handle that is 0, freed or made up is detected and
//! reported instead of being dereferenced. The engines live in one table behind one lock,
//! which also makes every call safe to make from any thread.
//!
//! # Unsafe code
//!
//! This crate contains none, and the workspace denies it. The one thing the `unsafe_code`
//! lint has to let through is the `#[no_mangle]` attribute, which is what makes a function
//! visible to a host and which the lint counts as unsafe code. A lint can only be allowed
//! for a whole item, so each exported function allows it for the item and forbids it again
//! for the body. An `unsafe` block anywhere in this crate fails the build.

mod table;

use nxt_protocol::{Status, MAX_INPUT_LEN, PROTOCOL_VERSION};
use nxt_scene::Engine;
use std::sync::{Mutex, MutexGuard, PoisonError};
use table::Table;

/// The largest submit after which the input buffer is kept for the next one: 64 KiB.
pub const KEEP_INPUT_LEN: u32 = 64 * 1024;

/// An engine together with the buffer a host writes commands into.
struct State {
    engine: Engine,
    input: Vec<u8>,
}

/// Every engine a host has created and not freed.
static ENGINES: Mutex<Table<State>> = Mutex::new(Table::new());

/// Locks the table. Every exported function that uses an engine holds this lock from start
/// to finish, so calls into the core never overlap.
fn engines() -> MutexGuard<'static, Table<State>> {
    // A panic while the lock was held poisons it. The table is taken anyway: refusing every
    // later call would turn one failed call into a dead core.
    ENGINES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A buffer length as the ABI reports it, or `None` if it does not fit in a `u32`.
fn wire_len(len: usize) -> Option<u32> {
    u32::try_from(len).ok()
}

/// What `nxt_render` returns for a frame and an events buffer of these lengths: `TooLarge`
/// if either cannot be reported as a `u32`.
fn render_status(display_len: usize, events_len: usize) -> Status {
    match (wire_len(display_len), wire_len(events_len)) {
        (Some(_), Some(_)) => Status::Ok,
        _ => Status::TooLarge,
    }
}

/// Version of the protocol this core speaks.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_abi_version() -> u32 {
    #[forbid(unsafe_code)]
    {
        PROTOCOL_VERSION
    }
}

/// Creates an engine and returns its handle. Release it with [`nxt_engine_free`].
///
/// Returns 0, which is never a valid handle, if 65,536 engines are already alive or the
/// table cannot grow.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_engine_new() -> u32 {
    #[forbid(unsafe_code)]
    {
        engines().insert(State {
            engine: Engine::new(),
            input: Vec::new(),
        })
    }
}

/// Destroys an engine and its buffers. An invalid handle is ignored.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_engine_free(engine: u32) {
    #[forbid(unsafe_code)]
    {
        engines().remove(engine);
    }
}

/// Returns a zero-filled buffer of exactly `len` bytes for the host to write commands into.
/// It replaces the buffer of an earlier call and is valid until the next call to this
/// function or to [`nxt_engine_free`] with the same handle.
///
/// Returns null if the handle is invalid, if `len` is greater than [`MAX_INPUT_LEN`], or if
/// the memory cannot be allocated. After a null return for a valid handle the engine has no
/// input buffer: its length is 0.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_input_reserve(engine: u32, len: u32) -> *mut u8 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return std::ptr::null_mut();
        };
        // Emptied first: whatever happens next, no byte of the old buffer is left to read
        // or to submit.
        state.input.clear();
        if len > MAX_INPUT_LEN {
            return std::ptr::null_mut();
        }
        // A `u32` always fits in `usize` on 32-bit and 64-bit targets.
        let len = len as usize;
        if state.input.try_reserve_exact(len).is_err() {
            return std::ptr::null_mut();
        }
        state.input.resize(len, 0);
        state.input.as_mut_ptr()
    }
}

/// Applies the first `len` bytes of the reserved buffer and returns a [`Status`] as `u32`.
///
/// `len` greater than what was reserved is `Truncated`. A buffer of at most
/// [`KEEP_INPUT_LEN`] bytes is not consumed: submitting again applies the same bytes again.
/// After a submit of more bytes, applied or refused, the buffer's memory is released and its
/// length is 0. Submitting 0 bytes is `Ok`.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_input_submit(engine: u32, len: u32) -> u32 {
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
        // A large buffer is usually a SetBars or a PrependBars sent once. Its bytes are in
        // the series now, and keeping a second copy would hold megabytes for nothing.
        if status != Status::Truncated && len > KEEP_INPUT_LEN {
            state.input = Vec::new();
        }
        status as u32
    }
}

/// Builds a frame and returns a [`Status`] as `u32`. Read the frame with
/// [`nxt_display_len`] and [`nxt_display_ptr`], and the events with [`nxt_events_len`] and
/// [`nxt_events_ptr`].
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_render(engine: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        let mut engines = engines();
        let Some(state) = engines.get_mut(engine) else {
            return Status::BadEngine as u32;
        };
        let display_len = state.engine.render().len();
        let events_len = state.engine.events_bytes().len();
        render_status(display_len, events_len) as u32
    }
}

/// Length in bytes of the frame built by the last [`nxt_render`]. Returns 0 if the handle is
/// invalid, if nothing has been rendered yet, or if the last render returned `TooLarge`.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_display_len(engine: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        engines()
            .get_mut(engine)
            .and_then(|state| wire_len(state.engine.display_bytes().len()))
            .unwrap_or(0)
    }
}

/// Address of the frame built by the last [`nxt_render`], or null if the handle is invalid.
/// Valid until the next call to [`nxt_render`] or [`nxt_engine_free`] with the same handle.
/// When the frame is empty the address is unspecified and must not be read.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_display_ptr(engine: u32) -> *const u8 {
    #[forbid(unsafe_code)]
    {
        engines().get_mut(engine).map_or(std::ptr::null(), |state| {
            state.engine.display_bytes().as_ptr()
        })
    }
}

/// Length in bytes of the events buffer: everything the core produced since the previous
/// [`nxt_render`], up to and including the last one. Returns 0 if the handle is invalid, if
/// nothing has been rendered yet, if there are no events, or if the length does not fit in a
/// `u32` (the render that built it returned `TooLarge`).
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_events_len(engine: u32) -> u32 {
    #[forbid(unsafe_code)]
    {
        engines()
            .get_mut(engine)
            .and_then(|state| wire_len(state.engine.events_bytes().len()))
            .unwrap_or(0)
    }
}

/// Address of the events buffer, or null if the handle is invalid. Valid until the next call
/// to [`nxt_render`] or [`nxt_engine_free`] with the same handle. When there are no events
/// the address is unspecified and must not be read.
#[no_mangle]
#[allow(unsafe_code)] // Only for `#[no_mangle]`; see "Unsafe code" above.
pub extern "C" fn nxt_events_ptr(engine: u32) -> *const u8 {
    #[forbid(unsafe_code)]
    {
        engines().get_mut(engine).map_or(std::ptr::null(), |state| {
            state.engine.events_bytes().as_ptr()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{render_status, wire_len};
    use nxt_protocol::Status;

    #[test]
    fn a_render_whose_buffers_fit_in_32_bits_is_ok() {
        assert_eq!(render_status(0, 0), Status::Ok);
        assert_eq!(render_status(32, 16), Status::Ok);
        assert_eq!(
            render_status(u32::MAX as usize, u32::MAX as usize),
            Status::Ok
        );
    }

    // On a 32-bit target every length fits, so there is nothing to test there.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_render_with_either_buffer_too_long_is_too_large() {
        let too_long = u32::MAX as usize + 1;
        assert_eq!(render_status(too_long, 0), Status::TooLarge);
        assert_eq!(render_status(0, too_long), Status::TooLarge);
        assert_eq!(render_status(too_long, too_long), Status::TooLarge);
    }

    #[test]
    fn a_length_that_fits_in_32_bits_is_reported_as_it_is() {
        assert_eq!(wire_len(0), Some(0));
        assert_eq!(wire_len(32), Some(32));
        assert_eq!(wire_len(u32::MAX as usize), Some(u32::MAX));
    }

    // On a 32-bit target every length fits, so there is nothing to test there.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_length_that_does_not_fit_in_32_bits_is_not_reported() {
        assert_eq!(wire_len(u32::MAX as usize + 1), None);
        assert_eq!(wire_len(usize::MAX), None);
    }
}
