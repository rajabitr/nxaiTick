//! What an indicator declares about itself: its parameters, its outputs and how to draw them.

/// How an output column is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotKind {
    /// A line through the values.
    Line,
    /// Horizontal segments that jump at each change, for values that hold over a period.
    StepLine,
    /// Bars up or down from zero.
    Histogram,
    /// Columns up from the bottom of the pane, like volume.
    Columns,
    /// One dot per value.
    Dots,
    /// A horizontal line at the last value, across the pane.
    Level,
    /// A horizontal histogram along the price axis. The column holds `NaN`; the data come
    /// from [`crate::Indicator::profile`].
    Profile,
    /// Not drawn; the column is data for the legend or for other code.
    Hidden,
}

/// One output column of an indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputSpec {
    /// A short name, used in the legend and in the host API.
    pub name: &'static str,
    /// How the column is drawn.
    pub plot: PlotKind,
    /// `Some` for an optional output: one that a parameter can switch off. `None` for an
    /// output that is always on.
    pub when: Option<When>,
}

/// The condition that switches an optional output off.
///
/// While the output is off its column still has a value for every bar (the indicator
/// computes it, or leaves it `NaN`), but a host draws nothing for it, leaves it out of the
/// legend and out of the price scale, and gives it no place of its own in the palette. An
/// optional output is numbered after the levels, not among the other outputs, so that adding
/// one to an indicator does not renumber the plots a host already styles. Optional outputs
/// come last in [`Info::outputs`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    /// Index of the parameter that decides.
    pub param: usize,
    /// The output is off while that parameter has this value, for example the index of the
    /// choice `none`.
    pub off: f64,
    /// Indexes of parameters that only this output reads. The legend title leaves them out
    /// while the output is off.
    pub only: &'static [usize],
}

impl OutputSpec {
    /// An output that is always on.
    pub const fn new(name: &'static str, plot: PlotKind) -> OutputSpec {
        OutputSpec {
            name,
            plot,
            when: None,
        }
    }

    /// Whether the output is on for these parameters (a full list, as [`crate::check`]
    /// returns it).
    pub fn is_on(&self, params: &[f64]) -> bool {
        match self.when {
            None => true,
            Some(when) => params.get(when.param).is_none_or(|&v| v != when.off),
        }
    }
}

/// How the area between two outputs is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillKind {
    /// One color between the two outputs, as for Bollinger Bands.
    Band,
    /// A color that depends on which output is above, as for the Ichimoku cloud.
    Cloud,
}

/// A filled area between two outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fill {
    /// How the area is colored.
    pub kind: FillKind,
    /// Index of the first output (the upper one for a band).
    pub a: usize,
    /// Index of the second output.
    pub b: usize,
}

/// A fixed horizontal line in the indicator's pane, such as 30 and 70 for RSI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// A short name.
    pub name: &'static str,
    /// Where the line is.
    pub value: f64,
}

/// Where an indicator draws by default. The caller can override it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// On the price pane, sharing the price scale.
    Overlay,
    /// In a pane of its own.
    Pane,
}

/// One parameter of an indicator. Every parameter travels as an `f64`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSpec {
    /// A short name, used in errors and in the host API.
    pub name: &'static str,
    /// The value used when the caller gives none.
    pub default: f64,
    /// The smallest value accepted.
    pub min: f64,
    /// The largest value accepted.
    pub max: f64,
    /// Whether the value must be a whole number.
    pub integer: bool,
    /// For a choice, the names of the choices; the value is an index into this list.
    /// Empty for a number.
    pub choices: &'static [&'static str],
}

impl ParamSpec {
    /// A whole-number parameter.
    pub const fn int(name: &'static str, default: f64, min: f64, max: f64) -> ParamSpec {
        ParamSpec {
            name,
            default,
            min,
            max,
            integer: true,
            choices: &[],
        }
    }

    /// A real-number parameter.
    pub const fn real(name: &'static str, default: f64, min: f64, max: f64) -> ParamSpec {
        ParamSpec {
            name,
            default,
            min,
            max,
            integer: false,
            choices: &[],
        }
    }

    /// A choice among named options; the value is an index into `choices`.
    pub const fn choice(
        name: &'static str,
        default: f64,
        choices: &'static [&'static str],
    ) -> ParamSpec {
        ParamSpec {
            name,
            default,
            min: 0.0,
            max: (choices.len() - 1) as f64,
            integer: true,
            choices,
        }
    }
}

/// Everything static about one kind of indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    /// The number that names the kind on the wire.
    pub kind: u32,
    /// The string that names the kind in the host API, lowercase.
    pub name: &'static str,
    /// A human-readable title.
    pub title: &'static str,
    /// The parameters, in order.
    pub params: &'static [ParamSpec],
    /// The output columns, in order.
    pub outputs: &'static [OutputSpec],
    /// Filled areas between outputs.
    pub fills: &'static [Fill],
    /// Fixed horizontal lines.
    pub levels: &'static [Level],
    /// Where the indicator draws by default.
    pub placement: Placement,
}

impl Info {
    /// How many outputs are always on. Optional outputs (see [`When`]) come after them.
    pub fn fixed_outputs(&self) -> usize {
        self.outputs.iter().take_while(|o| o.when.is_none()).count()
    }
}
