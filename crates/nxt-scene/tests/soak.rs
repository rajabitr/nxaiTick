//! A day of trades in a few seconds: 864,000 trades, ten a second on average, into a
//! one-minute chart that is rendered once a minute and panned now and then.
//!
//! The candles must match a model built plainly from the same trades, with no minute
//! missing and none twice, and the memory the program holds must grow with the number of
//! candles and nothing else.
//!
//! This file is its own program, so its allocator counts for this test only. `unsafe` is
//! needed to install an allocator and for nothing else, so the file opts out of the
//! workspace lint.
#![allow(unsafe_code)]

use nxt_protocol::{
    decode_events, encode_prepend_bars, encode_resize, encode_set_bars, encode_text_metrics,
    encode_tick, encode_wheel, Event, Status, PRICE_PRECISION_AUTO,
};
use nxt_scene::Engine;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Bytes allocated and not yet freed, by the whole program.
static LIVE: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(new_size, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// 2026-12-20 00:00 UTC.
const DAY_START: i64 = 1_797_724_800_000;
const MINUTE: i64 = 60_000;
const MINUTES: usize = 1_440;
/// Trades are 100 ms apart on average.
const TRADES: i64 = 864_000;

/// Live bytes may grow by this much per candle...
const BYTES_PER_CANDLE: usize = 64;
/// ...plus this much for storage that comes in blocks and buffers that reach their size.
const SLACK_BYTES: usize = 96 * 1024;

/// SplitMix64: the same numbers on every target.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One candle of the model.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Candle {
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

/// Renders as a host does, answering every MeasureText, and answers a NeedHistory with
/// "no more history".
fn paint(engine: &mut Engine) {
    for _ in 0..3 {
        engine.render();
        let mut answers = Vec::new();
        for event in decode_events(engine.events_bytes()).expect("the events decode") {
            match event {
                Event::MeasureText { font, size, text } => {
                    let width = text.chars().count() as f32 * 7.0 * size / 12.0;
                    encode_text_metrics(&mut answers, font, size, width, &text);
                }
                Event::NeedHistory { .. } => encode_prepend_bars(&mut answers, true, &[]),
                _ => {}
            }
        }
        if answers.is_empty() {
            return;
        }
        assert_eq!(engine.submit(&answers), Status::Ok);
    }
}

#[test]
fn a_day_of_trades_makes_every_minute_once_in_memory_linear_in_candles() {
    let mut engine = Engine::new();
    let mut setup = Vec::new();
    encode_resize(&mut setup, 1000.0, 500.0, 2.0);
    encode_set_bars(&mut setup, PRICE_PRECISION_AUTO, MINUTE, &[]);
    assert_eq!(engine.submit(&setup), Status::Ok);
    paint(&mut engine);

    let mut rng = Rng(2026);
    let mut model: Vec<Candle> = Vec::with_capacity(MINUTES);
    let mut buffer: Vec<u8> = Vec::with_capacity(64);
    let mut price_cents: i64 = 4_692_500;
    let mut late = 0u64;
    // `(candles, live bytes)` at the end of each hour.
    let mut samples: Vec<(usize, usize)> = Vec::with_capacity(32);
    let mut pan = Vec::new();
    encode_wheel(&mut pan, 500.0, 200.0, -400.0, 0.0, 0);
    let mut back = Vec::new();
    encode_wheel(&mut back, 500.0, 200.0, 400.0, 0.0, 0);

    for k in 0..TRADES {
        // A trade every 100 ms with up to 99 ms of jitter, so trades are in order and
        // every minute has some. One in a thousand arrives two minutes late.
        let mut time = DAY_START + k * 100 + rng.below(100) as i64;
        let is_late = rng.below(1_000) == 0 && time >= DAY_START + 2 * MINUTE;
        if is_late {
            time -= 2 * MINUTE;
        }
        price_cents = (price_cents + rng.below(41) as i64 - 20).max(100);
        let price = price_cents as f64 / 100.0;
        let size = (1 + rng.below(500)) as f64 / 1000.0;

        buffer.clear();
        encode_tick(&mut buffer, time, price, size);
        assert_eq!(engine.submit(&buffer), Status::Ok);

        // The model: a late trade, older than the current candle's start, is ignored.
        let minute = ((time - DAY_START) / MINUTE) as usize;
        match model.len().checked_sub(1) {
            Some(last) if minute < last => late += 1,
            Some(last) if minute == last => {
                let candle = &mut model[last];
                candle.high = candle.high.max(price);
                candle.low = candle.low.min(price);
                candle.close = price;
                candle.volume += size;
            }
            _ => {
                assert_eq!(minute, model.len(), "a minute with no trade");
                model.push(Candle {
                    open: price,
                    high: price,
                    low: price,
                    close: price,
                    volume: size,
                });
            }
        }

        // Once a minute a frame; now and then a pan back and, later, forward again.
        if (k + 1) % 600 == 0 {
            let minutes = ((k + 1) / 600) as usize;
            if minutes.is_multiple_of(97) {
                assert_eq!(engine.submit(&pan), Status::Ok);
            } else if minutes % 97 == 13 {
                assert_eq!(engine.submit(&back), Status::Ok);
            }
            paint(&mut engine);
            if minutes.is_multiple_of(60) {
                samples.push((engine.base().len(), LIVE.load(Ordering::Relaxed)));
            }
        }
    }

    // Every minute once, as the model has it.
    let series = engine.base();
    assert_eq!(series.len(), MINUTES);
    assert_eq!(model.len(), MINUTES);
    for (i, (bar, candle)) in series.bars(0..MINUTES).zip(&model).enumerate() {
        assert_eq!(bar.time, DAY_START + i as i64 * MINUTE, "candle {i}");
        let got = Candle {
            open: bar.open,
            high: bar.high,
            low: bar.low,
            close: bar.close,
            volume: bar.volume,
        };
        assert_eq!(got, *candle, "candle {i}");
    }
    assert_eq!(series.ignored_ticks(), late);
    assert!(late > 0);

    // Memory grows with the candles and nothing else.
    let (first_candles, first_live) = samples[0];
    let mut most = 0.0f64;
    for &(candles, live) in &samples {
        let allowed = first_live + BYTES_PER_CANDLE * (candles - first_candles) + SLACK_BYTES;
        assert!(
            live <= allowed,
            "{live} bytes held after {candles} candles; at most {allowed}"
        );
        if candles > first_candles {
            most = most.max((live as f64 - first_live as f64) / (candles - first_candles) as f64);
        }
    }
    eprintln!(
        "soak: {} samples, first {first_live} bytes at {first_candles} candles, last {:?}, \
         most {most:.1} bytes per candle, {late} late trades",
        samples.len(),
        samples.last()
    );
}
