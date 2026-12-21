//! The signal overlay in the scene: its commands, its drawings in the drawings layer, and
//! clicks on them.

use nxt_protocol::{Command, Pointer, PointerKind};

use crate::drawing_layer::{ChartView, Measurer, QuietMeasurer};
use crate::{Engine, DRAWINGS};

/// The first tool number that makes a drawing: below it are the cursor tools.
const FIRST_DRAWING_TOOL: u32 = 10;

/// Runs `$body` with `$view`, the chart view, and the signal overlay, the user's drawings,
/// the text cache, the pending events and the display list borrowed from the engine.
macro_rules! with_signals {
    ($engine:expr, |$view:ident, $signals:ident, $drawings:ident, $text:ident, $pending:ident, $display:ident| $body:expr) => {{
        let Engine {
            base,
            resampled,
            derived,
            heikin,
            chart_type,
            time,
            panes,
            layout,
            sources,
            price_decimals,
            signals: $signals,
            drawings: $drawings,
            text: $text,
            pending: $pending,
            display: $display,
            ..
        } = $engine;
        let series = if *chart_type == nxt_protocol::ChartType::HeikinAshi {
            heikin.series()
        } else {
            crate::shown(base, resampled, derived)
        };
        let $view = ChartView::new(series, time, panes, layout, sources, *price_decimals);
        $body
    }};
}

impl Engine {
    /// Applies SetSignalMap, SetSignals or ClearSignals.
    pub(crate) fn signal_command(&mut self, command: &Command<'_>) {
        let interval_ms = self.displayed().interval_ms();
        if self
            .signals
            .command(command, interval_ms, &mut self.pending)
        {
            self.dirty[crate::DRAWINGS] = true;
        }
    }

    /// The displayed series' interval may have changed.
    pub(crate) fn signals_interval_changed(&mut self) {
        let interval_ms = self.displayed().interval_ms();
        if self.signals.set_interval(interval_ms) {
            self.dirty[crate::DRAWINGS] = true;
        }
    }

    /// Paints the signals' drawings into the drawings layer, which is open.
    pub(crate) fn paint_signals(&mut self) {
        if self.signals.is_empty() {
            return;
        }
        with_signals!(self, |view, signals, _drawings, text, pending, display| {
            let mut measure = Measurer {
                text,
                events: pending,
                layer: DRAWINGS,
            };
            signals.paint(&view, &mut measure, display);
        });
    }

    /// Sends SignalClicked when a click lands on a signal's drawing.
    ///
    /// Only a press with a cursor tool, on a plot, where the user's own drawings have
    /// nothing. The pointer is never consumed: the chart and the drawing engine see it as
    /// they would without signals.
    pub(crate) fn signal_pointer(&mut self, pointer: &Pointer) {
        if pointer.kind != PointerKind::Down
            || self.signals.is_empty()
            || self.drawings.tool() >= FIRST_DRAWING_TOOL
            || !self
                .layout
                .in_plot(f64::from(pointer.x), f64::from(pointer.y))
        {
            return;
        }
        let at = [pointer.x, pointer.y];
        if self.dirty[crate::BASE] {
            // The view changed since the last frame: the user's geometry is stale.
            self.drawings.invalidate();
        }
        let owner = with_signals!(self, |view, signals, drawings, text, _pending, _display| {
            // Hit-testing between frames measures without asking the host.
            let mut measure = QuietMeasurer { text };
            if drawings.hit_test(&view, &mut measure, at).is_some() {
                None
            } else {
                signals.hit(&view, &mut measure, at)
            }
        });
        if let Some(owner) = owner {
            self.pending.signal_clicked(owner);
        }
    }
}
