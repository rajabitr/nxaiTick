//! Making indicators from a kind number or a name and a list of parameters.

use crate::indicators::{
    Adx, Atr, Bollinger, Cci, Donchian, Ema, Ichimoku, Keltner, Macd, Mfi, Obv, ParabolicSar,
    Pivots, Rsi, Sma, StochRsi, Stochastic, SuperTrend, Volume, VolumeProfile, Vwap, WilliamsR,
    Wma,
};
use crate::{Indicator, Info, ParamSpec};
use std::fmt;

/// Makes an indicator from a full, checked parameter list (one value per
/// [`Info::params`] entry, in range). It may still reject a combination of values.
pub type Make = fn(&[f64]) -> Result<Box<dyn Indicator>, ParamError>;

/// One kind of indicator: what it declares, and how to make one.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// What the kind declares.
    pub info: &'static Info,
    /// Makes one.
    pub make: Make,
}

/// The 23 built-in indicators, in kind order (kinds 1 to 23).
pub const BUILTINS: &[Entry] = &[
    Entry {
        info: &Sma::INFO,
        make: Sma::make,
    },
    Entry {
        info: &Ema::INFO,
        make: Ema::make,
    },
    Entry {
        info: &Wma::INFO,
        make: Wma::make,
    },
    Entry {
        info: &Vwap::INFO,
        make: Vwap::make,
    },
    Entry {
        info: &Bollinger::INFO,
        make: Bollinger::make,
    },
    Entry {
        info: &Ichimoku::INFO,
        make: Ichimoku::make,
    },
    Entry {
        info: &SuperTrend::INFO,
        make: SuperTrend::make,
    },
    Entry {
        info: &ParabolicSar::INFO,
        make: ParabolicSar::make,
    },
    Entry {
        info: &Donchian::INFO,
        make: Donchian::make,
    },
    Entry {
        info: &Keltner::INFO,
        make: Keltner::make,
    },
    Entry {
        info: &Pivots::INFO,
        make: Pivots::make,
    },
    Entry {
        info: &VolumeProfile::INFO,
        make: VolumeProfile::make,
    },
    Entry {
        info: &Volume::INFO,
        make: Volume::make,
    },
    Entry {
        info: &Rsi::INFO,
        make: Rsi::make,
    },
    Entry {
        info: &Macd::INFO,
        make: Macd::make,
    },
    Entry {
        info: &Stochastic::INFO,
        make: Stochastic::make,
    },
    Entry {
        info: &Atr::INFO,
        make: Atr::make,
    },
    Entry {
        info: &Adx::INFO,
        make: Adx::make,
    },
    Entry {
        info: &Cci::INFO,
        make: Cci::make,
    },
    Entry {
        info: &Obv::INFO,
        make: Obv::make,
    },
    Entry {
        info: &Mfi::INFO,
        make: Mfi::make,
    },
    Entry {
        info: &WilliamsR::INFO,
        make: WilliamsR::make,
    },
    Entry {
        info: &StochRsi::INFO,
        make: StochRsi::make,
    },
];

/// Kinds below this number are reserved for built-in indicators.
pub const FIRST_CUSTOM_KIND: u32 = 1024;

/// Why parameters were rejected. The number is stable and travels on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ParamErrorCode {
    /// No indicator has this kind number or name.
    UnknownKind = 1,
    /// More parameters than the indicator has.
    TooMany = 2,
    /// A parameter is `NaN` or infinite.
    NotFinite = 3,
    /// A parameter is outside its range.
    OutOfRange = 4,
    /// A whole-number parameter has a fraction.
    NotInteger = 5,
    /// Each parameter is valid, but the combination is not.
    Invalid = 6,
}

/// Parameters an indicator rejected, with a message for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamError {
    /// What went wrong.
    pub code: ParamErrorCode,
    /// The index of the parameter at fault, if one is.
    pub param: Option<usize>,
    /// A sentence that names the indicator, the parameter and the accepted values.
    pub message: String,
}

impl ParamError {
    /// A rejected combination of parameters.
    pub fn invalid(message: &str) -> ParamError {
        ParamError {
            code: ParamErrorCode::Invalid,
            param: None,
            message: message.to_string(),
        }
    }
}

impl fmt::Display for ParamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParamError {}

/// Why [`Registry::register`] refused an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// The kind number is below [`FIRST_CUSTOM_KIND`].
    ReservedKind(u32),
    /// Another entry has this kind number.
    DuplicateKind(u32),
    /// Another entry has this name.
    DuplicateName(&'static str),
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegisterError::ReservedKind(k) => write!(
                f,
                "kind {k} is reserved for built-in indicators; custom kinds start at {FIRST_CUSTOM_KIND}"
            ),
            RegisterError::DuplicateKind(k) => write!(f, "kind {k} is already registered"),
            RegisterError::DuplicateName(n) => write!(f, "the name \"{n}\" is already registered"),
        }
    }
}

impl std::error::Error for RegisterError {}

/// The indicators an engine can make: the built-ins and any registered custom ones.
#[derive(Clone, Debug)]
pub struct Registry {
    entries: Vec<Entry>,
}

impl Default for Registry {
    fn default() -> Registry {
        Registry::new()
    }
}

impl Registry {
    /// A registry with the 23 built-in indicators.
    pub fn new() -> Registry {
        Registry {
            entries: BUILTINS.to_vec(),
        }
    }

    /// Adds a custom indicator. Its kind must be at least [`FIRST_CUSTOM_KIND`], and its kind
    /// and name must be new.
    pub fn register(&mut self, entry: Entry) -> Result<(), RegisterError> {
        let kind = entry.info.kind;
        if kind < FIRST_CUSTOM_KIND {
            return Err(RegisterError::ReservedKind(kind));
        }
        if self.find(kind).is_some() {
            return Err(RegisterError::DuplicateKind(kind));
        }
        if self.find_named(entry.info.name).is_some() {
            return Err(RegisterError::DuplicateName(entry.info.name));
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Every entry, built-ins first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The entry for a kind number.
    pub fn find(&self, kind: u32) -> Option<&Entry> {
        self.entries.iter().find(|e| e.info.kind == kind)
    }

    /// The entry for a name.
    pub fn find_named(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.info.name == name)
    }

    /// Makes an indicator of `kind`. Missing trailing parameters take their defaults.
    pub fn create(&self, kind: u32, params: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        let entry = self.find(kind).ok_or_else(|| ParamError {
            code: ParamErrorCode::UnknownKind,
            param: None,
            message: format!("no indicator has kind {kind}"),
        })?;
        make(entry, params)
    }

    /// Makes an indicator by name. Missing trailing parameters take their defaults.
    pub fn create_named(
        &self,
        name: &str,
        params: &[f64],
    ) -> Result<Box<dyn Indicator>, ParamError> {
        let entry = self.find_named(name).ok_or_else(|| ParamError {
            code: ParamErrorCode::UnknownKind,
            param: None,
            message: format!("no indicator is named \"{name}\""),
        })?;
        make(entry, params)
    }
}

fn make(entry: &Entry, params: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
    let full = check(entry.info, params)?;
    (entry.make)(&full)
}

/// Checks `given` against the parameters of `info` and fills in the defaults.
pub fn check(info: &Info, given: &[f64]) -> Result<Vec<f64>, ParamError> {
    let specs = info.params;
    if given.len() > specs.len() {
        return Err(ParamError {
            code: ParamErrorCode::TooMany,
            param: None,
            message: format!(
                "{}: {} parameters given, but it takes at most {}",
                info.name,
                given.len(),
                specs.len()
            ),
        });
    }
    let mut full = Vec::with_capacity(specs.len());
    for (i, spec) in specs.iter().enumerate() {
        let value = given.get(i).copied().unwrap_or(spec.default);
        check_one(info.name, i, spec, value)?;
        full.push(value);
    }
    Ok(full)
}

fn check_one(name: &str, i: usize, spec: &ParamSpec, value: f64) -> Result<(), ParamError> {
    let fail = |code, message| {
        Err(ParamError {
            code,
            param: Some(i),
            message,
        })
    };
    let what = format!("{name}: parameter {i} ({})", spec.name);
    if !value.is_finite() {
        return fail(
            ParamErrorCode::NotFinite,
            format!("{what} is {value}, but it must be a finite number"),
        );
    }
    if spec.integer && value.fract() != 0.0 {
        return fail(
            ParamErrorCode::NotInteger,
            format!("{what} is {value}, but it must be a whole number"),
        );
    }
    if value < spec.min || value > spec.max {
        let message = if spec.choices.is_empty() {
            format!(
                "{what} is {value}, but it must be between {} and {}",
                spec.min, spec.max
            )
        } else {
            let list: Vec<String> = spec
                .choices
                .iter()
                .enumerate()
                .map(|(k, c)| format!("{k} ({c})"))
                .collect();
            format!(
                "{what} is {value}, but it must be one of {}",
                list.join(", ")
            )
        };
        return fail(ParamErrorCode::OutOfRange, message);
    }
    Ok(())
}
