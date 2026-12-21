//! Alerts on line-like drawings: a horizontal line or ray, a trend line, a ray, an
//! extended line, or an edge of a parallel channel.
//!
//! An alert watches the prices the chart receives: the close of every bar an UpdateBars
//! adds or replaces, and every tick. For each price it works out on which side of its line
//! the price is, at the price's time:
//!
//! - *above* when the price is at or above the line, *below* when it is under it;
//! - crossing up is below, then above; crossing down is above, then below;
//! - the first price after the alert is set, after the data is replaced, after the drawing
//!   changed, or after a time where the line does not exist (before a ray's start, beyond a
//!   segment's ends) only learns the side and never fires;
//! - a gap in the data is no special case: the line is evaluated at the new price's time.
//!
//! `Once` fires the first time and is then spent until set again. `OncePerBar` fires at
//! most once in each bar of the displayed series, the bar being known by its open time:
//! a second crossing in the same bar is not reported, the next bar's first crossing is.
//! `EveryTime` fires on every crossing.
//!
//! Lines are straight in bar position and in the price scale of their pane: in log price
//! on a logarithmic scale. Everything is arithmetic on the anchors, in the order the prices
//! arrive, so the same data gives the same alerts live and in replay.

use nxt_protocol::{
    AlertCondition, AlertFiredRef, AlertRepeat, Anchor, EventList, RejectCode, ALL_ALERTS,
    MAIN_PANE,
};

use crate::engine::Engine;
use crate::model::{Chart, Drawing};
use crate::tools::id;

/// Most alerts held.
pub const MAX_ALERTS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Unknown,
    Below,
    Above,
}

/// What an alert saw of its drawing: a change of any of it starts the alert over.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    tool: u32,
    pane: u32,
    anchors: [Anchor; 3],
    count: usize,
    extend: (bool, bool),
}

impl Seen {
    fn of(d: &Drawing) -> Seen {
        let mut anchors = [Anchor {
            time_ms: 0,
            price: 0.0,
        }; 3];
        for (slot, a) in anchors.iter_mut().zip(&d.anchors) {
            *slot = *a;
        }
        Seen {
            tool: d.tool,
            pane: d.pane,
            anchors,
            count: d.anchors.len().min(3),
            extend: (d.style.extend_left, d.style.extend_right),
        }
    }
}

#[derive(Debug, Clone)]
struct Alert {
    id: u32,
    drawing: u32,
    edge: u32,
    condition: AlertCondition,
    repeat: AlertRepeat,
    label: String,
    side: Side,
    /// The open time of the bar the alert last fired in.
    fired_bar: Option<i64>,
    spent: bool,
    seen: Option<Seen>,
}

/// The alerts, in the order they were set.
#[derive(Debug, Default)]
pub struct Alerts {
    list: Vec<Alert>,
}

/// Whether `tool` can carry an alert, and how many edges it has.
fn edges(tool: u32) -> u32 {
    match tool {
        id::HORIZONTAL_LINE | id::HORIZONTAL_RAY | id::TREND_LINE | id::RAY | id::EXTENDED => 1,
        id::PARALLEL_CHANNEL => 3,
        _ => 0,
    }
}

/// Whether `d` can carry an alert on edge `edge`.
pub fn can_alert(d: &Drawing, edge: u32) -> bool {
    d.pane == MAIN_PANE && edge < edges(d.tool)
}

/// The value of `price` on the scale: the price, or its logarithm on a log scale.
fn value(price: f64, log: bool) -> Option<f64> {
    if !log {
        return Some(price);
    }
    (price > 0.0).then(|| libm::log(price))
}

fn price_of(value: f64, log: bool) -> f64 {
    if log {
        libm::exp(value)
    } else {
        value
    }
}

/// The price of edge `edge` of `d` at `time`, or `None` where the line does not exist.
pub fn line_price(d: &Drawing, edge: u32, chart: &dyn Chart, time: i64) -> Option<f64> {
    let a0 = *d.anchors.first()?;
    match d.tool {
        id::HORIZONTAL_LINE => return Some(a0.price),
        id::HORIZONTAL_RAY => return (time >= a0.time_ms).then_some(a0.price),
        _ => {}
    }
    let a1 = *d.anchors.get(1)?;
    let log = chart.log_scale(d.pane);
    let (i0, i1, i) = (
        chart.index(a0.time_ms),
        chart.index(a1.time_ms),
        chart.index(time),
    );
    if !(i0.is_finite() && i1.is_finite() && i.is_finite()) || i0 == i1 {
        return None;
    }
    let (v0, v1) = (value(a0.price, log)?, value(a1.price, log)?);
    let along = |at: f64| v0 + (v1 - v0) * (at - i0) / (i1 - i0);
    let (lo, hi) = (i0.min(i1), i0.max(i1));
    let within = |left: bool, right: bool| (left || i >= lo) && (right || i <= hi);
    let v = match d.tool {
        id::TREND_LINE => within(d.style.extend_left, d.style.extend_right).then(|| along(i))?,
        id::RAY => {
            let ahead = if i1 >= i0 { i >= i0 } else { i <= i0 };
            ahead.then(|| along(i))?
        }
        id::EXTENDED => along(i),
        id::PARALLEL_CHANNEL => {
            if !within(d.style.extend_left, d.style.extend_right) {
                return None;
            }
            let a2 = *d.anchors.get(2)?;
            let i2 = chart.index(a2.time_ms);
            let offset = value(a2.price, log)? - along(i2);
            let share = match edge {
                0 => 0.0,
                1 => 1.0,
                _ => 0.5,
            };
            along(i) + offset * share
        }
        _ => return None,
    };
    let price = price_of(v, log);
    price.is_finite().then_some(price)
}

impl Alerts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Sets alert `alert_id`, replacing and re-arming one with that id.
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        &mut self,
        drawings: &Engine,
        alert_id: u32,
        drawing_id: u32,
        edge: u32,
        condition: AlertCondition,
        repeat: AlertRepeat,
        label: &str,
    ) -> Result<(), RejectCode> {
        let d = drawings.get(drawing_id).ok_or(RejectCode::UnknownDrawing)?;
        if !can_alert(d, edge) {
            return Err(RejectCode::NoAlert);
        }
        let alert = Alert {
            id: alert_id,
            drawing: drawing_id,
            edge,
            condition,
            repeat,
            label: label.to_owned(),
            side: Side::Unknown,
            fired_bar: None,
            spent: false,
            seen: None,
        };
        let held = self.list.len();
        match self.list.iter_mut().find(|a| a.id == alert_id) {
            Some(slot) => *slot = alert,
            None if held >= MAX_ALERTS => return Err(RejectCode::TooMany),
            None => self.list.push(alert),
        }
        Ok(())
    }

    /// Removes alert `alert_id`, or every alert for [`ALL_ALERTS`].
    pub fn remove(&mut self, alert_id: u32) -> Result<(), RejectCode> {
        if alert_id == ALL_ALERTS {
            self.list.clear();
            return Ok(());
        }
        let at = self
            .list
            .iter()
            .position(|a| a.id == alert_id)
            .ok_or(RejectCode::UnknownAlert)?;
        self.list.remove(at);
        Ok(())
    }

    /// The data was replaced: every alert learns its side again.
    pub fn reset(&mut self) {
        for a in &mut self.list {
            a.side = Side::Unknown;
            a.fired_bar = None;
        }
    }

    /// Whether alert `alert_id` is spent: a `Once` alert that fired.
    pub fn spent(&self, alert_id: u32) -> Option<bool> {
        self.list.iter().find(|a| a.id == alert_id).map(|a| a.spent)
    }

    /// A new price at `time_ms`, in the bar of the displayed series that opens at
    /// `bar_time`. Writes an AlertFired to `events` for each alert that fires, flagged as
    /// replayed when `replayed` is set.
    #[allow(clippy::too_many_arguments)]
    pub fn observe(
        &mut self,
        drawings: &Engine,
        chart: &dyn Chart,
        time_ms: i64,
        price: f64,
        bar_time: i64,
        replayed: bool,
        events: &mut EventList,
    ) {
        for a in &mut self.list {
            if a.spent {
                continue;
            }
            let Some(d) = drawings.get(a.drawing) else {
                // Removed, maybe for an undo to bring back.
                a.side = Side::Unknown;
                a.seen = None;
                continue;
            };
            let seen = Seen::of(d);
            if a.seen != Some(seen) {
                a.seen = Some(seen);
                a.side = Side::Unknown;
            }
            let line = if can_alert(d, a.edge) {
                line_price(d, a.edge, chart, time_ms)
            } else {
                None
            };
            let Some(line) = line else {
                a.side = Side::Unknown;
                continue;
            };
            let side = if price >= line {
                Side::Above
            } else {
                Side::Below
            };
            let crossed = match (a.side, side) {
                (Side::Below, Side::Above) => Some(AlertCondition::CrossingUp),
                (Side::Above, Side::Below) => Some(AlertCondition::CrossingDown),
                _ => None,
            };
            a.side = side;
            let Some(direction) = crossed else {
                continue;
            };
            if a.condition != AlertCondition::Crossing && a.condition != direction {
                continue;
            }
            match a.repeat {
                AlertRepeat::Once => a.spent = true,
                AlertRepeat::OncePerBar => {
                    if a.fired_bar == Some(bar_time) {
                        continue;
                    }
                    a.fired_bar = Some(bar_time);
                }
                AlertRepeat::EveryTime => {}
            }
            events.alert_fired(&AlertFiredRef {
                alert_id: a.id,
                drawing_id: a.drawing,
                time_ms,
                price,
                line_price: line,
                direction,
                label: &a.label,
                replayed,
            });
        }
    }
}
