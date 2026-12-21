//! Alerts in the scene: their commands, and the prices they watch.

use nxt_protocol::Command;

use crate::drawing_layer::ChartView;
use crate::Engine;

impl Engine {
    /// Applies SetAlert or RemoveAlert. A refused one is answered with DrawingRejected,
    /// whose id is the alert's.
    pub(crate) fn alert_command(&mut self, command: &Command<'_>) {
        let result = match *command {
            Command::SetAlert {
                alert_id,
                drawing_id,
                edge,
                condition,
                repeat,
                label,
            } => self
                .alerts
                .set(
                    &self.drawings,
                    alert_id,
                    drawing_id,
                    edge,
                    condition,
                    repeat,
                    label,
                )
                .map_err(|code| (alert_id, code)),
            Command::RemoveAlert { alert_id } => self
                .alerts
                .remove(alert_id)
                .map_err(|code| (alert_id, code)),
            _ => Ok(()),
        };
        if let Err((id, code)) = result {
            self.pending.drawing_rejected(id, code);
        }
    }

    /// A new price at `time_ms`: the close of an updated or added bar, or a tick. Called
    /// once the displayed series holds it.
    pub(crate) fn observe_alerts(&mut self, time_ms: i64, price: f64) {
        if self.alerts.is_empty() {
            return;
        }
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
            drawings,
            alerts,
            pending,
            replaying,
            ..
        } = self;
        // The bars the user sees: the line's positions are theirs, and so is "a bar".
        let series = if *chart_type == nxt_protocol::ChartType::HeikinAshi {
            heikin.series()
        } else {
            crate::shown(base, resampled, derived)
        };
        let bar_time = series.last().map_or(time_ms, |bar| bar.time);
        let view = ChartView::new(series, time, panes, layout, sources, *price_decimals);
        alerts.observe(
            drawings, &view, time_ms, price, bar_time, *replaying, pending,
        );
    }

    /// The data was replaced: no alert knows which side of its line the price is on.
    pub(crate) fn reset_alerts(&mut self) {
        self.alerts.reset();
    }
}
