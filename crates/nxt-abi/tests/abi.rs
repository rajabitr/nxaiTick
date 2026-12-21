// Every function under test is safe to call. `unsafe` is needed here only to read and write
// the buffers behind the pointers they return, so this file opts out of the workspace lint.
#![allow(unsafe_code)]

use nxt_abi::{
    nxt_abi_version, nxt_display_len, nxt_display_ptr, nxt_engine_free, nxt_engine_new,
    nxt_events_len, nxt_events_ptr, nxt_input_reserve, nxt_input_submit, nxt_render,
};
use nxt_protocol::{
    check_frame, decode_display_list, decode_events, encode_fit, encode_invalidate,
    encode_invalidate_text_metrics, encode_pointer, encode_resize, encode_set_bars,
    encode_set_theme, encode_text_metrics, encode_wheel, Bar, DecodeError, DrawOp, Event, Pointer,
    PointerKind, PointerType, Theme, MAX_INPUT_LEN,
};
use std::collections::HashSet;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

// The status codes, written as numbers: these values are the ABI.
const OK: u32 = 0;
const TRUNCATED: u32 = 1;
const UNKNOWN_TAG: u32 = 2;
const BAD_PAYLOAD: u32 = 3;
const BAD_ENGINE: u32 = 4;

/// Most engines that can be alive at once.
const MAX_ENGINES: usize = 65_536;

/// A message with a command tag that no version defines.
const UNKNOWN_COMMAND: [u8; 8] = [0xFF, 0x00, 0, 0, 0, 0, 0, 0];

// --- helpers ---

/// The engines of every test in this file live in one table, and tests run in parallel. A
/// test that fills the table, or that counts on being handed the slot it has just freed,
/// must run alone; every other test only needs that no such test is running.
static TABLE: RwLock<()> = RwLock::new(());

/// Held by a test that can share the table with other tests.
fn shared() -> RwLockReadGuard<'static, ()> {
    TABLE.read().unwrap_or_else(PoisonError::into_inner)
}

/// Held by a test that must be the only one using the table.
fn alone() -> RwLockWriteGuard<'static, ()> {
    TABLE.write().unwrap_or_else(PoisonError::into_inner)
}

/// An engine that is freed when the test ends, also when the test fails.
struct Owned(u32);

impl Drop for Owned {
    fn drop(&mut self) {
        nxt_engine_free(self.0);
    }
}

fn new_engine() -> Owned {
    let engine = nxt_engine_new();
    assert_ne!(engine, 0, "nxt_engine_new failed");
    Owned(engine)
}

fn slot_of(engine: u32) -> u32 {
    engine & 0xFFFF
}

fn generation_of(engine: u32) -> u32 {
    engine >> 16
}

/// A handle for the same slot as `engine` with the generation that slot gets next.
fn next_generation(engine: u32) -> u32 {
    let generation = match generation_of(engine) {
        0xFFFF => 1,
        generation => generation + 1,
    };
    generation << 16 | slot_of(engine)
}

fn resize_bytes(width: f32, height: f32, dpr: f32) -> Vec<u8> {
    let mut bytes = Vec::new();
    encode_resize(&mut bytes, width, height, dpr);
    bytes
}

/// Reserves a buffer as long as `bytes` and copies `bytes` into it.
fn write_input(engine: u32, bytes: &[u8]) {
    let ptr = nxt_input_reserve(engine, bytes.len() as u32);
    assert!(!ptr.is_null(), "nxt_input_reserve failed");
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
}

/// Writes `bytes` and submits all of them.
fn submit(engine: u32, bytes: &[u8]) -> u32 {
    write_input(engine, bytes);
    nxt_input_submit(engine, bytes.len() as u32)
}

fn resize(engine: u32, width: f32, height: f32, dpr: f32) -> u32 {
    submit(engine, &resize_bytes(width, height, dpr))
}

/// A copy of the frame built by the last `nxt_render`.
fn frame(engine: u32) -> Vec<u8> {
    let len = nxt_display_len(engine) as usize;
    if len == 0 {
        // The pointer of an empty frame is unspecified and must not be read.
        return Vec::new();
    }
    let ptr = nxt_display_ptr(engine);
    assert!(!ptr.is_null(), "nxt_display_ptr failed");
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

/// What a frame tells about the engine that built it. These tests are about the calling
/// convention, so they look at no more of a frame than this; what a chart looks like is
/// tested in `nxt-scene`.
#[derive(Debug, PartialEq)]
enum Shown {
    /// An empty frame: the area has no width or no height.
    Nothing,
    /// A frame that keeps every layer: nothing changed since the frame before it.
    Kept,
    /// A frame that paints the base layer again, over an area of this width and height.
    Area(f32, f32),
}

/// A frame of 48 bytes is three `Layer` messages and nothing else: every layer is kept.
const KEPT_LEN: u32 = 48;

const NOTHING: Result<Shown, DecodeError> = Ok(Shown::Nothing);
const KEPT: Result<Shown, DecodeError> = Ok(Shown::Kept);

/// Decodes a frame and says what it shows.
fn shown(frame: &[u8]) -> Result<Shown, DecodeError> {
    let ops = decode_display_list(frame)?;
    assert_eq!(check_frame(frame), Ok(()));
    let kept = |layer: u32| DrawOp::Layer {
        layer,
        repaint: false,
    };
    Ok(match ops.as_slice() {
        [] => Shown::Nothing,
        [base, drawings, overlay]
            if *base == kept(0) && *drawings == kept(1) && *overlay == kept(2) =>
        {
            Shown::Kept
        }
        // A repainted base layer starts with the background, which covers the area.
        [DrawOp::Layer {
            layer: 0,
            repaint: true,
        }, DrawOp::RectBatch { rects, .. }, ..] => match rects.as_slice() {
            [[0.0, 0.0, width, height]] => Shown::Area(*width, *height),
            other => panic!("not a background: {other:?}"),
        },
        other => panic!("an unexpected frame: {other:?}"),
    })
}

/// Renders and says what the frame shows.
fn render(engine: u32) -> Result<Shown, DecodeError> {
    assert_eq!(nxt_render(engine), OK);
    shown(&frame(engine))
}

/// The frame of an engine that has just been given an area of `width` × `height`.
fn area(width: f32, height: f32) -> Result<Shown, DecodeError> {
    Ok(Shown::Area(width, height))
}

/// Checks that every function treats `engine` as invalid.
fn assert_invalid(engine: u32) {
    assert!(nxt_input_reserve(engine, 8).is_null(), "{engine:#010x}");
    assert_eq!(nxt_input_submit(engine, 0), BAD_ENGINE, "{engine:#010x}");
    assert_eq!(nxt_input_submit(engine, 8), BAD_ENGINE, "{engine:#010x}");
    assert_eq!(nxt_render(engine), BAD_ENGINE, "{engine:#010x}");
    assert_eq!(nxt_display_len(engine), 0, "{engine:#010x}");
    assert!(nxt_display_ptr(engine).is_null(), "{engine:#010x}");
    assert_eq!(nxt_events_len(engine), 0, "{engine:#010x}");
    assert!(nxt_events_ptr(engine).is_null(), "{engine:#010x}");
    nxt_engine_free(engine);
}

/// A copy of the events buffer closed by the last `nxt_render`.
fn events(engine: u32) -> Vec<u8> {
    let len = nxt_events_len(engine) as usize;
    if len == 0 {
        // The pointer of an empty buffer is unspecified and must not be read.
        return Vec::new();
    }
    let ptr = nxt_events_ptr(engine);
    assert!(!ptr.is_null(), "nxt_events_ptr failed");
    unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()
}

/// Every M1 command once, each valid.
fn m1_commands() -> Vec<u8> {
    let bars = [
        Bar {
            time_ms: 0,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close: 1.5,
            volume: 10.0,
        },
        Bar {
            time_ms: 60_000,
            open: 1.5,
            high: 2.5,
            low: 1.0,
            close: 2.0,
            volume: 20.0,
        },
    ];
    let mut bytes = Vec::new();
    encode_set_bars(&mut bytes, 2, 60_000, &bars);
    encode_pointer(
        &mut bytes,
        &Pointer {
            kind: PointerKind::Move,
            pointer_id: 1,
            x: 10.0,
            y: 20.0,
            buttons: 0,
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
    encode_wheel(&mut bytes, 10.0, 20.0, 0.0, -120.0, 0);
    encode_set_theme(&mut bytes, Theme::Light);
    encode_fit(&mut bytes);
    encode_text_metrics(&mut bytes, 0, 11.0, 52.5, "46925.65");
    encode_invalidate(&mut bytes);
    bytes
}

// --- version ---

#[test]
fn the_abi_version_is_zero() {
    assert_eq!(nxt_abi_version(), 0);
}

// --- frames ---

#[test]
fn a_full_frame_through_the_c_abi() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(engine.0), OK);
    let bytes = frame(engine.0);
    assert_eq!(bytes.len(), nxt_display_len(engine.0) as usize);
    assert_eq!(check_frame(&bytes), Ok(()));
    // An empty chart: every layer painted, a background, the two lines between the plot
    // and the axes, and nothing on the drawings layer or the overlay.
    let ops = decode_display_list(&bytes).expect("the frame decodes");
    assert_eq!(ops.len(), 5, "{ops:?}");
    assert_eq!(
        ops[0],
        DrawOp::Layer {
            layer: 0,
            repaint: true
        }
    );
    assert!(
        matches!(&ops[1], DrawOp::RectBatch { rects, .. } if rects == &[[0.0, 0.0, 800.0, 400.0]])
    );
    assert!(matches!(&ops[2], DrawOp::Lines { lines, .. } if lines.len() == 2));
    for (k, layer) in [(3, 1), (4, 2)] {
        assert_eq!(
            ops[k],
            DrawOp::Layer {
                layer,
                repaint: true
            }
        );
    }

    // Nothing changed: the next frame keeps every layer.
    assert_eq!(render(engine.0), KEPT);
    assert_eq!(nxt_display_len(engine.0), KEPT_LEN);
}

#[test]
fn a_second_resize_gives_a_second_frame() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));

    assert_eq!(resize(engine.0, 1000.0, 600.0, 1.0), OK);
    assert_eq!(render(engine.0), area(1000.0, 600.0));
}

#[test]
fn a_new_engine_renders_an_empty_frame() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(nxt_display_len(engine.0), 0, "before the first render");
    assert_eq!(nxt_render(engine.0), OK);
    assert_eq!(nxt_display_len(engine.0), 0);
}

#[test]
fn a_frame_becomes_empty_again_when_the_area_does() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(engine.0), OK);
    let len = nxt_display_len(engine.0);
    assert!(len > KEPT_LEN);

    assert_eq!(resize(engine.0, 800.0, 0.0, 2.0), OK);
    // The frame changes when it is rendered, not when the command is submitted.
    assert_eq!(nxt_display_len(engine.0), len);
    assert_eq!(nxt_render(engine.0), OK);
    assert_eq!(nxt_display_len(engine.0), 0);
}

#[test]
fn the_display_length_is_that_of_the_last_render() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_display_len(engine.0), 0, "submitted but not rendered");
    assert_eq!(nxt_render(engine.0), OK);
    let len = nxt_display_len(engine.0);
    assert!(len > KEPT_LEN);
    assert_eq!(nxt_display_len(engine.0), len, "asking does not change it");
}

// --- handles ---

#[test]
fn handles_are_never_zero_and_never_repeat_while_alive() {
    let _table = shared();
    let engines: Vec<Owned> = (0..100).map(|_| new_engine()).collect();

    let handles: HashSet<u32> = engines.iter().map(|engine| engine.0).collect();
    assert_eq!(handles.len(), engines.len());
    let slots: HashSet<u32> = handles.iter().map(|&engine| slot_of(engine)).collect();
    assert_eq!(slots.len(), engines.len(), "one slot each");
    for &engine in &handles {
        assert_ne!(generation_of(engine), 0, "{engine:#010x}");
    }
}

#[test]
fn handle_zero_is_invalid() {
    let _table = shared();
    assert_invalid(0);
}

#[test]
fn a_handle_that_was_never_issued_is_invalid() {
    let _table = shared();
    let live = new_engine();
    assert_eq!(resize(live.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(render(live.0), area(800.0, 400.0));
    let len = nxt_display_len(live.0);

    // Generation 0 is never issued, whatever the slot.
    assert_invalid(1);
    assert_invalid(slot_of(live.0));
    assert_invalid(0xFFFF);
    // The slot of a live engine, with a generation it does not have.
    assert_invalid(next_generation(live.0));
    assert_invalid(live.0 ^ 0x8000_0000);

    // None of that touched the engine that owns the slot, the calls to free included: its
    // frame is still there, and it has nothing new to paint.
    assert_eq!(nxt_display_len(live.0), len);
    assert_eq!(shown(&frame(live.0)), area(800.0, 400.0));
    assert_eq!(render(live.0), KEPT);
}

#[test]
fn a_freed_handle_is_invalid() {
    let _table = shared();
    let engine = nxt_engine_new();
    assert_ne!(engine, 0);
    assert_eq!(resize(engine, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(engine), OK);

    nxt_engine_free(engine);
    assert_invalid(engine);
}

#[test]
fn freeing_twice_is_harmless() {
    let _table = shared();
    let other = new_engine();
    assert_eq!(resize(other.0, 800.0, 400.0, 2.0), OK);

    let engine = nxt_engine_new();
    assert_ne!(engine, 0);
    nxt_engine_free(engine);
    nxt_engine_free(engine);
    nxt_engine_free(engine);

    assert_eq!(render(other.0), area(800.0, 400.0));
}

#[test]
fn a_freed_handle_stays_invalid_when_its_slot_is_reused() {
    let _table = alone();

    let old = nxt_engine_new();
    assert_ne!(old, 0);
    assert_eq!(resize(old, 800.0, 400.0, 2.0), OK);
    nxt_engine_free(old);

    let new = new_engine();
    assert_eq!(slot_of(new.0), slot_of(old), "the freed slot is reused");
    assert_ne!(new.0, old);
    assert_eq!(new.0, next_generation(old));

    // The new engine starts from nothing: it does not inherit the old one's area.
    assert_eq!(render(new.0), NOTHING);
    assert_eq!(resize(new.0, 1000.0, 600.0, 1.0), OK);
    assert_eq!(render(new.0), area(1000.0, 600.0));
    let len = nxt_display_len(new.0);

    // The old handle names nothing, and freeing it again does not free the new owner.
    assert_invalid(old);
    nxt_engine_free(old);
    assert_eq!(nxt_display_len(new.0), len);
    assert_eq!(shown(&frame(new.0)), area(1000.0, 600.0));
    assert_eq!(render(new.0), KEPT);
}

#[test]
fn freeing_releases_the_slot() {
    let _table = shared();
    // More engines than the table has slots: this only works if a freed slot is used again.
    for round in 0..MAX_ENGINES + 1_000 {
        let engine = nxt_engine_new();
        assert_ne!(engine, 0, "round {round}");
        nxt_engine_free(engine);
    }
}

#[test]
fn the_table_holds_65536_engines_and_no_more() {
    let _table = alone();

    let mut engines: Vec<Owned> = Vec::new();
    for count in 0..MAX_ENGINES {
        let engine = nxt_engine_new();
        assert_ne!(engine, 0, "engine {count}");
        engines.push(Owned(engine));
    }
    let handles: HashSet<u32> = engines.iter().map(|engine| engine.0).collect();
    assert_eq!(handles.len(), MAX_ENGINES);

    assert_eq!(nxt_engine_new(), 0, "the table is full");
    assert_eq!(nxt_engine_new(), 0, "and stays full");

    // Every one of them works: try the first, one in the middle and the last.
    for index in [0, MAX_ENGINES / 2, MAX_ENGINES - 1] {
        let engine = engines[index].0;
        assert_eq!(resize(engine, 800.0, 400.0, 2.0), OK);
        assert_eq!(render(engine), area(800.0, 400.0));
    }

    // Freeing one makes room for exactly one.
    let middle = engines.swap_remove(MAX_ENGINES / 2);
    let freed = middle.0;
    drop(middle);
    let replacement = new_engine();
    assert_eq!(slot_of(replacement.0), slot_of(freed));
    assert_ne!(replacement.0, freed);
    assert_eq!(nxt_engine_new(), 0, "full again");
}

#[test]
fn two_engines_are_independent() {
    let _table = shared();
    let a = new_engine();
    let b = new_engine();

    assert_eq!(resize(a.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(resize(b.0, 1000.0, 600.0, 1.0), OK);
    assert_eq!(render(a.0), area(800.0, 400.0));
    assert_eq!(render(b.0), area(1000.0, 600.0));

    // Resizing one does not change the other's frame, old or newly rendered.
    assert_eq!(resize(a.0, 80.0, 40.0, 1.0), OK);
    assert_eq!(render(a.0), area(80.0, 40.0));
    assert_eq!(shown(&frame(b.0)), area(1000.0, 600.0));
    assert_eq!(render(b.0), KEPT, "nothing changed for the other");

    // Freeing one leaves the other alive.
    drop(a);
    assert_eq!(resize(b.0, 1000.0, 600.0, 1.0), OK);
    assert_eq!(render(b.0), area(1000.0, 600.0));
}

#[test]
fn calls_on_other_engines_do_not_invalidate_a_buffer() {
    let _table = shared();
    let engine = new_engine();

    // A frame, and the address and length a host would hold on to.
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(engine.0), OK);
    let display = nxt_display_ptr(engine.0);
    let display_len = nxt_display_len(engine.0) as usize;
    assert!(display_len > KEPT_LEN as usize);

    // An input buffer that is written but not yet submitted.
    let pending = resize_bytes(1000.0, 600.0, 1.0);
    let input = nxt_input_reserve(engine.0, pending.len() as u32);
    assert!(!input.is_null());
    unsafe { std::ptr::copy_nonoverlapping(pending.as_ptr(), input, pending.len()) };

    // Other engines come, work and go. Enough of them to make the table grow.
    let others: Vec<Owned> = (0..2_000).map(|_| new_engine()).collect();
    for other in &others {
        assert_eq!(resize(other.0, 80.0, 40.0, 1.0), OK);
        assert_eq!(render(other.0), area(80.0, 40.0));
    }
    drop(others);

    // Both buffers are where they were and hold what they held.
    assert_eq!(nxt_display_ptr(engine.0), display);
    let held = unsafe { std::slice::from_raw_parts(display, display_len) };
    assert_eq!(shown(held), area(800.0, 400.0));
    assert_eq!(nxt_input_submit(engine.0, pending.len() as u32), OK);
    assert_eq!(render(engine.0), area(1000.0, 600.0));
}

#[test]
fn engines_can_be_used_from_several_threads() {
    let _table = shared();
    let threads: Vec<_> = (1..=8u16)
        .map(|n| {
            std::thread::spawn(move || {
                let width = 100.0 * f32::from(n);
                for _ in 0..500 {
                    let engine = new_engine();
                    assert_eq!(resize(engine.0, width, 40.0, 1.0), OK);
                    assert_eq!(render(engine.0), area(width, 40.0));
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("a thread failed");
    }
}

// --- reserve ---

#[test]
fn reserve_returns_a_zeroed_buffer() {
    let _table = shared();
    let engine = new_engine();

    let ptr = nxt_input_reserve(engine.0, 64);
    assert!(!ptr.is_null());
    let buffer = unsafe { std::slice::from_raw_parts_mut(ptr, 64) };
    assert_eq!(buffer, [0u8; 64]);
    buffer.fill(0xFF);

    // A smaller buffer after a larger, written one.
    let ptr = nxt_input_reserve(engine.0, 24);
    assert!(!ptr.is_null());
    let buffer = unsafe { std::slice::from_raw_parts_mut(ptr, 24) };
    assert_eq!(buffer, [0u8; 24]);
    buffer.fill(0xFF);

    // And a larger one again: the bytes past the 24 were written two reserves ago.
    let ptr = nxt_input_reserve(engine.0, 64);
    assert!(!ptr.is_null());
    let buffer = unsafe { std::slice::from_raw_parts(ptr, 64) };
    assert_eq!(buffer, [0u8; 64]);
}

#[test]
fn a_second_reserve_replaces_the_first() {
    let _table = shared();
    let engine = new_engine();

    // 48 bytes: two valid commands.
    let mut two = resize_bytes(800.0, 400.0, 2.0);
    two.extend_from_slice(&resize_bytes(1000.0, 600.0, 1.0));
    write_input(engine.0, &two);

    // A shorter reserve shrinks the buffer: the old length can no longer be submitted.
    assert!(!nxt_input_reserve(engine.0, 24).is_null());
    assert_eq!(nxt_input_submit(engine.0, 48), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, 25), TRUNCATED);
    // What can be submitted is 24 zero bytes, not the old command: tag 0 is refused.
    assert_eq!(nxt_input_submit(engine.0, 24), UNKNOWN_TAG);
    assert_eq!(render(engine.0), NOTHING);
}

#[test]
fn a_zero_length_reserve_succeeds() {
    let _table = shared();
    let engine = new_engine();

    assert!(!nxt_input_reserve(engine.0, 0).is_null());
    assert_eq!(nxt_input_submit(engine.0, 0), OK);
    assert_eq!(nxt_input_submit(engine.0, 1), TRUNCATED);
}

#[test]
fn reserve_accepts_the_longest_buffer() {
    let _table = shared();
    let engine = new_engine();

    let len = MAX_INPUT_LEN as usize;
    assert_eq!(len, 1 << 24);
    let ptr = nxt_input_reserve(engine.0, MAX_INPUT_LEN);
    assert!(!ptr.is_null());
    let buffer = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
    assert!(buffer.iter().all(|&byte| byte == 0));

    buffer[len - 1] = 0xFF;

    // All of it can be submitted. It starts with zero bytes, and tag 0 is refused, so the
    // status is `UnknownTag`; one byte more than was reserved is `Truncated`.
    assert_eq!(nxt_input_submit(engine.0, MAX_INPUT_LEN), UNKNOWN_TAG);
    assert_eq!(nxt_input_submit(engine.0, MAX_INPUT_LEN + 1), TRUNCATED);
}

#[test]
fn reserve_refuses_a_buffer_that_is_too_long() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);

    for len in [MAX_INPUT_LEN + 1, 1 << 31, u32::MAX] {
        assert!(nxt_input_reserve(engine.0, len).is_null(), "{len}");
    }

    // The engine still works.
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(resize(engine.0, 1000.0, 600.0, 1.0), OK);
    assert_eq!(render(engine.0), area(1000.0, 600.0));
}

/// SetBars of `count` one-minute bars.
fn many_bars(count: usize) -> Vec<u8> {
    let bars: Vec<Bar> = (0..count)
        .map(|i| Bar {
            time_ms: i as i64 * 60_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        })
        .collect();
    let mut bytes = Vec::new();
    encode_set_bars(&mut bytes, 2, 60_000, &bars);
    bytes
}

#[test]
fn a_submit_larger_than_64_kib_releases_the_input_buffer() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 1.0), OK);
    // 2,000 bars are 96,024 bytes.
    let large = many_bars(2_000);
    assert!(large.len() > 64 * 1024);
    assert_eq!(submit(engine.0, &large), OK);
    // Applied, then released: the same bytes cannot be applied a second time.
    assert_eq!(nxt_input_submit(engine.0, large.len() as u32), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, 8), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, 0), OK);
    // The data is there, and a small reserve afterwards works as before.
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(resize(engine.0, 900.0, 400.0, 1.0), OK);
    assert_eq!(nxt_input_submit(engine.0, 24), OK, "a small buffer is kept");
    assert_eq!(render(engine.0), area(900.0, 400.0));
    // A rejected large submit releases it too.
    let mut bad = large.clone();
    bad[0] = 0xEE;
    assert_eq!(submit(engine.0, &bad), UNKNOWN_TAG);
    assert_eq!(nxt_input_submit(engine.0, 8), TRUNCATED);
    // Exactly 64 KiB is kept.
    let mut exact = Vec::new();
    while exact.len() < 64 * 1024 {
        encode_invalidate(&mut exact);
    }
    assert_eq!(exact.len(), 64 * 1024);
    assert_eq!(submit(engine.0, &exact), OK);
    assert_eq!(nxt_input_submit(engine.0, exact.len() as u32), OK);
}

#[test]
fn a_refused_reserve_leaves_nothing_to_submit() {
    let _table = shared();
    let engine = new_engine();
    write_input(engine.0, &resize_bytes(800.0, 400.0, 2.0));

    assert!(nxt_input_reserve(engine.0, MAX_INPUT_LEN + 1).is_null());

    // The buffer written before the refused reserve is gone, not waiting to be applied.
    assert_eq!(nxt_input_submit(engine.0, 24), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, 0), OK);
    assert_eq!(render(engine.0), NOTHING);
}

// --- submit ---

#[test]
fn submitting_more_than_was_reserved_is_truncated() {
    let _table = shared();
    let engine = new_engine();

    // Nothing reserved yet.
    assert_eq!(nxt_input_submit(engine.0, 1), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, u32::MAX), TRUNCATED);

    write_input(engine.0, &resize_bytes(800.0, 400.0, 2.0));
    assert_eq!(nxt_input_submit(engine.0, 25), TRUNCATED);
    assert_eq!(nxt_input_submit(engine.0, u32::MAX), TRUNCATED);
    // Nothing was applied by the refused submits.
    assert_eq!(render(engine.0), NOTHING);

    // Exactly what was reserved is fine.
    assert_eq!(nxt_input_submit(engine.0, 24), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));
}

#[test]
fn submitting_a_prefix_applies_only_the_prefix() {
    let _table = shared();
    let engine = new_engine();

    let mut two = resize_bytes(800.0, 400.0, 2.0);
    two.extend_from_slice(&resize_bytes(1000.0, 600.0, 1.0));
    write_input(engine.0, &two);

    assert_eq!(nxt_input_submit(engine.0, 24), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));

    // A prefix that ends inside the second command applies nothing, the first command
    // included: a resize, even to the same size, would paint everything again.
    assert_eq!(nxt_input_submit(engine.0, 40), TRUNCATED);
    assert_eq!(render(engine.0), KEPT);
}

#[test]
fn submitting_does_not_consume_the_buffer() {
    let _table = shared();
    let engine = new_engine();

    let mut two = resize_bytes(800.0, 400.0, 2.0);
    two.extend_from_slice(&resize_bytes(1000.0, 600.0, 1.0));
    write_input(engine.0, &two);

    // The same bytes twice: the same commands are applied twice.
    assert_eq!(nxt_input_submit(engine.0, 48), OK);
    assert_eq!(nxt_input_submit(engine.0, 48), OK);
    assert_eq!(render(engine.0), area(1000.0, 600.0));

    // The buffer still holds both commands, so its first half can be submitted on its own
    // and then all of it once more.
    assert_eq!(nxt_input_submit(engine.0, 24), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(nxt_input_submit(engine.0, 48), OK);
    assert_eq!(render(engine.0), area(1000.0, 600.0));
}

#[test]
fn submitting_nothing_is_ok() {
    let _table = shared();
    let engine = new_engine();

    assert_eq!(nxt_input_submit(engine.0, 0), OK, "nothing reserved");
    assert_eq!(render(engine.0), NOTHING);

    write_input(engine.0, &resize_bytes(800.0, 400.0, 2.0));
    assert_eq!(nxt_input_submit(engine.0, 0), OK, "a command reserved");
    // No byte was submitted, so the command in the buffer was not applied.
    assert_eq!(render(engine.0), NOTHING);
}

#[test]
fn an_unknown_command_is_reported_and_changes_nothing() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));

    assert_eq!(submit(engine.0, &UNKNOWN_COMMAND), UNKNOWN_TAG);
    assert_eq!(render(engine.0), KEPT);

    // Also when a valid command comes first: a buffer is applied whole or not at all.
    let mut mixed = resize_bytes(1000.0, 600.0, 1.0);
    mixed.extend_from_slice(&UNKNOWN_COMMAND);
    assert_eq!(submit(engine.0, &mixed), UNKNOWN_TAG);
    assert_eq!(render(engine.0), KEPT);
    assert_eq!(
        submit(engine.0, &{
            let mut bytes = Vec::new();
            encode_invalidate(&mut bytes);
            bytes
        }),
        OK
    );
    assert_eq!(render(engine.0), area(800.0, 400.0), "still the old size");
}

// --- events ---

#[test]
fn a_valid_engine_has_an_events_buffer_that_is_empty_until_there_are_events() {
    let _table = shared();
    let engine = new_engine();

    // Before the first render there are no events. The pointer is not null, so that null
    // still means an invalid handle, but with a length of 0 it must not be read.
    assert_eq!(nxt_events_len(engine.0), 0);
    assert!(!nxt_events_ptr(engine.0).is_null());

    // A chart without bars has no text to measure and no pointer over it.
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_events_len(engine.0), 0, "submitted but not rendered");
    assert_eq!(nxt_render(engine.0), OK);
    assert_eq!(nxt_events_len(engine.0), 0);
    assert_eq!(nxt_events_len(engine.0), 0, "asking does not change it");
    assert!(!nxt_events_ptr(engine.0).is_null());
    assert_eq!(decode_events(&events(engine.0)), Ok(vec![]));

    // Reading the events leaves the frame as it was.
    assert_eq!(shown(&frame(engine.0)), area(800.0, 400.0));
    assert_eq!(render(engine.0), KEPT);
}

#[test]
fn the_events_of_a_real_frame_come_through_the_c_abi() {
    let _table = shared();
    let engine = new_engine();
    let other = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(resize(other.0, 800.0, 400.0, 2.0), OK);

    // Bars have prices, and prices are text the engine cannot measure itself.
    let mut bytes = Vec::new();
    let bars: Vec<Bar> = (0..40)
        .map(|i| Bar {
            time_ms: 1_797_724_800_000 + i * 60_000,
            open: 100.0 + i as f64,
            high: 102.0 + i as f64,
            low: 99.0 + i as f64,
            close: 101.0 + i as f64,
            volume: 1_500.0,
        })
        .collect();
    encode_set_bars(&mut bytes, 2, 60_000, &bars);
    assert_eq!(submit(engine.0, &bytes), OK);
    assert_eq!(nxt_events_len(engine.0), 0, "submitted but not rendered");

    assert_eq!(nxt_render(engine.0), OK);
    let len = nxt_events_len(engine.0);
    assert_ne!(len, 0);
    assert_eq!(len % 8, 0);
    assert_eq!(nxt_events_len(engine.0), len, "asking does not change it");
    let ptr = nxt_events_ptr(engine.0);
    assert!(!ptr.is_null());
    assert_eq!(nxt_events_ptr(engine.0), ptr, "nor does it move the buffer");

    let bytes = events(engine.0);
    let decoded = decode_events(&bytes).expect("the events decode");
    assert!(decoded.len() >= 17, "{decoded:?}");
    let mut texts = Vec::new();
    let mut live = Vec::new();
    for event in &decoded {
        match event {
            Event::MeasureText { font, size, text } => {
                assert_eq!((*font, *size), (0, 12.0));
                texts.push(text.as_str());
            }
            // Forty bars do not fill the view, so the engine asks for older ones, and the
            // first frame reports what is in view.
            Event::NeedHistory { .. } | Event::RangeChanged { .. } => live.push(event.clone()),
            other => panic!("not a MeasureText: {other:?}"),
        }
    }
    assert_eq!(
        live,
        [
            Event::NeedHistory {
                before_ms: 1_797_724_800_000,
                count: 300
            },
            Event::RangeChanged {
                from_ms: 1_797_724_800_000,
                to_ms: 1_797_724_800_000 + 39 * 60_000,
                first_index: 0,
                last_index: 39
            }
        ]
    );
    // Every digit once, and the letters of the readout.
    for digit in ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "Vol"] {
        assert_eq!(
            texts.iter().filter(|text| **text == digit).count(),
            1,
            "{digit}"
        );
    }

    // The frame is there as well, and so is the other engine's silence.
    assert_eq!(shown(&frame(engine.0)), area(800.0, 400.0));
    assert_eq!(nxt_render(other.0), OK);
    assert_eq!(nxt_events_len(other.0), 0);

    // A handle that is wrong reports nothing, with the events of the right one in place.
    for handle in [
        0,
        next_generation(engine.0),
        engine.0 ^ 0x8000_0000,
        0xFFFF_FFFF,
    ] {
        assert_eq!(nxt_events_len(handle), 0, "{handle:#010x}");
        assert!(nxt_events_ptr(handle).is_null(), "{handle:#010x}");
    }
    assert_eq!(events(engine.0), bytes);

    // The host answers; the next render lays the frame out again and has nothing to ask.
    let mut answers = Vec::new();
    for text in &texts {
        encode_text_metrics(
            &mut answers,
            0,
            12.0,
            7.0 * text.chars().count() as f32,
            text,
        );
    }
    assert_eq!(submit(engine.0, &answers), OK);
    assert_eq!(
        events(engine.0),
        bytes,
        "submitting does not touch the events"
    );
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(nxt_events_len(engine.0), 0);
    assert!(!nxt_events_ptr(engine.0).is_null());
    assert_eq!(render(engine.0), KEPT);
}

#[test]
fn the_events_functions_treat_handle_zero_as_invalid() {
    let _table = shared();
    assert_eq!(nxt_events_len(0), 0);
    assert!(nxt_events_ptr(0).is_null());
}

#[test]
fn the_events_functions_treat_a_handle_that_was_never_issued_as_invalid() {
    let _table = shared();
    let live = new_engine();
    assert_eq!(resize(live.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(live.0), OK);

    // The slot of a live engine under another generation, and a slot that was never used.
    for handle in [next_generation(live.0), live.0 ^ 0x8000_0000, 0xFFFF_FFFF] {
        assert_eq!(nxt_events_len(handle), 0, "{handle:#010x}");
        assert!(nxt_events_ptr(handle).is_null(), "{handle:#010x}");
    }
    // None of that touched the engine that owns the slot.
    assert!(!nxt_events_ptr(live.0).is_null());
    assert_eq!(shown(&frame(live.0)), area(800.0, 400.0));
    assert_eq!(render(live.0), KEPT);
}

#[test]
fn the_events_functions_treat_a_freed_handle_as_invalid() {
    let _table = shared();
    let engine = nxt_engine_new();
    assert_ne!(engine, 0);
    assert_eq!(resize(engine, 800.0, 400.0, 2.0), OK);
    assert_eq!(nxt_render(engine), OK);
    assert!(!nxt_events_ptr(engine).is_null());

    nxt_engine_free(engine);
    assert_eq!(nxt_events_len(engine), 0);
    assert!(nxt_events_ptr(engine).is_null());
    assert_invalid(engine);
}

// --- the M1 commands through the C ABI ---

#[test]
fn the_m1_commands_are_accepted_through_the_c_abi() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    assert_eq!(submit(engine.0, &m1_commands()), OK);
    // Two bars in the light theme: a frame that paints the area, with a clip for the plot
    // and questions about the width of its texts.
    assert_eq!(render(engine.0), area(800.0, 400.0));
    let ops = decode_display_list(&frame(engine.0)).expect("the frame decodes");
    assert!(ops.iter().any(|op| matches!(op, DrawOp::ClipSet { .. })));
    assert!(ops.iter().any(|op| matches!(op, DrawOp::Text { .. })));
    assert_ne!(nxt_events_len(engine.0), 0);
}

#[test]
fn a_malformed_m1_command_is_reported_and_changes_nothing() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);

    // A resize to another size, then a SetTheme for a theme that does not exist.
    let mut bytes = resize_bytes(640.0, 480.0, 1.0);
    bytes.extend_from_slice(&[0x06, 0x00, 0, 0, 8, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(submit(engine.0, &bytes), BAD_PAYLOAD);
    assert_eq!(render(engine.0), area(800.0, 400.0));
}

// --- text metrics changed ---

/// The strings a render asked to have measured.
fn asked(engine: u32) -> Vec<String> {
    decode_events(&events(engine))
        .expect("the events decode")
        .into_iter()
        .filter_map(|event| match event {
            Event::MeasureText { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// Answers every string with 7 pixels a character.
fn answer(engine: u32, texts: &[String]) {
    let mut answers = Vec::new();
    for text in texts {
        let width = 7.0 * text.chars().count() as f32;
        encode_text_metrics(&mut answers, 0, 12.0, width, text);
    }
    assert_eq!(submit(engine, &answers), OK);
}

#[test]
fn an_invalidate_with_the_text_metrics_flag_asks_for_every_width_again() {
    let _table = shared();
    let engine = new_engine();
    assert_eq!(resize(engine.0, 800.0, 400.0, 2.0), OK);
    let bars: Vec<Bar> = (0..40)
        .map(|i| Bar {
            time_ms: 1_797_724_800_000 + i * 60_000,
            open: 100.0 + i as f64,
            high: 102.0 + i as f64,
            low: 99.0 + i as f64,
            close: 101.0 + i as f64,
            volume: 1_500.0,
        })
        .collect();
    let mut bytes = Vec::new();
    encode_set_bars(&mut bytes, 2, 60_000, &bars);
    assert_eq!(submit(engine.0, &bytes), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    let first = asked(engine.0);
    assert!(first.contains(&"0".to_owned()), "{first:?}");
    answer(engine.0, &first);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(asked(engine.0), [] as [String; 0]);

    // Without the flag: everything is painted again and nothing is asked.
    let mut plain = Vec::new();
    encode_invalidate(&mut plain);
    assert_eq!(submit(engine.0, &plain), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(asked(engine.0), [] as [String; 0]);

    // With it: flags 1 in the header, and the same questions as the first frame.
    let mut changed = Vec::new();
    encode_invalidate_text_metrics(&mut changed);
    assert_eq!(changed, [0x09, 0x00, 0x01, 0x00, 0, 0, 0, 0]);
    assert_eq!(submit(engine.0, &changed), OK);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(asked(engine.0), first);
    answer(engine.0, &first);
    assert_eq!(render(engine.0), area(800.0, 400.0));
    assert_eq!(render(engine.0), KEPT);

    // Any other flag is refused, and nothing in the buffer is applied.
    for flags in [2u8, 3, 0x80] {
        let mut bad = resize_bytes(640.0, 480.0, 1.0);
        bad.extend_from_slice(&[0x09, 0x00, flags, 0x00, 0, 0, 0, 0]);
        assert_eq!(submit(engine.0, &bad), BAD_PAYLOAD, "flags {flags}");
    }
    assert_eq!(render(engine.0), KEPT);
}
