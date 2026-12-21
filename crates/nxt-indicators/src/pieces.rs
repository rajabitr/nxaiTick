//! Building blocks shared by the indicators. Each one can undo its last push exactly, so an
//! indicator can replace the most recent bar in constant time and end in the same state, bit
//! for bit, as if it had only ever seen the final bar.
//!
//! The rules every piece follows:
//!
//! - `push` saves what it needs to undo itself, then applies the value.
//! - `undo` restores the state from before the last `push`. It is valid once per `push`.
//! - A `NaN` pushed into a smoothing piece means "no value on this bar". The piece keeps its
//!   state, but the push still counts, so `undo` stays paired with it. Indicators push every
//!   piece exactly once per bar, which keeps the pairing simple.

use nxt_core::Bar;

/// A compensated sum (Neumaier's variant of Kahan summation). It keeps a second number with
/// the rounding error of every addition, so a long run of additions and subtractions does
/// not drift: the error stays near one rounding of the true total, however many values pass
/// through it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Accumulator {
    sum: f64,
    comp: f64,
}

impl Accumulator {
    /// An empty sum.
    pub const fn new() -> Accumulator {
        Accumulator {
            sum: 0.0,
            comp: 0.0,
        }
    }

    /// Adds `x`.
    pub fn add(&mut self, x: f64) {
        let t = self.sum + x;
        if self.sum.abs() >= x.abs() {
            self.comp += (self.sum - t) + x;
        } else {
            self.comp += (x - t) + self.sum;
        }
        self.sum = t;
    }

    /// Subtracts the exact value held by another accumulator (both of its parts).
    pub fn sub_exact(&mut self, other: &Accumulator) {
        self.add(-other.sum);
        self.add(-other.comp);
    }

    /// The total.
    pub fn value(&self) -> f64 {
        self.sum + self.comp
    }
}

/// `a * b` as an unevaluated sum `hi + lo` that is exactly the product.
pub fn two_product(a: f64, b: f64) -> (f64, f64) {
    let hi = a * b;
    (hi, libm::fma(a, b, -hi))
}

/// A fixed-capacity queue of the most recent values. Pushing into a full ring drops the
/// oldest value.
#[derive(Clone, Debug)]
pub struct Ring<T: Copy + Default> {
    buf: Box<[T]>,
    head: usize,
    len: usize,
    saved: RingUndo<T>,
}

#[derive(Clone, Copy, Debug)]
struct RingUndo<T> {
    head: usize,
    len: usize,
    slot: usize,
    value: T,
}

impl<T: Copy + Default> Ring<T> {
    /// A ring that holds up to `capacity` values. `capacity` must be at least 1.
    pub fn new(capacity: usize) -> Ring<T> {
        assert!(capacity > 0, "a ring needs room for at least one value");
        Ring {
            buf: vec![T::default(); capacity].into_boxed_slice(),
            head: 0,
            len: 0,
            saved: RingUndo {
                head: 0,
                len: 0,
                slot: 0,
                value: T::default(),
            },
        }
    }

    /// Adds `value` as the newest. Returns the value dropped to make room, if the ring was full.
    pub fn push(&mut self, value: T) -> Option<T> {
        let cap = self.buf.len();
        let slot = if self.len < cap {
            (self.head + self.len) % cap
        } else {
            self.head
        };
        self.saved = RingUndo {
            head: self.head,
            len: self.len,
            slot,
            value: self.buf[slot],
        };
        self.buf[slot] = value;
        if self.len < cap {
            self.len += 1;
            None
        } else {
            self.head = (self.head + 1) % cap;
            Some(self.saved.value)
        }
    }

    /// Restores the ring as it was before the last [`Ring::push`].
    pub fn undo(&mut self) {
        self.buf[self.saved.slot] = self.saved.value;
        self.head = self.saved.head;
        self.len = self.saved.len;
    }

    /// Empties the ring.
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// How many values the ring holds.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the ring holds no value.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether the ring holds `capacity` values.
    pub fn is_full(&self) -> bool {
        self.len == self.buf.len()
    }

    /// The most values the ring holds.
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// The `i`-th value, oldest first.
    pub fn get(&self, i: usize) -> T {
        assert!(i < self.len, "ring index out of range");
        self.buf[(self.head + i) % self.buf.len()]
    }

    /// The values, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        (0..self.len).map(move |i| self.buf[(self.head + i) % self.buf.len()])
    }
}

/// The sum of the last `n` values, with compensated summation (see [`Accumulator`]).
#[derive(Clone, Debug)]
pub struct MovingSum {
    ring: Ring<f64>,
    acc: Accumulator,
    saved: Accumulator,
    skipped: bool,
}

impl MovingSum {
    /// A sum over the last `n` values. `n` must be at least 1.
    pub fn new(n: usize) -> MovingSum {
        MovingSum {
            ring: Ring::new(n),
            acc: Accumulator::new(),
            saved: Accumulator::new(),
            skipped: false,
        }
    }

    /// Adds `x` as the newest value. `NaN` means no value on this bar.
    pub fn push(&mut self, x: f64) {
        self.saved = self.acc;
        self.skipped = x.is_nan();
        if self.skipped {
            return;
        }
        if let Some(old) = self.ring.push(x) {
            self.acc.add(-old);
        }
        self.acc.add(x);
    }

    /// Restores the state before the last push.
    pub fn undo(&mut self) {
        if !self.skipped {
            self.ring.undo();
        }
        self.acc = self.saved;
    }

    /// Forgets every value.
    pub fn clear(&mut self) {
        self.ring.clear();
        self.acc = Accumulator::new();
        self.saved = Accumulator::new();
        self.skipped = false;
    }

    /// The sum of the values held (fewer than `n` during warm-up).
    pub fn sum(&self) -> f64 {
        self.acc.value()
    }

    /// The sum as an exact pair of numbers.
    pub fn accumulator(&self) -> &Accumulator {
        &self.acc
    }

    /// Whether `n` values have been pushed.
    pub fn is_full(&self) -> bool {
        self.ring.is_full()
    }

    /// How many values the sum holds.
    pub fn len(&self) -> usize {
        self.ring.len()
    }

    /// Whether the sum holds no value.
    pub fn is_empty(&self) -> bool {
        self.ring.is_empty()
    }

    /// The values held, oldest first.
    pub fn values(&self) -> &Ring<f64> {
        &self.ring
    }

    /// The mean of the last `n` values, or `NaN` until `n` values have been pushed.
    pub fn mean(&self) -> f64 {
        if self.ring.is_full() {
            self.acc.value() / self.ring.capacity() as f64
        } else {
            f64::NAN
        }
    }
}

/// When the plain moments of the shifted values are this many times larger than the
/// variance, too many bits were lost to cancellation, and [`MovingVariance`] chooses a new
/// shift.
const MAX_CANCELLATION: f64 = 65_536.0;

/// The mean and variance of the last `n` values in constant time.
///
/// It keeps compensated sums of `x − k` and `(x − k)²`, where `k` is a shift close to the
/// values. The variance is then `Σd²/n − (Σd/n)²`, and because `k` is near the mean the
/// subtraction loses few bits. When the data move far from `k` (more than about 256 standard
/// deviations), the piece recomputes both sums from the window with `k` set to the current
/// mean. That costs `O(n)` but happens rarely, so updates stay `O(1)` amortized. A flat
/// stretch gives a variance of exactly zero once `k` equals the flat value.
#[derive(Clone, Debug)]
pub struct MovingVariance {
    ring: Ring<f64>,
    state: VarianceState,
    saved: VarianceState,
    skipped: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct VarianceState {
    shift: f64,
    s1: Accumulator,
    s2: Accumulator,
}

impl MovingVariance {
    /// Moments over the last `n` values. `n` must be at least 1.
    pub fn new(n: usize) -> MovingVariance {
        MovingVariance {
            ring: Ring::new(n),
            state: VarianceState::default(),
            saved: VarianceState::default(),
            skipped: false,
        }
    }

    /// Adds `x` as the newest value. `NaN` means no value on this bar.
    pub fn push(&mut self, x: f64) {
        self.saved = self.state;
        self.skipped = x.is_nan();
        if self.skipped {
            return;
        }
        if self.ring.is_empty() {
            self.state = VarianceState {
                shift: x,
                ..VarianceState::default()
            };
        }
        let k = self.state.shift;
        if let Some(old) = self.ring.push(x) {
            let d = old - k;
            self.state.s1.add(-d);
            self.state.s2.add(-(d * d));
        }
        let d = x - k;
        self.state.s1.add(d);
        self.state.s2.add(d * d);

        let n = self.ring.len() as f64;
        let m1 = self.state.s1.value() / n;
        let m2 = self.state.s2.value() / n;
        let var = m2 - m1 * m1;
        if m2 > 0.0 && var * MAX_CANCELLATION < m2 {
            self.recompute();
        }
    }

    fn recompute(&mut self) {
        let mut sum = Accumulator::new();
        for x in self.ring.iter() {
            sum.add(x);
        }
        let k = sum.value() / self.ring.len() as f64;
        let mut s1 = Accumulator::new();
        let mut s2 = Accumulator::new();
        for x in self.ring.iter() {
            let d = x - k;
            s1.add(d);
            s2.add(d * d);
        }
        self.state = VarianceState { shift: k, s1, s2 };
    }

    /// Restores the state before the last push.
    pub fn undo(&mut self) {
        if !self.skipped {
            self.ring.undo();
        }
        self.state = self.saved;
    }

    /// Forgets every value.
    pub fn clear(&mut self) {
        self.ring.clear();
        self.state = VarianceState::default();
        self.saved = VarianceState::default();
        self.skipped = false;
    }

    /// Whether `n` values have been pushed.
    pub fn is_full(&self) -> bool {
        self.ring.is_full()
    }

    /// The mean of the values held, or `NaN` before the window is full.
    pub fn mean(&self) -> f64 {
        if !self.ring.is_full() {
            return f64::NAN;
        }
        self.state.shift + self.state.s1.value() / self.ring.len() as f64
    }

    /// The variance of the values held, dividing by `n − ddof` (`ddof` 0 is the population
    /// variance, 1 the sample variance). `NaN` before the window is full or when `n ≤ ddof`.
    pub fn variance(&self, ddof: usize) -> f64 {
        let len = self.ring.len();
        if !self.ring.is_full() || len <= ddof {
            return f64::NAN;
        }
        let n = len as f64;
        let s1 = self.state.s1.value();
        let num = self.state.s2.value() - s1 * s1 / n;
        (num / (len - ddof) as f64).max(0.0)
    }
}

/// Which extreme an [`Extremum`] tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extreme {
    /// The largest value.
    Max,
    /// The smallest value.
    Min,
}

/// The largest or smallest of the last `n` values, in `O(1)` amortized time per push, with
/// a monotonic queue.
///
/// The queue lives in a ring of `n + 1` slots addressed by ever-growing counters. A push
/// moves the counters and writes one slot, so undoing it restores the counters and that one
/// slot. Values dropped from either end stay in memory until a later push writes over them.
#[derive(Clone, Debug)]
pub struct Extremum {
    extreme: Extreme,
    n: u64,
    values: Box<[f64]>,
    index: Box<[u64]>,
    head: u64,
    tail: u64,
    count: u64,
    saved: ExtremumUndo,
    skipped: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct ExtremumUndo {
    head: u64,
    tail: u64,
    count: u64,
    slot: usize,
    value: f64,
    index: u64,
}

impl Extremum {
    /// Tracks `extreme` over the last `n` values. `n` must be at least 1.
    pub fn new(extreme: Extreme, n: usize) -> Extremum {
        assert!(n > 0, "a window needs at least one value");
        Extremum {
            extreme,
            n: n as u64,
            values: vec![0.0; n + 1].into_boxed_slice(),
            index: vec![0; n + 1].into_boxed_slice(),
            head: 0,
            tail: 0,
            count: 0,
            saved: ExtremumUndo::default(),
            skipped: false,
        }
    }

    fn slot(&self, at: u64) -> usize {
        (at % self.values.len() as u64) as usize
    }

    /// Adds `x` as the newest value. `NaN` means no value on this bar.
    pub fn push(&mut self, x: f64) {
        self.skipped = x.is_nan();
        if self.skipped {
            return;
        }
        let i = self.count;
        let (old_head, old_tail) = (self.head, self.tail);
        while self.head < self.tail && self.index[self.slot(self.head)] + self.n <= i {
            self.head += 1;
        }
        while self.head < self.tail {
            let back = self.values[self.slot(self.tail - 1)];
            let dominated = match self.extreme {
                Extreme::Max => back <= x,
                Extreme::Min => back >= x,
            };
            if !dominated {
                break;
            }
            self.tail -= 1;
        }
        let slot = self.slot(self.tail);
        self.saved = ExtremumUndo {
            head: old_head,
            tail: old_tail,
            count: self.count,
            slot,
            value: self.values[slot],
            index: self.index[slot],
        };
        self.values[slot] = x;
        self.index[slot] = i;
        self.tail += 1;
        self.count += 1;
    }

    /// Restores the state before the last push.
    pub fn undo(&mut self) {
        if self.skipped {
            return;
        }
        let s = self.saved;
        self.values[s.slot] = s.value;
        self.index[s.slot] = s.index;
        self.head = s.head;
        self.tail = s.tail;
        self.count = s.count;
    }

    /// Forgets every value.
    pub fn clear(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.count = 0;
        self.skipped = false;
    }

    /// Whether `n` values have been pushed.
    pub fn is_full(&self) -> bool {
        self.count >= self.n
    }

    /// The extreme of the last `n` values, or `NaN` until `n` values have been pushed.
    pub fn value(&self) -> f64 {
        if self.is_full() {
            self.values[self.slot(self.head)]
        } else {
            f64::NAN
        }
    }
}

/// How an exponential average gets its first value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seed {
    /// The first value is the simple average of the first `n` inputs, so the first output
    /// comes on the `n`-th input. This is the common textbook definition.
    Sma,
    /// The first value is the first input; outputs start at once.
    First,
}

/// An exponential moving average `v ← v + α·(x − v)`.
///
/// With `α = 2 / (n + 1)` it is the usual EMA; with `α = 1 / n` it is Wilder's smoothing
/// (also called RMA or SMMA).
#[derive(Clone, Debug)]
pub struct Ema {
    n: usize,
    alpha: f64,
    seed: Seed,
    state: EmaState,
    saved: EmaState,
}

#[derive(Clone, Copy, Debug)]
struct EmaState {
    value: f64,
    count: usize,
    sum: Accumulator,
}

const EMA_START: EmaState = EmaState {
    value: f64::NAN,
    count: 0,
    sum: Accumulator::new(),
};

impl Ema {
    /// An EMA over `n` values with `α = 2 / (n + 1)`.
    pub fn standard(n: usize, seed: Seed) -> Ema {
        Ema::with_alpha(n, 2.0 / (n as f64 + 1.0), seed)
    }

    /// Wilder's smoothing over `n` values: `α = 1 / n`, seeded with the simple average of
    /// the first `n` values.
    pub fn wilder(n: usize) -> Ema {
        Ema::with_alpha(n, 1.0 / n as f64, Seed::Sma)
    }

    /// An exponential average with any `α`. `n` is the seed length for [`Seed::Sma`].
    pub fn with_alpha(n: usize, alpha: f64, seed: Seed) -> Ema {
        assert!(n > 0, "an average needs at least one value");
        Ema {
            n,
            alpha,
            seed,
            state: EMA_START,
            saved: EMA_START,
        }
    }

    /// Adds `x`. `NaN` means no value on this bar.
    pub fn push(&mut self, x: f64) {
        self.saved = self.state;
        if x.is_nan() {
            return;
        }
        let s = &mut self.state;
        s.count += 1;
        if !s.value.is_nan() {
            s.value += self.alpha * (x - s.value);
        } else if self.seed == Seed::First {
            s.value = x;
        } else {
            s.sum.add(x);
            if s.count == self.n {
                s.value = s.sum.value() / self.n as f64;
            }
        }
    }

    /// Restores the state before the last push.
    pub fn undo(&mut self) {
        self.state = self.saved;
    }

    /// Forgets every value.
    pub fn clear(&mut self) {
        self.state = EMA_START;
        self.saved = EMA_START;
    }

    /// The average, or `NaN` during warm-up.
    pub fn value(&self) -> f64 {
        self.state.value
    }

    /// How many inputs before the first output, minus one (`n − 1` for the SMA seed, `0` for
    /// the first-value seed).
    pub fn lag(&self) -> usize {
        match self.seed {
            Seed::Sma => self.n - 1,
            Seed::First => 0,
        }
    }
}

/// How ATR and RSI smooth their inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smoothing {
    /// Wilder's smoothing, `α = 1/n`, seeded with the simple average of the first `n` values.
    /// The default: it is the original definition of both ATR and RSI.
    Wilder,
    /// A simple moving average of the last `n` values.
    Sma,
    /// An EMA with `α = 2/(n + 1)`, seeded with the simple average of the first `n` values.
    Ema,
}

impl Smoothing {
    /// The smoothing for a parameter value: 0 Wilder, 1 SMA, 2 EMA.
    pub fn from_param(value: f64) -> Smoothing {
        match value as u32 {
            1 => Smoothing::Sma,
            2 => Smoothing::Ema,
            _ => Smoothing::Wilder,
        }
    }
}

/// A moving average of one of the [`Smoothing`] kinds.
#[derive(Clone, Debug)]
pub enum Average {
    /// A simple moving average.
    Sma(MovingSum),
    /// An exponential average (also Wilder's).
    Ema(Ema),
}

impl Average {
    /// An average over `n` values.
    pub fn new(smoothing: Smoothing, n: usize) -> Average {
        match smoothing {
            Smoothing::Wilder => Average::Ema(Ema::wilder(n)),
            Smoothing::Sma => Average::Sma(MovingSum::new(n)),
            Smoothing::Ema => Average::Ema(Ema::standard(n, Seed::Sma)),
        }
    }

    /// Adds `x`. `NaN` means no value on this bar.
    pub fn push(&mut self, x: f64) {
        match self {
            Average::Sma(s) => s.push(x),
            Average::Ema(e) => e.push(x),
        }
    }

    /// Restores the state before the last push.
    pub fn undo(&mut self) {
        match self {
            Average::Sma(s) => s.undo(),
            Average::Ema(e) => e.undo(),
        }
    }

    /// Forgets every value.
    pub fn clear(&mut self) {
        match self {
            Average::Sma(s) => s.clear(),
            Average::Ema(e) => e.clear(),
        }
    }

    /// The average, or `NaN` during warm-up.
    pub fn value(&self) -> f64 {
        match self {
            Average::Sma(s) => s.mean(),
            Average::Ema(e) => e.value(),
        }
    }
}

/// Which price of a bar an indicator reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The close.
    Close,
    /// The open.
    Open,
    /// The high.
    High,
    /// The low.
    Low,
    /// `(high + low) / 2`.
    Hl2,
    /// `(high + low + close) / 3`, the typical price.
    Hlc3,
    /// `(open + high + low + close) / 4`.
    Ohlc4,
    /// `(high + low + close + close) / 4`.
    Hlcc4,
}

/// The names of the sources, in parameter order.
pub const SOURCE_CHOICES: &[&str] = &[
    "close", "open", "high", "low", "hl2", "hlc3", "ohlc4", "hlcc4",
];

impl Source {
    /// The source for a parameter value, in the order of [`SOURCE_CHOICES`].
    pub fn from_param(value: f64) -> Source {
        match value as u32 {
            1 => Source::Open,
            2 => Source::High,
            3 => Source::Low,
            4 => Source::Hl2,
            5 => Source::Hlc3,
            6 => Source::Ohlc4,
            7 => Source::Hlcc4,
            _ => Source::Close,
        }
    }

    /// The price this source reads from `bar`.
    pub fn of(self, bar: &Bar) -> f64 {
        match self {
            Source::Close => bar.close,
            Source::Open => bar.open,
            Source::High => bar.high,
            Source::Low => bar.low,
            Source::Hl2 => (bar.high + bar.low) / 2.0,
            Source::Hlc3 => (bar.high + bar.low + bar.close) / 3.0,
            Source::Ohlc4 => (bar.open + bar.high + bar.low + bar.close) / 4.0,
            Source::Hlcc4 => (bar.high + bar.low + bar.close + bar.close) / 4.0,
        }
    }
}

/// The true range of a bar: the largest of `high − low`, `|high − previous close|` and
/// `|low − previous close|`. Without a previous close it is `high − low`.
pub fn true_range(bar: &Bar, prev_close: f64) -> f64 {
    let hl = bar.high - bar.low;
    if prev_close.is_nan() {
        return hl;
    }
    hl.max((bar.high - prev_close).abs())
        .max((bar.low - prev_close).abs())
}

/// The calendar period a timestamp falls in, for indicators that restart each day, week or
/// month. Periods are UTC; weeks start on Monday.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// One period for the whole series.
    None,
    /// A UTC day.
    Day,
    /// A week from Monday 00:00 UTC.
    Week,
    /// A UTC calendar month.
    Month,
}

impl Anchor {
    /// A number that is the same for two timestamps in the same period and different
    /// otherwise.
    pub fn period(self, time_ms: i64) -> i64 {
        use nxt_core::calendar::MS_PER_DAY;
        let day = time_ms.div_euclid(MS_PER_DAY);
        match self {
            Anchor::None => 0,
            Anchor::Day => day,
            // 1970-01-01 was a Thursday; shifting by 3 days puts week boundaries on Monday.
            Anchor::Week => (day + 3).div_euclid(7),
            Anchor::Month => {
                let date = nxt_core::DateTime::from_unix_ms(time_ms);
                date.year * 12 + i64::from(date.month) - 1
            }
        }
    }
}
