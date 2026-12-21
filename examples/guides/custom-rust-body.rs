//! A custom indicator: the body of each candle (close minus open) and its average.

use nxt_indicators::pieces::MovingSum;
use nxt_indicators::{
    Bar, Entry, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind, UpdateKind,
};

/// The kind number of the indicator. Kinds below 1024 belong to the built-in indicators.
pub const KIND: u32 = 1024;

#[derive(Clone, Debug)]
pub struct Body {
    sum: MovingSum,
    bars: u64,
    out: [f64; 2],
    warmup: usize,
}

impl Body {
    /// What the registry and the host know about it: name, parameters, outputs, placement.
    pub const INFO: Info = Info {
        kind: KIND,
        name: "body",
        title: "Candle Body",
        params: &[ParamSpec::int("length", 10.0, 1.0, 10_000.0)],
        outputs: &[
            OutputSpec::new("body", PlotKind::Histogram),
            OutputSpec::new("average", PlotKind::Line),
        ],
        fills: &[],
        levels: &[],
        placement: Placement::Pane,
    };

    pub fn new(length: usize) -> Body {
        Body {
            sum: MovingSum::new(length),
            bars: 0,
            out: [f64::NAN; 2],
            warmup: length - 1,
        }
    }

    /// The registry calls this with every parameter present and already checked.
    pub fn make(params: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(Body::new(params[0] as usize)))
    }

    /// The entry to give to `Registry::register`.
    pub const ENTRY: Entry = Entry {
        info: &Body::INFO,
        make: Body::make,
    };
}

impl Indicator for Body {
    fn update(&mut self, bar: &Bar, kind: UpdateKind) -> &[f64] {
        if kind == UpdateKind::ReplaceLast && self.bars > 0 {
            self.sum.undo(); // go back to the state before the bar that is replaced
        } else {
            self.bars += 1;
        }
        let body = bar.close - bar.open;
        self.sum.push(body);
        self.out = [body, self.sum.mean()]; // mean() is NaN until `length` bodies were pushed
        &self.out
    }

    fn reset(&mut self) {
        self.sum.clear();
        self.bars = 0;
        self.out = [f64::NAN; 2];
    }

    fn warmup(&self) -> usize {
        self.warmup
    }

    fn outputs(&self) -> &'static [OutputSpec] {
        Body::INFO.outputs
    }

    fn placement(&self) -> Placement {
        Body::INFO.placement
    }

    fn snapshot(&self) -> Option<Box<dyn Indicator>> {
        Some(Box::new(self.clone())) // replay keeps copies; without this it computes again from bar 0
    }
}
