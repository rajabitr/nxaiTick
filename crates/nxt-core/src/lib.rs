//! Data and math under the nxaiTick scene: candle storage, the two scales, axis ticks and
//! label text. Nothing here draws, speaks a protocol or knows a platform.
//!
//! - [`Series`] stores candles in chunked columns, finds bars by time and answers range
//!   queries such as the high and low of the visible bars.
//! - [`TimeScale`] lays bars out horizontally by index and handles pan, zoom and fit.
//! - [`PriceScale`] maps prices to vertical pixels, automatically or under manual control.
//! - [`price_ticks`] and [`time_ticks`] choose where the axes put labels.
//! - [`format_price`], [`format_volume`], [`format_time_tick`] and [`format_date_time`]
//!   write the labels.
//! - [`TimeZone`] converts instants to local time with a table of offsets.
//! - [`Period`] cuts time into buckets; [`Resampler`] builds longer bars from base bars
//!   and [`CandleBuilder`] builds base bars from trades.
//! - [`ValueMap`] puts a [`ScaleMode`] (normal, log, percent, indexed) in front of a price
//!   scale, and [`log_ticks`] labels a log scale.
//! - [`HeikinAshi`] keeps the Heikin Ashi bars of a series.
//! - [`Derived`] keeps the Renko, Kagi, Line Break or Point & Figure elements of a series.
//! - [`align_compare`] aligns a second instrument to the chart's bars by time.
//!
//! # Conventions
//!
//! - Time is `i64` milliseconds since the Unix epoch. It is shown in UTC unless a
//!   [`TimeZone`] is given.
//! - Prices and pixel positions are `f64`. Pixels are CSS pixels.
//! - X is measured from the left edge of the plot and grows to the right. Bar `i` is
//!   centered at [`TimeScale::index_to_x`]`(i)` and is one bar spacing wide.
//! - Y grows downwards. A [`PriceScale`] draws its maximum at `top` and its minimum at
//!   `top + height`.
//! - A range of bars is a half-open `Range<usize>` of indexes. A *logical index* is an `i64`
//!   that may point before the first bar or after the last one.
//!
//! # Guarantees
//!
//! - No function panics, whatever it is given. Setters ignore NaN and clamp infinities, so
//!   no state ever holds a non-finite number.
//! - Results are bit-identical on every target. Powers of ten come from tables and loops;
//!   the logarithms and exponentials of the log scale come from the pure-Rust `libm` crate,
//!   never from the platform's math library (`clippy.toml` forbids the `std` ones).
//!
//! # Example
//!
//! One frame's worth of work for a 4-hour chart:
//!
//! ```
//! use nxt_core::{
//!     format_price, format_time_tick, price_ticks, time_ticks, Bar, PriceScale, Series,
//!     TimeScale, DEFAULT_PRICE_TICK_SPACING, DEFAULT_TIME_TICK_SPACING,
//! };
//!
//! const FOUR_HOURS: i64 = 4 * 60 * 60 * 1000;
//! const START: i64 = 1_797_724_800_000; // 2026-12-20 00:00 UTC
//!
//! // Load 300 bars.
//! let bars: Vec<Bar> = (0..300)
//!     .map(|i| {
//!         let base = 46_000.0 + 5.0 * i as f64;
//!         Bar {
//!             time: START + i * FOUR_HOURS,
//!             open: base,
//!             high: base + 40.0,
//!             low: base - 30.0,
//!             close: base + 10.0,
//!             volume: 1_000.0 + i as f64,
//!         }
//!     })
//!     .collect();
//! let mut series = Series::new();
//! series.set_bars(&bars, FOUR_HOURS, Some(2))?;
//!
//! // Lay the bars out on a 900 × 400 plot, showing the default last 150 bars.
//! let mut time_scale = TimeScale::new();
//! time_scale.set_width(900.0);
//! time_scale.set_bar_count(series.len());
//! time_scale.fit_default();
//! let visible = time_scale.visible_range();
//! assert_eq!(visible, 150..300);
//!
//! // Fit the price scale to the visible bars.
//! let mut price_scale = PriceScale::new();
//! price_scale.set_pane(0.0, 400.0);
//! price_scale.fit(series.high_low(visible.clone()));
//! let last = series.last().expect("the series has bars");
//! let y = price_scale.price_to_y(last.close);
//! assert!(y > 0.0 && y < 400.0);
//!
//! // Price labels.
//! let ticks = price_ticks(
//!     price_scale.min(),
//!     price_scale.max(),
//!     price_scale.height(),
//!     DEFAULT_PRICE_TICK_SPACING,
//! );
//! assert_eq!(ticks.step(), 200.0);
//! let decimals = series.price_precision().unwrap_or(ticks.decimals());
//! let mut label = String::new();
//! format_price(&mut label, ticks.value(0).expect("there are ticks"), decimals);
//! assert_eq!(label, "46800.00");
//!
//! // Time labels.
//! let mut time_marks = Vec::new();
//! if let Some(range) = time_scale.visible_logical_range() {
//!     time_ticks(
//!         &series,
//!         range,
//!         time_scale.bar_spacing(),
//!         DEFAULT_TIME_TICK_SPACING,
//!         &mut time_marks,
//!     );
//! }
//! let labels: Vec<String> = time_marks
//!     .iter()
//!     .map(|tick| {
//!         let mut text = String::new();
//!         format_time_tick(&mut text, tick.time, tick.level);
//!         text
//!     })
//!     .collect();
//! // Every third day of the month, and the month's name where a month starts.
//! assert_eq!(labels, ["16", "19", "22", "25", "28", "Feb", "4", "7"]);
//! # Ok::<(), nxt_core::SeriesError>(())
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod calendar;
mod clamp;
pub mod compare;
pub mod derived;
pub mod format;
pub mod heikin_ashi;
mod num;
pub mod period;
pub mod price_scale;
pub mod resample;
pub mod scale_mode;
pub mod series;
pub mod ticks;
pub mod time_scale;
pub mod zone;

pub use calendar::{Calendar, DateTime};
pub use clamp::Clamp;
pub use compare::{align_compare, align_compare_one};
pub use derived::{BoxSize, Derived, KagiPiece, Reversal, Transform, MAX_DERIVED};
pub use format::{
    format_date_time, format_date_time_in, format_price, format_time_tick, format_time_tick_in,
    format_volume,
};
pub use heikin_ashi::{heikin_ashi_bar, HeikinAshi};
pub use period::Period;
pub use price_scale::PriceScale;
pub use resample::{CandleBuilder, Clock, Resampler, TickOutcome};
pub use scale_mode::{log_ticks, LogTick, ScaleMode, ValueMap, MAX_LOG_TICKS};
pub use series::{
    decimals_for_bar, Bar, Bars, Field, Run, Runs, Series, SeriesError, Update, CHUNK_LEN,
};
pub use ticks::{
    decimals_for_step, price_ticks, time_ticks, time_ticks_in_calendar, time_ticks_in_zone,
    PriceTicks, TickLevel, TimeStep, TimeTick, DEFAULT_PRICE_TICK_SPACING,
    DEFAULT_TIME_TICK_SPACING,
};
pub use time_scale::TimeScale;
pub use zone::{TimeZone, ZoneError};
