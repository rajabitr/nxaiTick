//! After construction and warm-up, updates allocate nothing, for new bars and for replaced
//! ones.
//!
//! This file is its own program, so its allocator counts for these tests only. `unsafe` is
//! needed to install an allocator and for nothing else, so the file opts out of the
//! workspace lint.
#![allow(unsafe_code)]

mod common;

use common::{cases, fixed_series, make};
use nxt_indicators::UpdateKind;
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

#[test]
fn updates_allocate_nothing_after_warm_up() {
    let bars = fixed_series();
    let (warm, measured) = bars.split_at(2_000);
    for (kind, params) in cases() {
        // A volume profile over the whole series keeps every bar, so its list keeps growing.
        if kind == 12 && params.get(2) == Some(&0.0) {
            continue;
        }
        let mut ind = make(kind, &params);
        for bar in warm {
            ind.update(bar, UpdateKind::New);
        }
        let n = allocations(|| {
            for bar in measured {
                let mut live = *bar;
                live.close = bar.open;
                ind.update(&live, UpdateKind::New);
                ind.update(bar, UpdateKind::ReplaceLast);
                ind.update(bar, UpdateKind::ReplaceLast);
            }
        });
        assert_eq!(n, 0, "kind {kind} {params:?} allocated {n} times");
    }
}
