//! Replay in the chart: the engine as the sink a [`Replay`] drives, the replay commands,
//! the pick-a-start-bar mode, and the events that report the replay, the bar under the
//! crosshair and the values a host asks for.
//!
//! # Rules
//!
//! - During a replay the base series is a prefix of the history the replay holds. The bars
//!   after the cursor are not in the engine, so nothing draws them, no readout shows them
//!   and no QueryValues reads them. Drawings stay; signals after the cursor are hidden.
//! - A step forward goes through the same path as an UpdateBars: the displayed bars,
//!   indicators, Heikin Ashi bars and alerts follow it as they follow live data. AlertFired
//!   is flagged as replayed.
//! - A step back, a seek and a start are loads: nothing fires, and the indicators restore
//!   their nearest checkpoint (see the sources module).
//! - Live data during a replay goes into the history, not the chart. Leaving the replay
//!   shows it. A SetBars leaves the replay.
//! - The host owns the clock: the core moves only on ReplayStep, ReplaySeek and Advance.

use crate::live::core_bar;
use crate::text::LAYERS;
use crate::{Engine, DRAWINGS, OVERLAY};
use nxt_core::{Bar, CandleBuilder, Clock, Series};
use nxt_protocol::{
    replay_flag, Bars, Pointer, PointerKind, ReplayMode, MAIN_SOURCE, NO_BAR, NO_PANE,
};
use nxt_replay::{BarSink, Mode};

/// Most plots one Values carries.
const MAX_PLOTS: usize = 64;

/// The mouse buttons bit of the primary button.
const PRIMARY_BUTTON: u32 = 1;

/// What a ReplayState reports, to send one only when it changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ReplayReport {
    mode: ReplayMode,
    flags: u32,
    cursor_ms: i64,
    speed: f64,
    index: i32,
}

impl ReplayReport {
    pub(crate) const OFF: ReplayReport = ReplayReport {
        mode: ReplayMode::Off,
        flags: 0,
        cursor_ms: 0,
        speed: 1.0,
        index: NO_BAR,
    };
}

/// What a Crosshair reports: the bar's time, its index and the pane's id.
pub(crate) type CrosshairReport = (i64, i32, u32);

/// The crosshair report with no bar under the pointer.
pub(crate) const NO_CROSSHAIR: CrosshairReport = (0, NO_BAR, NO_PANE);

impl BarSink for Engine {
    fn feed<I: Iterator<Item = Bar>>(&mut self, bars: I) {
        let before = self.displayed().len();
        let interval_before = self.interval_series().len();
        for bar in bars {
            if self.base.update(bar).is_ok() {
                self.base_changed_at_end();
                self.observe_alerts(bar.time, bar.close);
            }
        }
        self.shown_changed_at_end(interval_before, before);
    }

    fn jump(&mut self, history: &Series, keep: usize, forming: Option<Bar>, trusted: usize) {
        let old_len = self.base.len();
        let old_shown = self.interval_series().len();
        let same = trusted.min(keep).min(old_len);
        let clock = Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        };
        // The displayed bars before `from` are those they were.
        let mut from = old_shown;
        if same < old_len {
            self.base.truncate(same);
            from = match &mut self.resampled {
                Some(resampled) => {
                    resampled.truncated(&self.base, clock);
                    resampled.bars().len().saturating_sub(1)
                }
                None => same,
            };
        }
        let mut grew = false;
        for bar in history.bars(same..keep).chain(forming) {
            if self.base.append(bar).is_err() {
                continue;
            }
            grew = true;
            if let Some(resampled) = &mut self.resampled {
                resampled.last_changed(&self.base, clock);
            }
        }
        if grew {
            // The last bar kept may have gained base bars in its bucket.
            from = from.min(old_shown.saturating_sub(1));
        }
        from = from.min(self.interval_series().len());
        if let Some(derived) = &mut self.derived {
            // From here on `from` counts elements.
            from = derived.follow_end(crate::interval_bars(&self.base, &self.resampled), from);
        }
        let len = self.displayed().len();
        from = from.min(len);
        if self.chart_type == nxt_protocol::ChartType::HeikinAshi {
            self.heikin.truncate(from);
            let series = crate::shown(&self.base, &self.resampled, &self.derived);
            self.heikin.follow_end(series, from);
        }
        self.sources_jumped(from);
        self.reset_alerts();
        self.time.set_bar_count(len);
        self.drawings.invalidate();
        self.dirty = [true; LAYERS];
    }
}

impl Engine {
    /// Runs `step` with the replay taken out of the engine, the engine as its sink.
    fn with_replay<R>(
        &mut self,
        step: impl FnOnce(&mut nxt_replay::Replay, &mut Engine) -> R,
    ) -> R {
        let mut replay = std::mem::take(&mut self.replay);
        let result = step(&mut replay, self);
        self.replay = replay;
        self.replay_moved();
        result
    }

    /// Whether a replay is on.
    pub fn in_replay(&self) -> bool {
        self.replaying
    }

    /// The whole series during a replay, the bars after the cursor included; the base
    /// series otherwise.
    pub fn history(&self) -> &Series {
        if self.replaying {
            self.replay.history()
        } else {
            &self.base
        }
    }

    /// Starts a replay at the last step at or before `at_ms`, or moves a replay that is on
    /// there. `sub_interval_ms` above 0 forms bars from sub-bars of that interval.
    pub(crate) fn replay_start(&mut self, at_ms: i64, sub_interval_ms: i64) {
        if !cfg!(feature = "replay") || self.base.is_empty() {
            return;
        }
        self.picking = false;
        if self.replaying {
            self.with_replay(|replay, engine| replay.restart(at_ms, sub_interval_ms, engine));
            return;
        }
        self.replaying = true;
        self.sources_start_replay();
        let history = self.base.clone();
        self.with_replay(|replay, engine| replay.start(history, at_ms, sub_interval_ms, engine));
    }

    /// Leaves the replay: every bar of the history is shown.
    pub(crate) fn replay_stop(&mut self) {
        if !self.replaying {
            return;
        }
        self.with_replay(|replay, engine| {
            replay.stop(engine);
        });
        self.replaying = false;
        self.sources_end_replay();
        self.replay_moved();
    }

    /// Leaves the replay without showing its history: the data is about to be replaced.
    pub(crate) fn replay_drop(&mut self) {
        if self.replaying {
            self.replay.clear();
            self.replaying = false;
            self.sources_end_replay();
            self.replay_moved();
        }
    }

    pub(crate) fn replay_command(&mut self, command: &nxt_protocol::Command<'_>) {
        use nxt_protocol::Command;
        // Without the feature a replay never starts; QueryValues still answers.
        if !cfg!(feature = "replay") && !matches!(command, Command::QueryValues { .. }) {
            return;
        }
        match *command {
            Command::ReplayStart {
                at_ms,
                sub_interval_ms,
            } => self.replay_start(at_ms, sub_interval_ms),
            Command::ReplayStop => self.replay_stop(),
            Command::ReplayPlay { speed } => {
                self.replay.play(speed);
                self.replay_moved();
            }
            Command::ReplayPause => {
                self.replay.pause();
                self.replay_moved();
            }
            Command::ReplayStep { steps } => {
                if self.replaying {
                    self.with_replay(|replay, engine| replay.step(i64::from(steps), engine));
                }
            }
            Command::ReplaySeek { at_ms } => {
                if self.replaying {
                    self.with_replay(|replay, engine| replay.seek(at_ms, engine));
                }
            }
            Command::Advance { elapsed_ms } => {
                if self.replay.mode() == Mode::Playing {
                    self.with_replay(|replay, engine| replay.advance(elapsed_ms, engine));
                }
            }
            Command::SetSubBars { interval_ms, bars } => {
                if self
                    .replay
                    .set_sub_bars(interval_ms, bars.iter().map(core_bar))
                {
                    self.replay_moved();
                }
            }
            Command::ReplayPick { on } => {
                if on != self.picking {
                    self.picking = on;
                    self.dirty[OVERLAY] = true;
                }
            }
            Command::QueryValues {
                request_id,
                source_id,
                from_index,
                count,
            } => self.query_values(request_id, source_id, from_index, count),
            _ => {}
        }
    }

    /// After the cursor or the state of the replay changed: the signals after the cursor
    /// are hidden.
    fn replay_moved(&mut self) {
        let limit = if self.replaying {
            self.replay.cursor_ms()
        } else {
            None
        };
        if self.signals.set_limit(limit) | self.trading.set_limit(limit) {
            self.dirty[DRAWINGS] = true;
        }
        self.dirty[OVERLAY] = true;
    }

    /// UpdateBars during a replay: the bars go into the history.
    pub(crate) fn replay_update_bars(&mut self, bars: Bars<'_>) {
        self.replay.live(|history| {
            for bar in bars.iter().map(core_bar) {
                let _ = history.update(bar);
            }
        });
        self.replay_moved();
    }

    /// Tick during a replay: the trade goes into the history.
    pub(crate) fn replay_tick(&mut self, time_ms: i64, price: f64, size: f64) {
        let clock = Clock {
            zone: &self.zone,
            session_ms: self.session_ms,
        };
        let builder = CandleBuilder::new(self.base_period);
        self.replay
            .live(|history| builder.tick(history, time_ms, price, size, clock));
        self.replay_moved();
    }

    /// PrependBars during a replay: the older bars go in front of the history and of the
    /// bars shown.
    pub(crate) fn replay_prepended(&mut self, bars: Bars<'_>) {
        let added = bars.len();
        let ok = self
            .replay
            .live(|history| history.prepend(bars.iter().map(core_bar)).is_ok());
        if ok {
            self.replay.prepended(added);
        }
    }

    // --- pick mode ---

    /// A pointer event while the chart waits for a start bar: a primary press in a plot
    /// starts the replay at the bar under it. Returns whether it used the event.
    pub(crate) fn pick_pointer(&mut self, pointer: &Pointer) -> bool {
        if !cfg!(feature = "replay") || !self.picking {
            return false;
        }
        let (x, y) = (f64::from(pointer.x), f64::from(pointer.y));
        if !self.layout.in_plot(x, y) {
            return false;
        }
        if pointer.kind != PointerKind::Down {
            return pointer.kind == PointerKind::Move || pointer.kind == PointerKind::Up;
        }
        if pointer.buttons != 0 && pointer.buttons & PRIMARY_BUTTON == 0 {
            return false;
        }
        let Some(index) = self.time.nearest_index(x - self.layout.plot_left) else {
            return true;
        };
        let Some(time) = self.displayed().time(index) else {
            return true;
        };
        let sub = self.replay.sub_interval_ms();
        self.replay_start(time, sub);
        true
    }

    // --- events ---

    /// Sends a ReplayState when what it reports changed, and a NeedSubBars when the replay
    /// wants sub-bars.
    pub(crate) fn report_replay(&mut self) {
        let mut flags = 0;
        if self.picking {
            flags |= replay_flag::PICKING;
        }
        let report = if self.replaying {
            if self.replay.sub_interval_ms() > 0 {
                flags |= replay_flag::SUB_BARS;
            }
            let mode = match self.replay.mode() {
                Mode::Playing => ReplayMode::Playing,
                _ if self.replay.at_end() => ReplayMode::Ended,
                _ => ReplayMode::Paused,
            };
            let index = self.displayed().len().checked_sub(1);
            ReplayReport {
                mode,
                flags,
                cursor_ms: self.replay.cursor_ms().unwrap_or(0),
                speed: self.replay.speed(),
                index: index.map_or(NO_BAR, |i| i32::try_from(i).unwrap_or(i32::MAX)),
            }
        } else {
            ReplayReport {
                flags,
                speed: self.replay.speed(),
                ..ReplayReport::OFF
            }
        };
        if report != self.replay_report {
            self.replay_report = report;
            self.pending.replay_state(
                report.mode,
                report.flags,
                report.cursor_ms,
                report.speed,
                report.index,
            );
        }
        if let Some((from, to, interval)) = self.replay.take_request() {
            self.pending.need_sub_bars(from, to, interval);
        }
    }

    /// The bar under the crosshair, as a Crosshair reports it.
    pub(crate) fn hovered_bar(&self) -> CrosshairReport {
        let Some((x, y)) = self.crosshair() else {
            return NO_CROSSHAIR;
        };
        let Some(index) = self.time.nearest_index(x - self.layout.plot_left) else {
            return NO_CROSSHAIR;
        };
        let Some(time) = self.displayed().time(index) else {
            return NO_CROSSHAIR;
        };
        let pane = self.panes.get(self.pane_at(y)).map_or(NO_PANE, |p| p.id);
        (time, i32::try_from(index).unwrap_or(i32::MAX), pane)
    }

    /// Sends a Crosshair when the bar under the crosshair changed.
    pub(crate) fn report_crosshair(&mut self) {
        let report = self.hovered_bar();
        if report != self.crosshair_report {
            self.crosshair_report = report;
            self.pending.crosshair(report.0, report.1, report.2);
        }
    }

    /// Answers a QueryValues with a Values: the values of `source_id` at the bars from
    /// `from_index` on, cut to the bars shown. An unknown source answers with no plots.
    pub(crate) fn query_values(&mut self, request_id: u32, source_id: u32, from: i32, count: u32) {
        let len = self.displayed().len();
        let first = usize::try_from(from.max(0)).unwrap_or(0).min(len);
        let count = (count as usize).min(len - first);
        let first_i32 = i32::try_from(first).unwrap_or(i32::MAX);
        let count_u32 = count as u32;
        let Engine {
            pending,
            sources,
            base,
            resampled,
            derived,
            heikin,
            chart_type,
            ..
        } = self;
        if source_id == MAIN_SOURCE {
            let series = if *chart_type == nxt_protocol::ChartType::HeikinAshi {
                heikin.series()
            } else {
                crate::shown(base, resampled, derived)
            };
            let values = (0..5).flat_map(|plot| {
                (first..first + count).map(move |i| match series.bar(i) {
                    Some(bar) => [bar.open, bar.high, bar.low, bar.close, bar.volume][plot],
                    None => f64::NAN,
                })
            });
            pending.values(request_id, source_id, first_i32, 5, count_u32, values);
            return;
        }
        let Some(source) = sources.iter().find(|s| s.id == source_id) else {
            pending.values(request_id, source_id, first_i32, 0, 0, core::iter::empty());
            return;
        };
        let outputs = &source.outputs[..source.outputs.len().min(MAX_PLOTS)];
        let values = outputs.iter().flat_map(|output| {
            (first..first + count).map(move |bar| {
                // Value `i` is drawn at bar `i + offset`.
                let at = bar as i64 - i64::from(output.offset);
                usize::try_from(at)
                    .ok()
                    .and_then(|at| output.values.get(at).copied())
                    .unwrap_or(f64::NAN)
            })
        });
        pending.values(
            request_id,
            source_id,
            first_i32,
            outputs.len() as u32,
            count_u32,
            values,
        );
    }
}
