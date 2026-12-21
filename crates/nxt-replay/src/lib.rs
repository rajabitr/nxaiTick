//! Replay: the chart's history played back as if it arrived from a feed.
//!
//! A [`Replay`] holds the whole history and a cursor that says how much of it the chart
//! shows. It never draws and never reads a clock: it tells a [`BarSink`] what to show, and
//! the host's time comes in through [`Replay::advance`]. The same history, start and
//! sequence of calls always give the same calls to the sink.
//!
//! # Steps
//!
//! A step shows one more bar of the history. With sub-bar simulation on, a bar that has
//! two or more sub-bars takes one step per sub-bar instead: the first steps show it formed
//! from its first sub-bars, aggregated as [`nxt_core::Resampler`] aggregates them, and the
//! last step shows the stored bar itself. A bar without sub-bars appears complete.
//!
//! # Moving
//!
//! - Forward ([`Replay::step`] with a positive count, [`Replay::advance`] while playing):
//!   the sink is fed the bars one update at a time, exactly as a feed's `UpdateBars` would
//!   deliver them. Alerts fire.
//! - Back and to any time ([`Replay::step`] with a negative count, [`Replay::seek`],
//!   [`Replay::start`]): the sink jumps to the new prefix of the history, as if it had been
//!   loaded. Nothing fires.
//!
//! # The sink's side
//!
//! The sink keeps whatever it computes from the bars. [`Checkpoints`] are the tool for
//! making a jump cheap: a copy of a state every [`CHECKPOINT_EVERY`] bars, so a jump
//! restores the nearest one and computes at most that many bars again.
#![forbid(unsafe_code)]

use core::ops::Range;
use nxt_core::{Bar, Clamp, Series};

/// Bars between two checkpoints.
pub const CHECKPOINT_EVERY: usize = 256;

/// Most real time one [`Replay::advance`] counts, in milliseconds: a host that was asleep
/// for a minute does not get a minute of bars at once.
pub const MAX_ELAPSED_MS: f64 = 1_000.0;

/// Most steps one [`Replay::advance`] takes.
pub const MAX_STEPS_PER_ADVANCE: usize = 1_000;

/// How many bars ahead of the cursor sub-bars are asked for at a time. A new request goes
/// out when fewer than half of them are left.
pub const SUB_BARS_AHEAD: usize = 500;

/// What a replay drives: the chart's live path.
pub trait BarSink {
    /// Bars as a feed sends them, oldest first: each one has the time of the last bar shown
    /// and replaces it, or is newer and is added. The sink must take every bar.
    fn feed<I: Iterator<Item = Bar>>(&mut self, bars: I);

    /// The bars shown become the first `keep` bars of `history`, then `forming` when there
    /// is one (a bar newer than those, in the making). The first `trusted` bars shown are
    /// known to be those of `history` already. Nothing fires: this is a load, not a feed.
    fn jump(&mut self, history: &Series, keep: usize, forming: Option<Bar>, trusted: usize);
}

/// Copies of a state taken every [`CHECKPOINT_EVERY`] bars.
///
/// A checkpoint at `bars` is the state after the first `bars` bars, all of them final.
#[derive(Debug)]
pub struct Checkpoints<T> {
    /// Slot `k` holds the checkpoint at `(k + 1) * CHECKPOINT_EVERY` bars.
    slots: Vec<Option<T>>,
}

impl<T> Default for Checkpoints<T> {
    fn default() -> Self {
        Checkpoints { slots: Vec::new() }
    }
}

impl<T> Checkpoints<T> {
    /// No checkpoint.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a checkpoint is due after `bars` bars and not taken yet.
    pub fn wants(&self, bars: usize) -> bool {
        bars > 0
            && bars.is_multiple_of(CHECKPOINT_EVERY)
            && self
                .slots
                .get(bars / CHECKPOINT_EVERY - 1)
                .is_none_or(Option::is_none)
    }

    /// Keeps `state` as the checkpoint after `bars` bars. A count that is not a multiple of
    /// [`CHECKPOINT_EVERY`] keeps nothing.
    pub fn save(&mut self, bars: usize, state: T) {
        if bars == 0 || !bars.is_multiple_of(CHECKPOINT_EVERY) {
            return;
        }
        let k = bars / CHECKPOINT_EVERY - 1;
        if self.slots.len() <= k {
            self.slots.resize_with(k + 1, || None);
        }
        self.slots[k] = Some(state);
    }

    /// The checkpoint with the most bars, `bars` at most, and its bar count; `(0, None)`
    /// when there is none: start from nothing.
    pub fn nearest(&self, bars: usize) -> (usize, Option<&T>) {
        let mut k = (bars / CHECKPOINT_EVERY).min(self.slots.len());
        while k > 0 {
            if let Some(state) = &self.slots[k - 1] {
                return (k * CHECKPOINT_EVERY, Some(state));
            }
            k -= 1;
        }
        (0, None)
    }

    /// Drops the checkpoints of more than `bars` bars.
    pub fn forget_after(&mut self, bars: usize) {
        self.slots.truncate(bars / CHECKPOINT_EVERY);
    }

    /// Drops every checkpoint and frees their memory.
    pub fn clear(&mut self) {
        self.slots = Vec::new();
    }

    /// How many checkpoints are held.
    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// Whether none is held.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Whether a replay is on and moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// No replay.
    Off,
    /// In replay, moving only when told to.
    Paused,
    /// In replay, moving with [`Replay::advance`].
    Playing,
}

/// Where the cursor is: `len` bars shown, the last of them formed from its first `part`
/// sub-bars, or complete when `part` is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position {
    len: usize,
    part: usize,
}

/// A replay: the history, the cursor, the speed and the sub-bars.
#[derive(Debug)]
pub struct Replay {
    history: Series,
    sub: Series,
    /// 0 when sub-bar simulation is off.
    sub_interval_ms: i64,
    mode: Mode,
    /// Steps per second; 0 is one step per advance.
    speed: f64,
    /// The part of a step owed by the time already advanced.
    carry: f64,
    at: Position,
    /// The bar being formed, when `at.part > 0`.
    forming: Option<Bar>,
    /// How many of the bars shown are known to be the history's bars.
    exact: usize,
    /// The span of sub-bars asked for so far.
    asked: Option<(i64, i64)>,
    /// A request for sub-bars not yet handed to the host.
    request: Option<(i64, i64)>,
}

impl Default for Replay {
    fn default() -> Self {
        Replay {
            history: Series::new(),
            sub: Series::new(),
            sub_interval_ms: 0,
            mode: Mode::Off,
            speed: 1.0,
            carry: 0.0,
            at: Position { len: 0, part: 0 },
            forming: None,
            exact: 0,
            asked: None,
            request: None,
        }
    }
}

/// The aggregate a bucket starts with: `bar` at the bucket's time.
fn opening(bar: &Bar, time: i64) -> Bar {
    Bar { time, ..*bar }
}

/// `agg` with `bar` added after it, as the resampler adds it.
fn merge(agg: &Bar, bar: &Bar) -> Bar {
    Bar {
        time: agg.time,
        open: agg.open,
        high: agg.high.max(bar.high),
        low: agg.low.min(bar.low),
        close: bar.close,
        volume: agg.volume + bar.volume,
    }
}

impl Replay {
    /// No replay.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether a replay is on.
    pub fn is_on(&self) -> bool {
        self.mode != Mode::Off
    }

    /// Whether the cursor is on the last step of the history.
    pub fn at_end(&self) -> bool {
        self.at.part == 0 && self.at.len >= self.history.len() && self.exact >= self.at.len
    }

    /// Steps per second, or 0 for one step per advance.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// The interval of the sub-bars, or 0 when sub-bar simulation is off.
    pub fn sub_interval_ms(&self) -> i64 {
        self.sub_interval_ms
    }

    /// The whole history, the bars not shown included.
    pub fn history(&self) -> &Series {
        &self.history
    }

    /// The sub-bars held.
    pub fn sub_bars(&self) -> &Series {
        &self.sub
    }

    /// How many bars of the history are shown, the one in the making included.
    pub fn shown(&self) -> usize {
        self.at.len
    }

    /// Whether the last bar shown is still forming from its sub-bars.
    pub fn is_forming(&self) -> bool {
        self.at.part > 0
    }

    /// The time of the newest step shown: the last sub-bar's of a bar in the making, the
    /// last bar's otherwise. `None` when off.
    pub fn cursor_ms(&self) -> Option<i64> {
        if !self.is_on() {
            return None;
        }
        let k = self.at.len.checked_sub(1)?;
        if self.at.part > 0 {
            let owned = self.owned(k);
            return self.sub.time(owned.start + self.at.part - 1);
        }
        self.history.time(k)
    }

    /// Starts a replay of `history`, which the sink shows in full, at the last step at or
    /// before `at_ms` (the first step when there is none). `sub_interval_ms` above 0 turns
    /// sub-bar simulation on. The replay is paused.
    pub fn start<S: BarSink>(
        &mut self,
        history: Series,
        at_ms: i64,
        sub_interval_ms: i64,
        sink: &mut S,
    ) {
        self.exact = history.len();
        self.at = Position {
            len: history.len(),
            part: 0,
        };
        self.history = history;
        self.sub.clear();
        self.sub_interval_ms = sub_interval_ms.max(0);
        self.asked = None;
        self.request = None;
        self.carry = 0.0;
        self.mode = Mode::Paused;
        self.seek(at_ms, sink);
    }

    /// A new start in a replay that is on: as [`Replay::start`] with the history it holds.
    /// The sub-bars are kept when the interval stays.
    pub fn restart<S: BarSink>(&mut self, at_ms: i64, sub_interval_ms: i64, sink: &mut S) {
        let sub_interval_ms = sub_interval_ms.max(0);
        if sub_interval_ms != self.sub_interval_ms {
            self.sub.clear();
            self.sub_interval_ms = sub_interval_ms;
            self.asked = None;
            self.request = None;
        }
        self.carry = 0.0;
        self.mode = Mode::Paused;
        self.seek(at_ms, sink);
    }

    /// Ends the replay: the sink shows the whole history, which is handed back.
    pub fn stop<S: BarSink>(&mut self, sink: &mut S) -> Series {
        if self.is_on() {
            sink.jump(&self.history, self.history.len(), None, self.exact);
        }
        let history = std::mem::take(&mut self.history);
        *self = Replay {
            speed: self.speed,
            ..Replay::default()
        };
        history
    }

    /// Ends the replay without showing the history, which is dropped: for a chart whose
    /// data is about to be replaced. The speed is kept.
    pub fn clear(&mut self) {
        *self = Replay {
            speed: self.speed,
            ..Replay::default()
        };
    }

    /// Plays at `speed` steps per second, or one step per advance for 0. Playing at the
    /// end does nothing.
    pub fn play(&mut self, speed: f64) {
        if !self.is_on() {
            return;
        }
        self.speed = speed;
        if !self.at_end() {
            if self.mode != Mode::Playing {
                self.carry = 0.0;
            }
            self.mode = Mode::Playing;
        }
    }

    pub fn pause(&mut self) {
        if self.is_on() {
            self.mode = Mode::Paused;
            self.carry = 0.0;
        }
    }

    /// Moves `steps` steps on, or back for a negative count. Returns the number of steps
    /// taken, which is smaller at either end of the history.
    pub fn step<S: BarSink>(&mut self, steps: i64, sink: &mut S) -> usize {
        if !self.is_on() || steps == 0 {
            return 0;
        }
        if steps > 0 {
            let taken = self.forward(steps.unsigned_abs() as usize, sink);
            self.after_move();
            return taken;
        }
        let mut at = self.at;
        let mut taken = 0;
        while taken < steps.unsigned_abs() as usize {
            let Some(previous) = self.previous(at) else {
                break;
            };
            at = previous;
            taken += 1;
        }
        if taken > 0 {
            self.jump_to(at, sink);
        }
        self.after_move();
        taken
    }

    /// Moves to the last step at or before `at_ms`, or the first step when there is none.
    pub fn seek<S: BarSink>(&mut self, at_ms: i64, sink: &mut S) {
        if !self.is_on() || self.history.is_empty() {
            return;
        }
        let at = self.position_at(at_ms);
        self.jump_to(at, sink);
        self.after_move();
    }

    /// The host's clock: `elapsed_ms` of real time passed since the last call. While
    /// playing, takes the steps that time is worth at the speed; reaching the end pauses.
    /// Returns the number of steps taken.
    pub fn advance<S: BarSink>(&mut self, elapsed_ms: f64, sink: &mut S) -> usize {
        if self.mode != Mode::Playing {
            return 0;
        }
        let steps = if self.speed > 0.0 {
            self.carry += elapsed_ms.clamped(0.0, MAX_ELAPSED_MS) * self.speed / 1_000.0;
            let whole = floor_of_positive(self.carry);
            self.carry -= whole;
            whole as usize
        } else {
            1
        }
        .min(MAX_STEPS_PER_ADVANCE);
        let taken = if steps > 0 {
            self.forward(steps, sink)
        } else {
            0
        };
        self.after_move();
        taken
    }

    /// Sub-bars from the host, oldest first, with strictly increasing times. They replace
    /// the sub-bars held from the first one's time on. Ignored, returning false, when no
    /// replay is on or the interval is not the replay's.
    pub fn set_sub_bars(&mut self, interval_ms: i64, bars: impl Iterator<Item = Bar>) -> bool {
        if !self.is_on() || self.sub_interval_ms == 0 || interval_ms != self.sub_interval_ms {
            return false;
        }
        let mut first = true;
        for bar in bars {
            if first {
                self.sub.truncate(self.sub.lower_bound(bar.time));
                first = false;
            }
            let _ = self.sub.append(bar);
        }
        let _ = self.sub.set_interval_ms(interval_ms);
        true
    }

    /// Runs `change` on the history: live data that arrives during a replay is kept but not
    /// shown. A change of the last bar shown is shown at the next step.
    pub fn live<R>(&mut self, change: impl FnOnce(&mut Series) -> R) -> R {
        let before = self.history.len();
        let result = change(&mut self.history);
        // Only the last bar can have been replaced.
        self.exact = self.exact.min(before.saturating_sub(1));
        result
    }

    /// `added` older bars were put in front of the history and of the bars shown.
    pub fn prepended(&mut self, added: usize) {
        self.at.len += added;
        self.exact += added;
    }

    /// The sub-bars to ask the host for, `(from_ms, to_ms, interval_ms)`, once.
    pub fn take_request(&mut self) -> Option<(i64, i64, i64)> {
        let (from, to) = self.request.take()?;
        Some((from, to, self.sub_interval_ms))
    }

    // --- positions ---

    /// The sub-bars of bar `k` of the history: those from its time to the next bar's, or to
    /// one interval after it for the last bar.
    fn owned(&self, k: usize) -> Range<usize> {
        if self.sub_interval_ms == 0 {
            return 0..0;
        }
        let Some(time) = self.history.time(k) else {
            return 0..0;
        };
        let end = self.end_of(k).unwrap_or(time);
        self.sub.lower_bound(time)..self.sub.lower_bound(end)
    }

    /// The time where bar `k` ends: the next bar's time, or one interval after it.
    fn end_of(&self, k: usize) -> Option<i64> {
        let time = self.history.time(k)?;
        Some(
            self.history
                .time(k + 1)
                .unwrap_or_else(|| time.saturating_add(self.history.interval_ms())),
        )
    }

    /// Steps bar `k` takes: one per sub-bar when it has two or more, one otherwise.
    fn units(&self, k: usize) -> usize {
        self.owned(k).len().max(1)
    }

    fn next(&self, at: Position) -> Option<Position> {
        if at.part > 0 {
            let units = self.units(at.len - 1);
            let part = if at.part + 1 >= units { 0 } else { at.part + 1 };
            return Some(Position { len: at.len, part });
        }
        if at.len >= self.history.len() {
            return None;
        }
        let part = usize::from(self.units(at.len) >= 2);
        Some(Position {
            len: at.len + 1,
            part,
        })
    }

    fn previous(&self, at: Position) -> Option<Position> {
        match at.part {
            0 => {
                let units = self.units(at.len.checked_sub(1)?);
                if units >= 2 {
                    Some(Position {
                        len: at.len,
                        part: units - 1,
                    })
                } else {
                    (at.len > 1).then(|| Position {
                        len: at.len - 1,
                        part: 0,
                    })
                }
            }
            1 => (at.len > 1).then(|| Position {
                len: at.len - 1,
                part: 0,
            }),
            part => Some(Position {
                len: at.len,
                part: part - 1,
            }),
        }
    }

    fn position_at(&self, at_ms: i64) -> Position {
        let k = self.history.last_at_or_before(at_ms).unwrap_or(0);
        let owned = self.owned(k);
        if owned.len() >= 2 {
            let through = self
                .sub
                .lower_bound(at_ms.saturating_add(1))
                .clamp(owned.start, owned.end);
            let part = (through - owned.start).max(1);
            if part < owned.len() {
                return Position { len: k + 1, part };
            }
        }
        Position {
            len: k + 1,
            part: 0,
        }
    }

    /// The bar `len - 1` formed from its first `part` sub-bars.
    fn formed(&self, len: usize, part: usize) -> Option<Bar> {
        let k = len.checked_sub(1)?;
        let time = self.history.time(k)?;
        let owned = self.owned(k);
        let mut bars = self.sub.bars(owned.start..owned.start + part);
        let first = opening(&bars.next()?, time);
        Some(bars.fold(first, |agg, bar| merge(&agg, &bar)))
    }

    // --- moving ---

    fn jump_to<S: BarSink>(&mut self, at: Position, sink: &mut S) {
        let forming = if at.part > 0 {
            self.formed(at.len, at.part)
        } else {
            None
        };
        let keep = at.len - usize::from(forming.is_some());
        sink.jump(&self.history, keep, forming, self.exact);
        self.exact = keep;
        self.at = Position {
            len: keep + usize::from(forming.is_some()),
            part: if forming.is_some() { at.part } else { 0 },
        };
        self.forming = forming;
    }

    fn forward<S: BarSink>(&mut self, steps: usize, sink: &mut S) -> usize {
        let mut bars = Forward {
            replay: self,
            left: steps,
            taken: 0,
        };
        sink.feed(&mut bars);
        bars.taken
    }

    /// Pauses at the end and plans the next request for sub-bars.
    fn after_move(&mut self) {
        if self.at_end() && self.mode == Mode::Playing {
            self.mode = Mode::Paused;
            self.carry = 0.0;
        }
        self.plan_request();
    }

    fn plan_request(&mut self) {
        let n = self.history.len();
        if self.sub_interval_ms == 0 || n == 0 {
            return;
        }
        // The bar being formed, or the next one.
        let next = self.at.len - usize::from(self.at.part > 0);
        if next >= n {
            return;
        }
        let (Some(from), Some(soon), Some(far)) = (
            self.history.time(next),
            self.end_of((next + SUB_BARS_AHEAD / 2).min(n - 1)),
            self.end_of((next + SUB_BARS_AHEAD).min(n - 1)),
        ) else {
            return;
        };
        match self.asked {
            Some((a, b)) if a <= from && soon <= b => {}
            Some((a, b)) if a <= from && from <= b => {
                if b < far {
                    self.request = Some((b, far));
                    self.asked = Some((a, far));
                }
            }
            _ => {
                self.request = Some((from, far));
                self.asked = Some((from, far));
            }
        }
    }
}

/// `x` rounded down, for the step count; `x` is finite and not negative.
fn floor_of_positive(x: f64) -> f64 {
    // Truncation is the floor for a value that is not negative, and exact in IEEE.
    (x as u64) as f64
}

/// The bars a forward move feeds, produced as the sink asks for them.
struct Forward<'a> {
    replay: &'a mut Replay,
    left: usize,
    taken: usize,
}

impl Iterator for Forward<'_> {
    type Item = Bar;

    fn next(&mut self) -> Option<Bar> {
        if self.left == 0 {
            return None;
        }
        let r = &mut *self.replay;
        // A live change replaced the last bar shown: show the stored version first.
        if r.at.part == 0 && r.exact + 1 == r.at.len {
            r.exact = r.at.len;
            return r.history.bar(r.at.len - 1);
        }
        let next = r.next(r.at)?;
        let k = next.len - 1;
        let bar = if next.part == 0 {
            r.forming = None;
            r.history.bar(k)?
        } else {
            let owned = r.owned(k);
            let sub = r.sub.bar(owned.start + next.part - 1)?;
            let agg = match r.forming {
                Some(agg) if next.part > 1 => merge(&agg, &sub),
                _ => opening(&sub, r.history.time(k)?),
            };
            r.forming = Some(agg);
            agg
        };
        r.at = next;
        r.exact = if next.part == 0 { next.len } else { k };
        self.left -= 1;
        self.taken += 1;
        Some(bar)
    }
}
