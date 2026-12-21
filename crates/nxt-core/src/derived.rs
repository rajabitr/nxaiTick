//! Renko, Kagi, Line Break and Point & Figure: series built from the closes of a source
//! series whose elements are not time intervals but bricks, lines and columns.
//!
//! Each element is a [`Bar`]: `open` is where it starts and `close` where it ends, so it
//! rose when `close > open`; `high` and `low` are its extent. Its `time` is the time of the
//! source bar that made it, plus one millisecond for each element before it that the same
//! bar made, so times strictly increase. Its `volume` is the volume of the source bars it
//! stands for.
//!
//! - **Renko** ([`Transform::Renko`]): bricks of one box. A new brick forms on the close
//!   when it is a whole box beyond the last brick: above its top for an up brick, below its
//!   bottom for a down brick, so a turn takes two boxes. The first brick is measured from
//!   the first close. With wicks, the first brick a bar makes reaches to the lowest low (up
//!   brick) or highest high (down brick) seen since the brick before it. The box is fixed,
//!   or the average true range of the bar that makes the brick.
//! - **Kagi** ([`Transform::Kagi`]): a line goes on while the close goes on in its
//!   direction, and a new line turns back when the close moves the reversal amount against
//!   it. A rising line turns thick (yang) above the start of the falling line before it,
//!   a falling line thin (yin) below the start of the rising line before it.
//! - **Line Break** ([`Transform::LineBreak`]): a new line in the same direction when the
//!   close is beyond the last line, a turn only when the close is beyond the extreme of the
//!   last `lines` lines.
//! - **Point & Figure** ([`Transform::PointFigure`]): columns of boxes on a grid of the box
//!   size; X columns rise, O columns fall. A column grows by every box the close passes
//!   wholly, and a new column starts one box back when the close passes `reversal` boxes
//!   against it.
//!
//! [`Derived`] keeps the elements of a source series and follows changes at its end: a
//! replaced last bar and new bars cost about one step each. Its last element can change
//! with the next bar (a Kagi line or a Point & Figure column that goes on); every earlier
//! element is final.

use crate::series::{Bar, Series};
use crate::Clamp;

/// The most elements a [`Derived`] keeps. A box far smaller than the moves of the price
/// would make more; the construction stops adding elements there.
pub const MAX_DERIVED: usize = 1 << 20;

/// The largest box index of Point & Figure, so that box indexes and their prices stay
/// exact.
const MAX_BOX_INDEX: f64 = (1_u64 << 52) as f64;

/// The size of a Renko brick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxSize {
    /// A fixed price difference.
    Fixed(f64),
    /// The average true range over this many bars, as of the bar that makes the brick.
    /// No brick forms before the range is known.
    Atr(u32),
}

/// How far the close must move against a Kagi line to start the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reversal {
    /// A fixed price difference.
    Fixed(f64),
    /// This percentage of the price where the line ends.
    Percent(f64),
    /// The average true range over this many bars, as of the bar being read.
    Atr(u32),
}

/// What a [`Derived`] builds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transform {
    /// Renko bricks.
    Renko {
        /// The size of a brick.
        size: BoxSize,
        /// Whether bricks show the extremes reached before they formed.
        wicks: bool,
    },
    /// Kagi lines.
    Kagi {
        /// The move that turns a line.
        reversal: Reversal,
    },
    /// Line Break lines.
    LineBreak {
        /// How many lines a turn must break; at least 1.
        lines: u32,
    },
    /// Point & Figure columns.
    PointFigure {
        /// The size of a box.
        size: f64,
        /// How many boxes a turn takes; at least 1.
        reversal: u32,
    },
}

/// How thick a Kagi line is drawn: yang (thick) or yin (thin) at its start and its end,
/// and the price where it changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KagiPiece {
    /// Thick at the start.
    pub start_yang: bool,
    /// Thick at the end.
    pub end_yang: bool,
    /// Where the thickness changes; NaN when it does not.
    pub switch: f64,
}

/// Wilder's average true range: the mean of the first `length` true ranges, then
/// `(previous × (length − 1) + range) / length`. The first bar's true range is its high
/// minus its low.
#[derive(Debug, Clone, Copy)]
struct Atr {
    length: u32,
    seen: u32,
    sum: f64,
    value: f64,
    previous_close: f64,
}

impl Atr {
    fn new(length: u32) -> Atr {
        Atr {
            length: length.max(1),
            seen: 0,
            sum: 0.0,
            value: f64::NAN,
            previous_close: f64::NAN,
        }
    }

    /// Takes in a bar and returns the range as of it, NaN until `length` bars were seen.
    fn push(&mut self, bar: &Bar) -> f64 {
        let mut range = bar.high - bar.low;
        if self.previous_close.is_finite() {
            range = range
                .max((bar.high - self.previous_close).abs())
                .max((bar.low - self.previous_close).abs());
        }
        self.previous_close = bar.close;
        let length = f64::from(self.length);
        if self.seen < self.length {
            self.sum += range;
            self.seen += 1;
            if self.seen == self.length {
                self.value = self.sum / length;
            }
        } else {
            self.value = (self.value * (length - 1.0) + range) / length;
        }
        self.value
    }
}

/// Which way the last element goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    None,
    Up,
    Down,
}

/// Everything the construction carries from one source bar to the next, besides the
/// elements themselves.
#[derive(Debug, Clone, Copy)]
struct State {
    started: bool,
    /// The first close.
    anchor: f64,
    way: Way,
    /// Renko: the bottom and the top of the last brick.
    low: f64,
    high: f64,
    /// Point & Figure: the box of the first close, and the lowest and highest box of the
    /// last column.
    anchor_box: i64,
    low_box: i64,
    high_box: i64,
    /// Renko and Line Break: the extremes and the volume of the bars since the last
    /// element. Kagi and Point & Figure: the volume before the first element.
    since_low: f64,
    since_high: f64,
    since_volume: f64,
    atr: Atr,
}

impl State {
    fn new(transform: Transform) -> State {
        let length = match transform {
            Transform::Renko {
                size: BoxSize::Atr(length),
                ..
            }
            | Transform::Kagi {
                reversal: Reversal::Atr(length),
            } => length,
            _ => 1,
        };
        State {
            started: false,
            anchor: f64::NAN,
            way: Way::None,
            low: f64::NAN,
            high: f64::NAN,
            anchor_box: 0,
            low_box: 0,
            high_box: 0,
            since_low: f64::INFINITY,
            since_high: f64::NEG_INFINITY,
            since_volume: 0.0,
            atr: Atr::new(length),
        }
    }
}

/// The state before the last source bar was read, to read that bar again when it changes.
#[derive(Debug, Clone, Copy)]
struct Saved {
    state: State,
    len: usize,
    last: Option<Bar>,
    piece: Option<KagiPiece>,
}

/// The elements of a [`Transform`] of a source series, kept in step with it.
#[derive(Debug, Clone)]
pub struct Derived {
    transform: Transform,
    series: Series,
    /// One per element for Kagi, empty otherwise.
    pieces: Vec<KagiPiece>,
    state: State,
    /// Source bars read.
    consumed: usize,
    /// The state before the last bar read; `None` when it is not known.
    saved: Option<Saved>,
    /// The elements a change may rewrite, as they were: compared to find the first that
    /// changed. Kept to reuse its allocation.
    tail: Vec<Bar>,
}

/// The box index of a price: `value` floored or ceiled, clamped to the exact range.
fn box_index(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    value.clamped(-MAX_BOX_INDEX, MAX_BOX_INDEX) as i64
}

impl Derived {
    /// No elements.
    pub fn new(transform: Transform) -> Derived {
        Derived {
            transform,
            series: Series::new(),
            pieces: Vec::new(),
            state: State::new(transform),
            consumed: 0,
            saved: None,
            tail: Vec::new(),
        }
    }

    /// What is built.
    pub fn transform(&self) -> Transform {
        self.transform
    }

    /// The elements.
    pub fn series(&self) -> &Series {
        &self.series
    }

    /// How Kagi line `index` is drawn; `None` for another transform or past the end.
    pub fn kagi(&self, index: usize) -> Option<KagiPiece> {
        self.pieces.get(index).copied()
    }

    /// Sets the number of decimals the elements are printed with.
    pub fn set_price_precision(&mut self, precision: Option<u8>) {
        // Only a precision above 12 is refused, and the caller's comes from a series.
        let _ = self.series.set_price_precision(precision);
    }

    /// Builds every element again from `source`. The elements take the source's interval
    /// and print with its precision: the one it has, or the one its prices show.
    pub fn rebuild(&mut self, source: &Series) {
        self.series.truncate(0);
        let _ = self.series.set_interval_ms(source.interval_ms());
        let precision = source
            .price_precision()
            .unwrap_or_else(|| source.display_precision());
        self.set_price_precision(Some(precision));
        self.pieces.clear();
        self.state = State::new(self.transform);
        self.consumed = 0;
        self.saved = None;
        self.read(source);
    }

    /// Follows a change at the end of `source`: its bars from `changed_from` on are new or
    /// replaced, those before are as they were. Returns the index of the first element that
    /// may have changed; every element before it is as it was. A replaced last bar and new
    /// bars cost one step each, plus the elements they make; anything else rebuilds.
    pub fn follow_end(&mut self, source: &Series, changed_from: usize) -> usize {
        let from = changed_from.min(source.len());
        let old_len = self.series.len();
        let compare_from = if from >= self.consumed {
            // Only new bars: they may extend the last element.
            old_len.saturating_sub(1)
        } else if from + 1 == self.consumed && self.saved.is_some() {
            let Some(saved) = self.saved else {
                return self.rebuild_from_start(source);
            };
            let start = saved.len.saturating_sub(1);
            self.keep_tail(start, old_len);
            self.restore(saved);
            self.consumed -= 1;
            self.saved = None;
            self.read(source);
            return self.first_change(start);
        } else {
            return self.rebuild_from_start(source);
        };
        self.keep_tail(compare_from, old_len);
        self.read(source);
        self.first_change(compare_from)
    }

    fn rebuild_from_start(&mut self, source: &Series) -> usize {
        self.rebuild(source);
        0
    }

    /// Copies the elements `from..to` aside.
    fn keep_tail(&mut self, from: usize, to: usize) {
        self.tail.clear();
        self.tail.extend(self.series.bars(from..to));
    }

    /// The first element at or after `start` that differs from the copy kept aside, or
    /// the length when none does.
    fn first_change(&self, start: usize) -> usize {
        let now = self.series.len();
        let same = self
            .series
            .bars(start..now)
            .zip(&self.tail)
            .take_while(|(a, b)| a == *b)
            .count();
        let at = start + same;
        if at == now && now == start + self.tail.len() {
            now
        } else {
            at.min(now)
        }
    }

    /// Puts the elements and the state back as they were before the last bar was read.
    fn restore(&mut self, saved: Saved) {
        self.series.truncate(saved.len);
        self.pieces.truncate(saved.len);
        if let Some(last) = saved.last {
            let _ = self.series.replace_last(last);
        }
        if let (Some(piece), Some(slot)) = (saved.piece, self.pieces.last_mut()) {
            *slot = piece;
        }
        self.state = saved.state;
    }

    /// Reads the source bars after those already read.
    fn read(&mut self, source: &Series) {
        let len = source.len();
        if self.consumed >= len {
            return;
        }
        for bar in source.bars(self.consumed..len) {
            self.saved = Some(Saved {
                state: self.state,
                len: self.series.len(),
                last: self.series.last(),
                piece: self.pieces.last().copied(),
            });
            self.step(&bar);
            self.consumed += 1;
        }
    }

    /// Reads one source bar.
    fn step(&mut self, bar: &Bar) {
        let atr = self.state.atr.push(bar);
        if !self.state.started {
            let state = &mut self.state;
            state.started = true;
            state.anchor = bar.close;
            state.low = bar.close;
            state.high = bar.close;
            state.since_low = bar.low;
            state.since_high = bar.high;
            state.since_volume = bar.volume;
            if let Transform::PointFigure { size, .. } = self.transform {
                state.anchor_box = box_index((bar.close / size).floor());
            }
            return;
        }
        match self.transform {
            Transform::Renko { size, wicks } => {
                let size = match size {
                    BoxSize::Fixed(size) => size,
                    BoxSize::Atr(_) => atr,
                };
                self.renko(bar, size, wicks);
            }
            Transform::Kagi { reversal } => self.kagi_step(bar, reversal, atr),
            Transform::LineBreak { lines } => self.line_break(bar, lines),
            Transform::PointFigure { size, reversal } => self.point_figure(bar, size, reversal),
        }
    }

    /// Appends an element made by the bar at `time`. Returns false when it was not added.
    fn push(&mut self, time: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> bool {
        if self.series.len() >= MAX_DERIVED {
            return false;
        }
        let time = match self.series.len().checked_sub(1) {
            Some(last) => self
                .series
                .time(last)
                .map_or(time, |previous| time.max(previous.saturating_add(1))),
            None => time,
        };
        self.series
            .append(Bar {
                time,
                open,
                high,
                low,
                close,
                volume,
            })
            .is_ok()
    }

    /// Changes the last element with `change`.
    fn change_last(&mut self, change: impl FnOnce(&mut Bar)) {
        if let Some(mut last) = self.series.last() {
            change(&mut last);
            let _ = self.series.replace_last(last);
        }
    }

    fn renko(&mut self, bar: &Bar, size: f64, wicks: bool) {
        let state = &mut self.state;
        state.since_low = state.since_low.min(bar.low);
        state.since_high = state.since_high.max(bar.high);
        state.since_volume += bar.volume;
        if !(size.is_finite() && size > 0.0) {
            return;
        }
        let mut first = true;
        loop {
            let State { low, high, .. } = self.state;
            let (up, from, to) = if bar.close >= high + size && high + size > high {
                (true, high, high + size)
            } else if bar.close <= low - size && low - size < low {
                (false, low - size, low)
            } else {
                break;
            };
            let (mut brick_low, mut brick_high) = (from, to);
            let mut volume = 0.0;
            if first {
                volume = self.state.since_volume;
                if wicks {
                    if up {
                        brick_low = brick_low.min(self.state.since_low);
                    } else {
                        brick_high = brick_high.max(self.state.since_high);
                    }
                }
            }
            let (open, close) = if up { (from, to) } else { (to, from) };
            if !self.push(bar.time, open, brick_high, brick_low, close, volume) {
                break;
            }
            let state = &mut self.state;
            state.low = from;
            state.high = to;
            state.way = if up { Way::Up } else { Way::Down };
            if first {
                first = false;
                state.since_low = f64::INFINITY;
                state.since_high = f64::NEG_INFINITY;
                state.since_volume = 0.0;
            }
        }
    }

    fn kagi_step(&mut self, bar: &Bar, reversal: Reversal, atr: f64) {
        let close = bar.close;
        let Some(last) = self.series.last() else {
            // No line yet: the first starts at the first close.
            self.state.since_volume += bar.volume;
            let anchor = self.state.anchor;
            let amount = kagi_amount(reversal, anchor, atr);
            if !(amount.is_finite() && amount > 0.0) {
                return;
            }
            let up = close >= anchor + amount;
            if !up && close > anchor - amount {
                return;
            }
            let volume = self.state.since_volume;
            if self.push(
                bar.time,
                anchor,
                anchor.max(close),
                anchor.min(close),
                close,
                volume,
            ) {
                self.state.since_volume = 0.0;
                self.state.way = if up { Way::Up } else { Way::Down };
                self.pieces.push(KagiPiece {
                    start_yang: up,
                    end_yang: up,
                    switch: f64::NAN,
                });
            }
            return;
        };
        let up = self.state.way == Way::Up;
        let end = last.close;
        let goes_on = if up { close > end } else { close < end };
        if goes_on {
            self.change_last(|line| {
                line.close = close;
                line.high = line.high.max(close);
                line.low = line.low.min(close);
                line.volume += bar.volume;
            });
            self.kagi_thickness(self.series.len() - 1);
            return;
        }
        let amount = kagi_amount(reversal, end, atr);
        let turns = amount.is_finite()
            && amount > 0.0
            && if up {
                close <= end - amount
            } else {
                close >= end + amount
            };
        if !turns {
            self.change_last(|line| line.volume += bar.volume);
            return;
        }
        let yang = self.pieces.last().is_some_and(|piece| piece.end_yang);
        if self.push(
            bar.time,
            end,
            end.max(close),
            end.min(close),
            close,
            bar.volume,
        ) {
            self.state.way = if up { Way::Down } else { Way::Up };
            self.pieces.push(KagiPiece {
                start_yang: yang,
                end_yang: yang,
                switch: f64::NAN,
            });
            self.kagi_thickness(self.series.len() - 1);
        } else {
            self.change_last(|line| line.volume += bar.volume);
        }
    }

    /// Turns Kagi line `index` yang where it rises above the start of the line before it,
    /// or yin where it falls below it.
    fn kagi_thickness(&mut self, index: usize) {
        let Some(before) = index.checked_sub(1).and_then(|i| self.series.bar(i)) else {
            return;
        };
        let (Some(line), Some(piece)) = (self.series.bar(index), self.pieces.get_mut(index)) else {
            return;
        };
        if piece.start_yang != piece.end_yang {
            return;
        }
        let up = line.close > line.open;
        let passed = if up {
            line.close > before.open
        } else {
            line.close < before.open
        };
        if passed && piece.start_yang != up {
            piece.end_yang = up;
            piece.switch = before.open;
        }
    }

    fn line_break(&mut self, bar: &Bar, lines: u32) {
        self.state.since_volume += bar.volume;
        let close = bar.close;
        let len = self.series.len();
        let (open, high, low) = match self.series.last() {
            None => {
                let anchor = self.state.anchor;
                if close == anchor {
                    return;
                }
                (anchor, anchor.max(close), anchor.min(close))
            }
            Some(last) => {
                let (top, bottom) = (last.high, last.low);
                let up = last.close > last.open;
                let count = (lines.max(1) as usize).min(len);
                let mut highest = f64::NEG_INFINITY;
                let mut lowest = f64::INFINITY;
                for line in self.series.bars(len - count..len) {
                    highest = highest.max(line.high);
                    lowest = lowest.min(line.low);
                }
                // Up from the top: on after a rising line, a turn after a falling one.
                let rises = if up { close > top } else { close > highest };
                // Down from the bottom: on after a falling line, a turn after a rising one.
                let falls = if up { close < lowest } else { close < bottom };
                if rises {
                    (top, close, top)
                } else if falls {
                    (bottom, bottom, close)
                } else {
                    return;
                }
            }
        };
        let volume = self.state.since_volume;
        if self.push(bar.time, open, high, low, close, volume) {
            self.state.since_volume = 0.0;
        }
    }

    fn point_figure(&mut self, bar: &Bar, size: f64, reversal: u32) {
        if !(size.is_finite() && size > 0.0) {
            return;
        }
        let reversal = i64::from(reversal.max(1));
        let ratio = bar.close / size;
        // The highest box wholly below the close, and the lowest wholly above it.
        let below = box_index(ratio.floor()).saturating_sub(1);
        let above = box_index(ratio.ceil());
        let state = self.state;
        let column = match state.way {
            Way::None if below > state.anchor_box => Some((true, state.anchor_box + 1, below)),
            Way::None if above < state.anchor_box => Some((false, above, state.anchor_box - 1)),
            Way::None => None,
            Way::Up if below > state.high_box => {
                self.state.high_box = below;
                self.pf_change_last(bar.volume);
                return;
            }
            Way::Up if above <= state.high_box.saturating_sub(reversal) => {
                Some((false, above, state.high_box - 1))
            }
            Way::Down if above < state.low_box => {
                self.state.low_box = above;
                self.pf_change_last(bar.volume);
                return;
            }
            Way::Down if below >= state.low_box.saturating_add(reversal) => {
                Some((true, state.low_box + 1, below))
            }
            Way::Up | Way::Down => None,
        };
        let Some((up, low_box, high_box)) = column else {
            if state.way == Way::None {
                self.state.since_volume += bar.volume;
            } else {
                self.change_last(|column| column.volume += bar.volume);
            }
            return;
        };
        let volume = if state.way == Way::None {
            self.state.since_volume + bar.volume
        } else {
            bar.volume
        };
        let low = low_box as f64 * size;
        let high = (high_box + 1) as f64 * size;
        let (open, close) = if up { (low, high) } else { (high, low) };
        if self.push(bar.time, open, high, low, close, volume) {
            let state = &mut self.state;
            state.way = if up { Way::Up } else { Way::Down };
            state.low_box = low_box;
            state.high_box = high_box;
            state.since_volume = 0.0;
        } else if state.way != Way::None {
            self.change_last(|column| column.volume += bar.volume);
        }
    }

    /// Writes the extent of the current Point & Figure column into the last element and
    /// adds `volume` to it.
    fn pf_change_last(&mut self, volume: f64) {
        let Transform::PointFigure { size, .. } = self.transform else {
            return;
        };
        let State {
            way,
            low_box,
            high_box,
            ..
        } = self.state;
        let low = low_box as f64 * size;
        let high = (high_box + 1) as f64 * size;
        self.change_last(|column| {
            column.low = low;
            column.high = high;
            if way == Way::Up {
                column.close = high;
            } else {
                column.close = low;
            }
            column.volume += volume;
        });
    }
}

/// The reversal amount of a Kagi line that ends at `end`.
fn kagi_amount(reversal: Reversal, end: f64, atr: f64) -> f64 {
    match reversal {
        Reversal::Fixed(amount) => amount,
        Reversal::Percent(percent) => end.abs() * percent / 100.0,
        Reversal::Atr(_) => atr,
    }
}
