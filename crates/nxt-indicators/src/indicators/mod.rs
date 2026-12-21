//! The built-in indicators.
//!
//! Each indicator keeps its scalar state in one `Copy` struct and saves a copy before every
//! bar; its pieces (see [`crate::pieces`]) save their own. Replacing the last bar restores
//! all of it and applies the new bar, so the result never depends on how many times the bar
//! changed.

mod averages;
mod bands;
mod oscillators;
mod profile;
mod trend;

pub use averages::{Ema, Sma, Volume, Vwap, Wma};
pub use bands::{Bollinger, Donchian, Keltner};
pub use oscillators::{Adx, Atr, Cci, Macd, Mfi, Obv, Rsi, StochRsi, Stochastic, WilliamsR};
pub use profile::VolumeProfile;
pub use trend::{Ichimoku, ParabolicSar, PivotKind, Pivots, SuperTrend};

/// Implements [`crate::Indicator`] for a type with the fields `bars: u64`, `out: [f64; N]`
/// and `warmup: usize`, and the methods `step(&mut self, &Bar)` (apply a bar and set `out`),
/// `undo(&mut self)` (restore the state before the last `step`) and `clear(&mut self)`
/// (forget every bar). Extra trait methods follow the info constant.
macro_rules! streaming {
    ($t:ty, $info:expr $(, $($extra:tt)*)?) => {
        impl $crate::Indicator for $t {
            fn update(&mut self, bar: &$crate::Bar, kind: $crate::UpdateKind) -> &[f64] {
                if kind == $crate::UpdateKind::ReplaceLast && self.bars > 0 {
                    self.undo();
                } else {
                    self.bars += 1;
                }
                self.step(bar);
                &self.out
            }

            fn reset(&mut self) {
                self.bars = 0;
                self.out.fill(f64::NAN);
                self.clear();
            }

            fn warmup(&self) -> usize {
                self.warmup
            }

            fn outputs(&self) -> &'static [$crate::OutputSpec] {
                $info.outputs
            }

            fn placement(&self) -> $crate::Placement {
                $info.placement
            }

            fn fills(&self) -> &'static [$crate::Fill] {
                $info.fills
            }

            fn levels(&self) -> &'static [$crate::Level] {
                $info.levels
            }

            #[cfg(feature = "snapshot")]
            fn snapshot(&self) -> Option<Box<dyn $crate::Indicator>> {
                Some(Box::new(self.clone()))
            }

            $($($extra)*)?
        }
    };
}
pub(crate) use streaming;

/// A parameter as a count. The registry has already checked it is a whole number in range.
pub(crate) fn count(value: f64) -> usize {
    value as usize
}
