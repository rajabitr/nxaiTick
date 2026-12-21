//! Decoding commands allocates nothing: not while a buffer is validated and not while its
//! commands are read.
//!
//! This file is its own program, so its allocator counts for these tests only. `unsafe` is
//! needed to install an allocator and for nothing else, so the file opts out of the
//! workspace lint.
#![allow(unsafe_code)]

use nxt_protocol::{
    decode_commands, encode_fit, encode_invalidate, encode_pointer, encode_resize, encode_set_bars,
    encode_set_theme, encode_text_metrics, encode_wheel, Bar, Command, DecodeError, Pointer,
    PointerKind, PointerType, Theme,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// Allocations made by this thread. Tests run on their own threads, so one test does
    /// not see the allocations of another.
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

/// The system allocator, counting every request for memory.
struct Counting;

fn count() {
    // `try_with`: a thread that is shutting down may allocate after its counter is gone.
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// How many times `body` asks for memory.
fn allocations(body: impl FnOnce()) -> u64 {
    let before = ALLOCATIONS.with(Cell::get);
    body();
    ALLOCATIONS.with(Cell::get) - before
}

/// Every command once, with 10,000 bars in the SetBars.
fn every_command() -> Vec<u8> {
    let bars: Vec<Bar> = (0..10_000)
        .map(|i| Bar {
            time_ms: 1_767_225_600_000 + i * 60_000,
            open: 100.0 + i as f64,
            high: 101.0 + i as f64,
            low: 99.0 + i as f64,
            close: 100.5 + i as f64,
            volume: 10.0 * i as f64,
        })
        .collect();
    let mut buf = Vec::new();
    encode_resize(&mut buf, 800.0, 400.0, 2.0);
    encode_set_bars(&mut buf, 2, 60_000, &bars);
    encode_pointer(
        &mut buf,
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
    encode_wheel(&mut buf, 10.0, 20.0, 0.0, -120.0, 0);
    encode_set_theme(&mut buf, Theme::Light);
    encode_fit(&mut buf);
    encode_text_metrics(&mut buf, 0, 11.0, 52.5, "46925.65 é€日🙂");
    encode_invalidate(&mut buf);
    buf
}

#[test]
fn the_counter_sees_an_allocation() {
    // Without this, the tests below would pass with an allocator that counts nothing.
    let mut kept = Vec::new();
    assert!(allocations(|| kept.push(Box::new(7u64))) >= 1);
    assert_eq!(*kept[0], 7);
    assert_eq!(allocations(|| ()), 0);
}

#[test]
fn decoding_every_command_and_10_000_bars_allocates_nothing() {
    let buf = every_command();
    assert_eq!(
        buf.len(),
        24 + (24 + 10_000 * 48) + 40 + 32 + 16 + 8 + 48 + 8
    );

    let mut commands = 0u32;
    let mut bars_seen = 0u32;
    let mut checksum = 0.0f64;
    let mut text_len = 0usize;
    let count = allocations(|| {
        let decoded = decode_commands(&buf).expect("a valid buffer");
        // A second walk from a clone, as a caller that needs two passes would do.
        for command in decoded.clone().chain(decoded) {
            commands += 1;
            match command {
                Command::SetBars { bars, .. } => {
                    for bar in bars.iter().rev().chain(bars) {
                        bars_seen += 1;
                        checksum += bar.close - bar.open + bar.volume;
                    }
                    checksum += bars.get(9_999).map_or(0.0, |bar| bar.high);
                }
                Command::TextMetrics { text, width, .. } => {
                    text_len += text.len();
                    checksum += f64::from(width);
                }
                Command::Resize { width, .. } => checksum += f64::from(width),
                Command::Pointer(pointer) => checksum += f64::from(pointer.x),
                Command::Wheel { dy, .. } => checksum += f64::from(dy),
                Command::SetTheme { .. } | Command::Fit | Command::Invalidate { .. } => {}
                Command::UpdateBars { bars } | Command::PrependBars { bars, .. } => {
                    bars_seen += bars.len() as u32;
                }
                Command::Tick { price, .. } => checksum += price,
                Command::SetTimeZone { entries } => {
                    checksum += entries
                        .iter()
                        .map(|e| f64::from(e.offset_seconds))
                        .sum::<f64>();
                }
                Command::SetSymbol { name, .. } => text_len += name.len(),
                Command::SetInterval { .. } | Command::SetFeedState { .. } => {}
                _ => unreachable!("every_command holds none of the chart commands"),
            }
        }
    });

    assert_eq!(count, 0, "decoding allocated {count} times");
    // The work was really done.
    assert_eq!(commands, 16);
    assert_eq!(bars_seen, 40_000);
    assert_eq!(text_len, 2 * 21);
    assert!(checksum.is_finite() && checksum > 0.0);
}

#[test]
fn rejecting_a_buffer_allocates_nothing() {
    let mut buf = every_command();
    // The last bar gets the time of the one before it: the fault is 10,000 bars in.
    let last_bar = 24 + 24 + 9_999 * 48;
    let previous_time = buf[last_bar - 48..last_bar - 40].to_vec();
    buf[last_bar..last_bar + 8].copy_from_slice(&previous_time);

    let mut result = None;
    let count = allocations(|| result = Some(decode_commands(&buf).map(|_| ())));
    assert_eq!(result, Some(Err(DecodeError::BadPayload)));
    assert_eq!(count, 0, "rejecting allocated {count} times");

    // Cut short in the middle of the bars.
    let count = allocations(|| result = Some(decode_commands(&buf[..5_000]).map(|_| ())));
    assert_eq!(result, Some(Err(DecodeError::Truncated)));
    assert_eq!(count, 0, "rejecting allocated {count} times");
}
