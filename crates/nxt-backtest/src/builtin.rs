//! The built-in strategies by name, with their parameters and the checks on them. The
//! command line and the WebAssembly simulator build strategies here, so the same name and
//! parameters give the same strategy, and the same report, everywhere.

use nxt_sim::Fixed;

use crate::data::Signal;
use crate::strategies::{DonchianBreakout, RsiReversion, SignalList, SmaCross};
use crate::strategy::Strategy;

/// A built-in strategy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyKind {
    /// [`SmaCross`], named `sma-cross`.
    Sma,
    /// [`RsiReversion`], named `rsi-reversion`.
    Rsi,
    /// [`DonchianBreakout`], named `donchian`.
    Donchian,
    /// [`SignalList`], named `signals`.
    Signals,
}

impl StrategyKind {
    /// The strategy with this name: `sma-cross`, `rsi-reversion`, `donchian` or `signals`.
    pub fn parse(name: &str) -> Result<StrategyKind, String> {
        match name {
            "sma-cross" => Ok(StrategyKind::Sma),
            "rsi-reversion" => Ok(StrategyKind::Rsi),
            "donchian" => Ok(StrategyKind::Donchian),
            "signals" => Ok(StrategyKind::Signals),
            _ => Err(format!(
                "unknown strategy {name:?}; use sma-cross, rsi-reversion, donchian or signals"
            )),
        }
    }

    /// Parameter names with their defaults, in report order.
    pub fn defaults(self) -> &'static [(&'static str, f64)] {
        match self {
            StrategyKind::Sma => &[("fast", 10.0), ("slow", 30.0), ("qty", 1.0)],
            StrategyKind::Rsi => &[
                ("length", 14.0),
                ("lower", 30.0),
                ("exit", 50.0),
                ("qty", 1.0),
            ],
            StrategyKind::Donchian => &[("entry", 20.0), ("exit", 10.0), ("qty", 1.0)],
            StrategyKind::Signals => &[],
        }
    }

    /// The message for a parameter this strategy does not have.
    pub fn unknown_param(self, name: &str) -> String {
        let names: Vec<&str> = self.defaults().iter().map(|(n, _)| *n).collect();
        if names.is_empty() {
            "the signals strategy has no parameters".to_string()
        } else {
            format!(
                "unknown parameter {name:?}; this strategy has {}",
                names.join(", ")
            )
        }
    }

    /// Builds the strategy. `value` gives a parameter's value by name (NaN when it has
    /// none); `signals` are the signals of [`StrategyKind::Signals`]. The error says which
    /// parameter is wrong and why. The strategy is `Send`, so a host can keep it in a
    /// shared table.
    pub fn build(
        self,
        value: &dyn Fn(&str) -> f64,
        signals: &[Signal],
    ) -> Result<Box<dyn Strategy + Send>, String> {
        let whole = |name: &str| -> Result<usize, String> {
            let v = value(name);
            if v.fract() == 0.0 && (1.0..=1e9).contains(&v) {
                Ok(v as usize)
            } else {
                Err(format!(
                    "parameter {name} must be a whole number of at least 1, got {v}"
                ))
            }
        };
        let qty = || -> Result<Fixed, String> {
            let v = value("qty");
            Fixed::from_f64(v)
                .filter(|q| q.is_positive())
                .ok_or_else(|| format!("parameter qty must be positive, got {v}"))
        };
        let level = |name: &str| -> Result<f64, String> {
            let v = value(name);
            if (0.0..=100.0).contains(&v) {
                Ok(v)
            } else {
                Err(format!(
                    "parameter {name} must be between 0 and 100, got {v}"
                ))
            }
        };
        Ok(match self {
            StrategyKind::Sma => {
                let (fast, slow) = (whole("fast")?, whole("slow")?);
                if fast >= slow {
                    return Err(format!(
                        "parameter fast ({fast}) must be below slow ({slow})"
                    ));
                }
                Box::new(SmaCross::new(fast, slow, qty()?))
            }
            StrategyKind::Rsi => Box::new(RsiReversion::new(
                whole("length")?,
                level("lower")?,
                level("exit")?,
                qty()?,
            )),
            StrategyKind::Donchian => Box::new(DonchianBreakout::new(
                whole("entry")?,
                whole("exit")?,
                qty()?,
            )),
            StrategyKind::Signals => Box::new(SignalList::new(signals.to_vec())),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::StrategyKind;

    #[test]
    fn names_parse_and_defaults_build() {
        for name in ["sma-cross", "rsi-reversion", "donchian", "signals"] {
            let kind = StrategyKind::parse(name).unwrap();
            let value = |n: &str| {
                kind.defaults()
                    .iter()
                    .find(|(k, _)| *k == n)
                    .map_or(f64::NAN, |(_, v)| *v)
            };
            assert!(kind.build(&value, &[]).is_ok(), "{name}");
        }
        assert!(StrategyKind::parse("sma_cross").is_err());
    }

    #[test]
    fn bad_values_are_refused_with_the_parameter_named() {
        let kind = StrategyKind::Sma;
        let value = |n: &str| match n {
            "fast" => 30.0,
            "slow" => 10.0,
            _ => 1.0,
        };
        let error = kind.build(&value, &[]).err().unwrap();
        assert_eq!(error, "parameter fast (30) must be below slow (10)");
        let error = kind.build(&|_| 2.5, &[]).err().unwrap();
        assert!(error.starts_with("parameter fast must be a whole number"));
    }
}
