//! Sources: what is drawn besides the main series. Indicators the core computes with
//! `nxt-indicators`, sources whose values the host sends, and compare series.
//!
//! # Data
//!
//! Every source keeps one column of values per output, one value per bar of the displayed
//! series, `NaN` where there is none.
//!
//! - **Replaced data** (SetBars, SetInterval, a new time zone or session start, a
//!   PrependBars): indicators are computed again from the first bar, compare series are
//!   aligned again, and host values are cleared (or, for a PrependBars, moved with their
//!   bars).
//! - **A changed end** (UpdateBars, Tick): indicators take the old last bar again as a
//!   replacement, then every new bar; compare values are worked out for those bars; host
//!   values gain `NaN` for new bars. The cost does not depend on the number of bars.
//!
//! # Replay
//!
//! During a replay the displayed series is a prefix of the history, and the columns hold
//! values for those bars only. Each output also keeps `known`: the values of the bars
//! before the history's last one that are final (an indicator's), or that the host sent (a
//! host source's), or the aligned compare values. Each indicator keeps checkpoints of its
//! state every 256 bars. A jump back or forward restores the nearest checkpoint, copies the
//! known values up to it and computes at most 256 bars, so it does not depend on the
//! number of bars.
//!
//! # Plots
//!
//! A source's plots, as SetPlotStyle numbers them: its outputs, then one plot per band fill
//! and two per cloud fill, then its levels, then its optional outputs (see
//! [`nxt_indicators::When`]). An optional output is numbered last so that giving an
//! indicator one does not renumber plots a host already styles. While its parameter switches
//! it off, it is not drawn, not in the legend, not in the price range, and takes no place in
//! the palette.
//!
//! Each source takes the next palette places, one per output, in the order the sources were
//! added. When the last source is removed the count starts again at 0, so a chart cleared and
//! furnished again (a layout loaded) has the colors it had the first time.

use crate::panes::{Pane, AUTO_PANE_WEIGHT, LEFT, MAX_PANES, PANE_MARGIN, RIGHT};
use crate::text::LAYERS;
use crate::Engine;
use nxt_core::{align_compare, align_compare_one, ScaleMode, Series};
use nxt_indicators::{
    Fill, FillKind, Indicator, Info, Level, ParamError, Placement, PlotKind, Registry, UpdateKind,
};
use nxt_protocol::{Bars, CustomPlots, Dash, PlotStyle, Side, Values, DEFAULT_PANE};
use nxt_replay::Checkpoints;

/// Values a column can take before it reallocates, beyond the bars it holds.
const HEADROOM: usize = 1024;

/// Default line width of a plot, in CSS pixels.
pub const PLOT_WIDTH: f32 = 1.5;

/// Default line width of an indicator's fixed levels, in CSS pixels.
pub const LEVEL_WIDTH: f32 = 1.0;

/// How one plot is drawn: what SetPlotStyle sets. A color of `None` follows the palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Style {
    pub(crate) rgba: Option<u32>,
    pub(crate) width: f32,
    pub(crate) dash: Dash,
    pub(crate) hidden: bool,
}

impl Style {
    fn new(dash: Dash) -> Style {
        Style {
            rgba: None,
            width: PLOT_WIDTH,
            dash,
            hidden: false,
        }
    }
}

/// One output column.
#[derive(Debug, Clone)]
pub(crate) struct Output {
    pub(crate) kind: PlotKind,
    /// Value `i` is drawn at bar `i + offset`.
    pub(crate) offset: i32,
    pub(crate) values: Vec<f64>,
    /// In replay, the values known for bars beyond those shown (see "Replay" above).
    /// Empty otherwise.
    pub(crate) known: Vec<f64>,
    /// An optional output that its parameters switch off: drawn nowhere.
    pub(crate) off: bool,
}

impl Output {
    fn new(kind: PlotKind, offset: i32, values: Vec<f64>) -> Output {
        Output {
            kind,
            offset,
            values,
            known: Vec::new(),
            off: false,
        }
    }
}

/// What a source is.
pub(crate) enum Body {
    Indicator {
        kind: u32,
        info: &'static Info,
        indicator: Box<dyn Indicator>,
        /// Copies of the indicator every 256 bars, kept during a replay.
        checkpoints: Checkpoints<Box<dyn Indicator>>,
    },
    Custom,
    Compare {
        series: Box<Series>,
    },
}

impl std::fmt::Debug for Body {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Body::Indicator { kind, .. } => write!(f, "Indicator({kind})"),
            Body::Custom => write!(f, "Custom"),
            Body::Compare { series } => write!(f, "Compare({} bars)", series.len()),
        }
    }
}

/// One source.
#[derive(Debug)]
pub(crate) struct Source {
    pub(crate) id: u32,
    /// The id of the pane it is drawn in.
    pub(crate) pane: u32,
    pub(crate) side: usize,
    /// Its first plot color, counted in the palette's plot colors.
    pub(crate) seq: u32,
    /// How many outputs come before the fills in the plot numbering: all of them, except an
    /// indicator's optional outputs, which come after the levels.
    pub(crate) fixed: usize,
    /// What the legend writes before the values.
    pub(crate) title: String,
    pub(crate) body: Body,
    pub(crate) outputs: Vec<Output>,
    pub(crate) fills: &'static [Fill],
    pub(crate) levels: &'static [Level],
    /// One per plot.
    pub(crate) styles: Vec<Style>,
}

impl Source {
    /// The colors of output `k` by default: the palette's plot colors in turn.
    pub(crate) fn default_rgba(&self, plots: &[u32; 8], k: usize) -> u32 {
        plots[(self.seq as usize + k) % 8]
    }

    /// The plot number of output `k`.
    pub(crate) fn slot(&self, k: usize) -> usize {
        if k < self.fixed {
            k
        } else {
            self.level_slot(self.levels.len()) + (k - self.fixed)
        }
    }

    /// The style of output `k`.
    pub(crate) fn style(&self, k: usize) -> Style {
        self.styles[self.slot(k)]
    }

    /// The color of output `k`.
    pub(crate) fn output_rgba(&self, plots: &[u32; 8], k: usize) -> u32 {
        self.styles
            .get(self.slot(k))
            .and_then(|style| style.rgba)
            .unwrap_or_else(|| self.default_rgba(plots, k))
    }

    /// The first plot of the fills.
    pub(crate) fn fill_slot(&self, fill: usize) -> usize {
        self.fixed
            + self.fills[..fill.min(self.fills.len())]
                .iter()
                .map(|fill| fill_slots(fill.kind))
                .sum::<usize>()
    }

    /// The plot of level `k`.
    pub(crate) fn level_slot(&self, k: usize) -> usize {
        self.fill_slot(self.fills.len()) + k
    }

    /// The bar index the legend reads for the bar drawn at `position`, output `k`.
    pub(crate) fn value_at(&self, k: usize, position: usize) -> f64 {
        let Some(output) = self.outputs.get(k) else {
            return f64::NAN;
        };
        let index = position as i64 - i64::from(output.offset);
        usize::try_from(index)
            .ok()
            .and_then(|i| output.values.get(i))
            .copied()
            .unwrap_or(f64::NAN)
    }
}

fn fill_slots(kind: FillKind) -> usize {
    match kind {
        FillKind::Band => 1,
        FillKind::Cloud => 2,
    }
}

/// Number of plots of an indicator kind.
pub(crate) fn slot_count(info: &Info) -> usize {
    info.outputs.len()
        + info
            .fills
            .iter()
            .map(|fill| fill_slots(fill.kind))
            .sum::<usize>()
        + info.levels.len()
}

/// The legend title of an indicator: its name in capitals and its numeric parameters, except
/// those that only a switched-off optional output reads.
fn indicator_title(info: &Info, params: &[f64]) -> String {
    use core::fmt::Write;
    let mut title = info.name.to_ascii_uppercase();
    for (k, (spec, value)) in info.params.iter().zip(params).enumerate() {
        let unused = info
            .outputs
            .iter()
            .any(|o| !o.is_on(params) && o.when.is_some_and(|when| when.only.contains(&k)));
        if spec.choices.is_empty() && !unused {
            let _ = write!(title, " {value}");
        }
    }
    title
}

/// Marks the optional outputs that `params` switch off.
fn set_off(outputs: &mut [Output], info: &Info, params: &[f64]) {
    for (output, spec) in outputs.iter_mut().zip(info.outputs) {
        output.off = !spec.is_on(params);
    }
}

/// The plot kind of a custom plot.
fn custom_kind(kind: nxt_protocol::PlotKind) -> PlotKind {
    match kind {
        nxt_protocol::PlotKind::Line => PlotKind::Line,
        nxt_protocol::PlotKind::StepLine => PlotKind::StepLine,
        nxt_protocol::PlotKind::Histogram => PlotKind::Histogram,
        nxt_protocol::PlotKind::Columns => PlotKind::Columns,
        nxt_protocol::PlotKind::Dots => PlotKind::Dots,
        nxt_protocol::PlotKind::Level => PlotKind::Level,
        nxt_protocol::PlotKind::Hidden => PlotKind::Hidden,
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Right => RIGHT,
        Side::Left => LEFT,
    }
}

/// Fills `values` with `len` NaN values, keeping room for more.
fn reset_column(values: &mut Vec<f64>, len: usize) {
    values.clear();
    values.reserve(len + HEADROOM);
    values.resize(len, f64::NAN);
}

/// Values for the displayed bars a host column has none for: the known ones, `NaN` past
/// them.
fn fill_custom(output: &mut Output, len: usize) {
    while output.values.len() < len {
        let value = output
            .known
            .get(output.values.len())
            .copied()
            .unwrap_or(f64::NAN);
        push_value(&mut output.values, value);
    }
}

/// Adds one value, keeping room for more when the column is full.
#[inline]
fn push_value(values: &mut Vec<f64>, value: f64) {
    if values.len() == values.capacity() {
        values.reserve(HEADROOM);
    }
    values.push(value);
}

/// An indicator with its columns and checkpoints: what the functions that compute it
/// work on.
struct Run<'a> {
    indicator: &'a mut Box<dyn Indicator>,
    checkpoints: &'a mut Checkpoints<Box<dyn Indicator>>,
    outputs: &'a mut [Output],
    /// In replay: keep checkpoints and known values.
    replaying: bool,
}

impl Run<'_> {
    /// Feeds the bars of `series` after those the columns hold, as new bars.
    fn push_bars(&mut self, series: &Series) {
        let mut index = self.outputs.first().map_or(0, |output| output.values.len());
        while let Some(bar) = series.bar(index) {
            if self.replaying && self.checkpoints.wants(index) {
                // Every bar before this one is final.
                if let Some(copy) = self.indicator.snapshot() {
                    self.checkpoints.save(index, copy);
                }
            }
            let values = self.indicator.update(&bar, UpdateKind::New);
            for (k, output) in self.outputs.iter_mut().enumerate() {
                push_value(
                    &mut output.values,
                    values.get(k).copied().unwrap_or(f64::NAN),
                );
                if self.replaying && index > 0 && output.known.len() == index - 1 {
                    let last = output.values[index - 1];
                    output.known.push(last);
                }
            }
            index += 1;
        }
    }

    /// Computes the indicator again over every bar of `series`. In replay the checkpoints
    /// and known values go too: they were of other bars.
    fn replay(&mut self, series: &Series) {
        self.indicator.reset();
        if self.replaying {
            self.checkpoints.clear();
        }
        for output in self.outputs.iter_mut() {
            output.values.clear();
            output.values.reserve(series.len() + HEADROOM);
            if self.replaying {
                output.known.clear();
            }
        }
        self.push_bars(series);
    }

    /// Brings the indicator up to date with `series`, whose bars from `from` on are new or
    /// replaced. Computes everything again when that is not one replaced bar and new ones.
    fn follow(&mut self, series: &Series, from: usize) {
        let built = self.outputs.first().map_or(0, |output| output.values.len());
        let len = series.len();
        if built > len || from + 1 < built {
            self.replay(series);
            return;
        }
        let index = from.min(built);
        if index + 1 == built {
            if let Some(bar) = series.bar(index) {
                let values = self.indicator.update(&bar, UpdateKind::ReplaceLast);
                for (k, output) in self.outputs.iter_mut().enumerate() {
                    if let Some(slot) = output.values.get_mut(index) {
                        *slot = values.get(k).copied().unwrap_or(f64::NAN);
                    }
                }
            }
        }
        self.push_bars(series);
    }

    /// Brings the indicator to `series` after a jump: the bars before `from` are those it
    /// saw, the others changed. Restores the nearest checkpoint, takes the known values up
    /// to it and computes the bars from there.
    fn rewind(&mut self, series: &Series, from: usize) {
        let len = series.len();
        let built = self.outputs.first().map_or(0, |output| output.values.len());
        let known = self.outputs.first().map_or(0, |output| output.known.len());
        let keep = from.min(built);
        // The last bar shown may be in the making: a checkpoint is of final bars only.
        let limit = len.saturating_sub(1).min(keep.max(known));
        let (mut at, state) = self.checkpoints.nearest(limit);
        match state.and_then(|state| state.snapshot()) {
            Some(copy) => *self.indicator = copy,
            None => {
                at = 0;
                self.indicator.reset();
            }
        }
        for output in self.outputs.iter_mut() {
            output.values.truncate(at.min(keep));
            let have = output.values.len();
            if have < at {
                let known = output.known.get(have..at).unwrap_or(&[]);
                output.values.extend_from_slice(known);
            }
        }
        self.push_bars(series);
    }
}

/// The ids of the panes and sources a buffer will leave, worked out command by command
/// before any is applied. See "Checks against the data" in the protocol.
#[derive(Debug, Default)]
pub(crate) struct ChartCheck {
    /// `(pane id, auto)`.
    panes: Vec<(u32, bool)>,
    /// `(source id, pane id, what, plots)`.
    sources: Vec<(u32, u32, What, usize)>,
    /// Indicators refused with a SourceError earlier in the buffer.
    refused: Vec<u32>,
}

/// What a source is, for the checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Indicator,
    /// A custom source with this many plots.
    Custom(usize),
    Compare,
}

impl ChartCheck {
    pub(crate) fn of(engine: &Engine) -> ChartCheck {
        ChartCheck {
            panes: engine.panes.iter().map(|p| (p.id, p.auto)).collect(),
            sources: engine
                .sources
                .iter()
                .map(|s| {
                    let what = match &s.body {
                        Body::Indicator { .. } => What::Indicator,
                        Body::Custom => What::Custom(s.outputs.len()),
                        Body::Compare { .. } => What::Compare,
                    };
                    (s.id, s.pane, what, s.styles.len())
                })
                .collect(),
            refused: Vec::new(),
        }
    }

    fn has_pane(&self, id: u32) -> bool {
        self.panes.iter().any(|&(pane, _)| pane == id)
    }

    fn source(&self, id: u32) -> Option<&(u32, u32, What, usize)> {
        self.sources.iter().find(|s| s.0 == id)
    }

    fn refused(&self, id: u32) -> bool {
        self.refused.contains(&id)
    }

    /// The pane a new source goes to, or `None` when it cannot have one.
    fn place(&mut self, id: u32, pane_id: u32, overlay: bool) -> Option<u32> {
        if pane_id != DEFAULT_PANE {
            return self.has_pane(pane_id).then_some(pane_id);
        }
        if overlay {
            return Some(0);
        }
        if !self.has_pane(id) {
            if self.panes.len() >= MAX_PANES {
                return None;
            }
            self.panes.push((id, true));
        }
        Some(id)
    }

    fn remove_source(&mut self, id: u32) {
        let Some(at) = self.sources.iter().position(|s| s.0 == id) else {
            return;
        };
        let (_, pane, _, _) = self.sources.remove(at);
        let auto = self.panes.iter().any(|&(p, auto)| p == pane && auto);
        if auto && !self.sources.iter().any(|s| s.1 == pane) {
            self.panes.retain(|&(p, _)| p != pane);
        }
    }

    /// Whether one command fits. `registry` makes trial indicators for AddIndicator.
    pub(crate) fn command(
        &mut self,
        command: &nxt_protocol::Command<'_>,
        registry: &Registry,
    ) -> bool {
        use nxt_protocol::Command;
        match *command {
            Command::AddPane { pane_id, .. } => {
                if self.has_pane(pane_id) || self.panes.len() >= MAX_PANES {
                    return false;
                }
                self.panes.push((pane_id, false));
            }
            Command::RemovePane { pane_id } => {
                if !self.has_pane(pane_id) {
                    return false;
                }
                self.panes.retain(|&(p, _)| p != pane_id);
                self.sources.retain(|s| s.1 != pane_id);
            }
            Command::SetPaneWeights { weights } => {
                if !weights.iter().all(|(pane, _)| self.has_pane(pane)) {
                    return false;
                }
            }
            Command::SetScaleMode { pane_id, .. } | Command::SetPriceRange { pane_id, .. } => {
                if !self.has_pane(pane_id) {
                    return false;
                }
            }
            Command::AddIndicator {
                id,
                kind,
                pane_id,
                params,
                ..
            } => {
                if self.source(id).is_some() {
                    return false;
                }
                if pane_id != DEFAULT_PANE && !self.has_pane(pane_id) {
                    return false;
                }
                let made = registry.create(kind, &params.iter().collect::<Vec<_>>());
                let Ok(indicator) = made else {
                    self.refused.push(id);
                    return true;
                };
                let overlay = indicator.placement() == Placement::Overlay;
                let Some(pane) = self.place(id, pane_id, overlay) else {
                    return false;
                };
                let info = registry.find(kind).map(|entry| entry.info);
                let plots = info.map_or(0, slot_count);
                self.refused.retain(|&r| r != id);
                self.sources.push((id, pane, What::Indicator, plots));
            }
            Command::SetIndicatorParams { id, .. } => {
                if self.refused(id) {
                    return true;
                }
                if !matches!(self.source(id), Some((_, _, What::Indicator, _))) {
                    return false;
                }
            }
            Command::RemoveSource { id } => {
                if self.refused(id) {
                    return true;
                }
                if self.source(id).is_none() {
                    return false;
                }
                self.remove_source(id);
            }
            Command::SetPlotStyle { id, plot, .. } => {
                if self.refused(id) {
                    return true;
                }
                match self.source(id) {
                    Some(&(_, _, _, plots)) if (plot as usize) < plots => {}
                    _ => return false,
                }
            }
            Command::AddCustomSource {
                id, pane_id, plots, ..
            } => {
                if self.source(id).is_some() {
                    return false;
                }
                let Some(pane) = self.place(id, pane_id, false) else {
                    return false;
                };
                self.refused.retain(|&r| r != id);
                self.sources
                    .push((id, pane, What::Custom(plots.len()), plots.len()));
            }
            Command::SetPlotData { id, plot, .. } => {
                if self.refused(id) {
                    return true;
                }
                match self.source(id) {
                    Some(&(_, _, What::Custom(count), _)) if (plot as usize) < count => {}
                    _ => return false,
                }
            }
            Command::AddCompare { id, .. } => match self.source(id) {
                Some((_, _, What::Compare, _)) => {}
                Some(_) => return false,
                None => {
                    self.refused.retain(|&r| r != id);
                    self.sources.push((id, 0, What::Compare, 1));
                }
            },
            _ => {}
        }
        true
    }
}

/// Whether a command is about panes or sources, and so needs a [`ChartCheck`].
pub(crate) fn is_chart_command(command: &nxt_protocol::Command<'_>) -> bool {
    use nxt_protocol::Command;
    matches!(
        command,
        Command::AddPane { .. }
            | Command::RemovePane { .. }
            | Command::SetPaneWeights { .. }
            | Command::SetScaleMode { .. }
            | Command::SetPriceRange { .. }
            | Command::AddIndicator { .. }
            | Command::SetIndicatorParams { .. }
            | Command::RemoveSource { .. }
            | Command::SetPlotStyle { .. }
            | Command::AddCustomSource { .. }
            | Command::SetPlotData { .. }
            | Command::AddCompare { .. }
    )
}

impl Engine {
    /// Index of the source with this id.
    pub(crate) fn source_index(&self, id: u32) -> Option<usize> {
        self.sources.iter().position(|source| source.id == id)
    }

    /// The pane a new source goes to: `pane_id`, or the main pane for an overlay, or a pane
    /// of its own named after the source.
    fn place_source(&mut self, id: u32, pane_id: u32, overlay: bool) -> Option<u32> {
        if pane_id != DEFAULT_PANE {
            return self.pane_index(pane_id).map(|_| pane_id);
        }
        if overlay {
            return Some(0);
        }
        if self.pane_index(id).is_none() {
            if self.panes.len() >= MAX_PANES {
                return None;
            }
            self.panes.push(Pane::new(
                id,
                AUTO_PANE_WEIGHT,
                true,
                (PANE_MARGIN, PANE_MARGIN),
            ));
            self.layout_panes();
        }
        Some(id)
    }

    fn next_seq(&mut self, outputs: usize) -> u32 {
        let seq = self.plot_seq;
        self.plot_seq = self
            .plot_seq
            .wrapping_add(u32::try_from(outputs).unwrap_or(1));
        seq
    }

    fn source_error(&mut self, id: u32, error: &ParamError) {
        self.pending
            .source_error(id, error.code as u32, &error.message);
    }

    pub(crate) fn add_indicator(
        &mut self,
        id: u32,
        kind: u32,
        pane_id: u32,
        side: Side,
        params: Values<'_>,
    ) {
        if self.source_index(id).is_some() {
            return;
        }
        let params: Vec<f64> = params.iter().collect();
        let (mut indicator, info) = match self.registry.create(kind, &params) {
            Ok(indicator) => {
                let Some(info) = self.registry.find(kind).map(|entry| entry.info) else {
                    return;
                };
                (indicator, info)
            }
            Err(error) => {
                self.source_error(id, &error);
                return;
            }
        };
        let overlay = indicator.placement() == Placement::Overlay;
        let Some(pane) = self.place_source(id, pane_id, overlay) else {
            return;
        };
        let mut outputs: Vec<Output> = indicator
            .outputs()
            .iter()
            .enumerate()
            .map(|(k, spec)| Output::new(spec.plot, indicator.offset(k), Vec::new()))
            .collect();
        let full = nxt_indicators::check(info, &params).unwrap_or_else(|_| params.clone());
        set_off(&mut outputs, info, &full);
        let fixed = info.fixed_outputs();
        let mut checkpoints = Checkpoints::new();
        Run {
            indicator: &mut indicator,
            checkpoints: &mut checkpoints,
            outputs: &mut outputs,
            replaying: self.replaying,
        }
        .replay(shown(&self.base, &self.resampled, &self.derived));
        let fills = indicator.fills();
        let levels = indicator.levels();
        let output_style = |output: &Output| {
            Style::new(if output.kind == PlotKind::Level {
                Dash::Dashed
            } else {
                Dash::Solid
            })
        };
        let mut styles: Vec<Style> = outputs[..fixed].iter().map(output_style).collect();
        for fill in fills {
            for _ in 0..fill_slots(fill.kind) {
                styles.push(Style::new(Dash::Solid));
            }
        }
        styles.extend(levels.iter().map(|_| Style {
            width: LEVEL_WIDTH,
            ..Style::new(Dash::Dashed)
        }));
        styles.extend(outputs[fixed..].iter().map(output_style));
        let seq = self.next_seq(fixed);
        self.sources.push(Source {
            id,
            pane,
            side: side_index(side),
            seq,
            fixed,
            title: indicator_title(info, &full),
            body: Body::Indicator {
                kind,
                info,
                indicator,
                checkpoints,
            },
            outputs,
            fills,
            levels,
            styles,
        });
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn set_indicator_params(&mut self, id: u32, params: Values<'_>) {
        let Some(at) = self.source_index(id) else {
            return;
        };
        let Body::Indicator { kind, info, .. } = &self.sources[at].body else {
            return;
        };
        let (kind, info) = (*kind, *info);
        let params: Vec<f64> = params.iter().collect();
        match self.registry.create(kind, &params) {
            Ok(mut indicator) => {
                let series = shown(&self.base, &self.resampled, &self.derived);
                let source = &mut self.sources[at];
                for (k, output) in source.outputs.iter_mut().enumerate() {
                    output.offset = indicator.offset(k);
                }
                let mut checkpoints = Checkpoints::new();
                Run {
                    indicator: &mut indicator,
                    checkpoints: &mut checkpoints,
                    outputs: &mut source.outputs,
                    replaying: self.replaying,
                }
                .replay(series);
                let full = nxt_indicators::check(info, &params).unwrap_or(params);
                set_off(&mut source.outputs, info, &full);
                source.title = indicator_title(info, &full);
                source.body = Body::Indicator {
                    kind,
                    info,
                    indicator,
                    checkpoints,
                };
                self.dirty = [true; LAYERS];
            }
            Err(error) => self.source_error(id, &error),
        }
    }

    pub(crate) fn remove_source(&mut self, id: u32) {
        let Some(at) = self.source_index(id) else {
            return;
        };
        let source = self.sources.remove(at);
        self.palette_again();
        let compares = |sources: &[Source]| {
            sources
                .iter()
                .any(|s| matches!(s.body, Body::Compare { .. }))
        };
        if matches!(source.body, Body::Compare { .. }) && !compares(&self.sources) {
            // The main scale goes back to the mode it had before the first compare series,
            // unless a SetScaleMode chose one since.
            if let Some(mode) = self.before_compare.take() {
                let scale = &mut self.panes[0].scales[RIGHT];
                scale.mode = mode;
                scale.price.set_auto();
            }
        }
        let pane_id = source.pane;
        if let Some(pane) = self.pane_index(pane_id) {
            let empty = !self.sources.iter().any(|s| s.pane == pane_id);
            if self.panes[pane].auto && empty {
                self.panes.remove(pane);
                self.layout_panes();
            }
        }
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn set_plot_style(&mut self, id: u32, plot: u32, style: PlotStyle) {
        let Some(at) = self.source_index(id) else {
            return;
        };
        if let Some(slot) = self.sources[at].styles.get_mut(plot as usize) {
            *slot = Style {
                rgba: Some(style.rgba),
                width: style.width,
                dash: style.dash,
                hidden: style.hidden,
            };
            self.dirty = [true; LAYERS];
        }
    }

    pub(crate) fn add_custom_source(
        &mut self,
        id: u32,
        pane_id: u32,
        side: Side,
        plots: CustomPlots<'_>,
        name: &str,
    ) {
        if self.source_index(id).is_some() {
            return;
        }
        let Some(pane) = self.place_source(id, pane_id, false) else {
            return;
        };
        let len = self.displayed().len();
        let outputs = plots
            .iter()
            .map(|(kind, _)| {
                let mut values = Vec::new();
                reset_column(&mut values, len);
                Output::new(custom_kind(kind), 0, values)
            })
            .collect();
        let styles = plots
            .iter()
            .map(|(kind, rgba)| Style {
                rgba: Some(rgba),
                ..Style::new(if kind == nxt_protocol::PlotKind::Level {
                    Dash::Dashed
                } else {
                    Dash::Solid
                })
            })
            .collect();
        let seq = self.next_seq(plots.len());
        self.sources.push(Source {
            id,
            pane,
            side: side_index(side),
            seq,
            fixed: plots.len(),
            title: name.to_owned(),
            body: Body::Custom,
            outputs,
            fills: &[],
            levels: &[],
            styles,
        });
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn set_plot_data(&mut self, id: u32, plot: u32, start: i32, values: Values<'_>) {
        let Some(at) = self.source_index(id) else {
            return;
        };
        // In replay a host value may be for a bar not shown yet: up to the history's length.
        let limit = if self.replaying {
            self.replay.history().len()
        } else {
            0
        };
        let Some(output) = self.sources[at].outputs.get_mut(plot as usize) else {
            return;
        };
        let len = output.values.len() as i64;
        for (k, value) in values.iter().enumerate() {
            let index = i64::from(start) + k as i64;
            if (0..len).contains(&index) {
                output.values[index as usize] = value;
            }
            if index >= 0 && (index as usize) < limit {
                let index = index as usize;
                if output.known.len() <= index {
                    output.known.resize(index + 1, f64::NAN);
                }
                output.known[index] = value;
            }
        }
        self.dirty = [true; LAYERS];
    }

    pub(crate) fn add_compare(
        &mut self,
        id: u32,
        rgba: u32,
        interval_ms: i64,
        bars: Bars<'_>,
        name: &str,
    ) {
        let mut series = Series::new();
        let bars = bars.iter().map(|bar| nxt_core::Bar {
            time: bar.time_ms,
            open: bar.open,
            high: bar.high,
            low: bar.low,
            close: bar.close,
            volume: bar.volume,
        });
        // The decoder checked the bars as SetBars bars.
        if series.set_bars(bars, interval_ms, None).is_err() {
            return;
        }
        let mut values = Vec::new();
        self.align(&series, &mut values);
        let style = Style {
            rgba: Some(rgba),
            ..Style::new(Dash::Solid)
        };
        match self.source_index(id) {
            Some(at) => {
                let source = &mut self.sources[at];
                if !matches!(source.body, Body::Compare { .. }) {
                    return;
                }
                source.title = name.to_owned();
                source.body = Body::Compare {
                    series: Box::new(series),
                };
                source.outputs[0].values = values;
                source.styles[0] = style;
            }
            None => {
                let first = !self
                    .sources
                    .iter()
                    .any(|s| matches!(s.body, Body::Compare { .. }));
                let seq = self.next_seq(1);
                self.sources.push(Source {
                    id,
                    pane: 0,
                    side: RIGHT,
                    seq,
                    fixed: 1,
                    title: name.to_owned(),
                    body: Body::Compare {
                        series: Box::new(series),
                    },
                    outputs: vec![Output::new(PlotKind::Line, 0, values)],
                    fills: &[],
                    levels: &[],
                    styles: vec![style],
                });
                if first {
                    let scale = &mut self.panes[0].scales[RIGHT];
                    self.before_compare = Some(scale.mode);
                    scale.mode = ScaleMode::Percent;
                    scale.price.set_auto();
                }
            }
        }
        self.dirty = [true; LAYERS];
    }

    /// The bucket of displayed bar `index`: its start and the start of the next bucket.
    fn bucket(&self, index: usize) -> Option<(i64, i64)> {
        let time = self.displayed().time(index)?;
        Some(
            self.shown_period()
                .bucket(time, &self.zone, self.session_ms),
        )
    }

    /// `compare` aligned to every displayed bar.
    fn align(&self, compare: &Series, out: &mut Vec<f64>) {
        let len = self.displayed().len();
        let buckets = (0..len).filter_map(|index| self.bucket(index));
        out.clear();
        out.reserve(len + HEADROOM);
        align_compare(buckets, compare, out);
    }

    /// Every source after the displayed bars were replaced or renumbered.
    pub(crate) fn sources_replaced(&mut self) {
        if self.sources.is_empty() && self.chart_type != nxt_protocol::ChartType::HeikinAshi {
            return;
        }
        self.heikin_rebuild();
        let len = self.displayed().len();
        let mut sources = std::mem::take(&mut self.sources);
        for source in &mut sources {
            match &mut source.body {
                Body::Indicator {
                    indicator,
                    checkpoints,
                    ..
                } => Run {
                    indicator,
                    checkpoints,
                    outputs: &mut source.outputs,
                    replaying: self.replaying,
                }
                .replay(self.displayed()),
                Body::Custom => {
                    for output in &mut source.outputs {
                        reset_column(&mut output.values, len);
                        output.known.clear();
                    }
                }
                Body::Compare { series } => {
                    let mut values = std::mem::take(&mut source.outputs[0].values);
                    self.align(series, &mut values);
                    source.outputs[0].values = values;
                    source.outputs[0].known.clear();
                }
            }
        }
        self.sources = sources;
    }

    /// Every source after `added` displayed bars were put before the first one.
    pub(crate) fn sources_prepended(&mut self, added: usize) {
        let mut custom = Vec::new();
        for source in &mut self.sources {
            if matches!(source.body, Body::Custom) {
                for output in &mut source.outputs {
                    custom.push((
                        std::mem::take(&mut output.values),
                        std::mem::take(&mut output.known),
                    ));
                }
            }
        }
        self.sources_replaced();
        let mut moved = custom.into_iter();
        let len = self.displayed().len();
        for source in &mut self.sources {
            if matches!(source.body, Body::Custom) {
                for output in &mut source.outputs {
                    if let Some((mut values, mut known)) = moved.next() {
                        values.splice(0..0, std::iter::repeat_n(f64::NAN, added));
                        values.resize(len, f64::NAN);
                        output.values = values;
                        if !known.is_empty() {
                            known.splice(0..0, std::iter::repeat_n(f64::NAN, added));
                        }
                        output.known = known;
                    }
                }
            }
        }
    }

    /// Every source after the displayed bars from `from` on were replaced or added.
    pub(crate) fn sources_follow_end(&mut self, from: usize) {
        if self.chart_type == nxt_protocol::ChartType::HeikinAshi {
            let series = shown(&self.base, &self.resampled, &self.derived);
            self.heikin.follow_end(series, from);
        }
        if self.sources.is_empty() {
            return;
        }
        let len = self.displayed().len();
        let mut sources = std::mem::take(&mut self.sources);
        for source in &mut sources {
            match &mut source.body {
                Body::Indicator {
                    indicator,
                    checkpoints,
                    ..
                } => Run {
                    indicator,
                    checkpoints,
                    outputs: &mut source.outputs,
                    replaying: self.replaying,
                }
                .follow(self.displayed(), from),
                Body::Custom => {
                    for output in &mut source.outputs {
                        fill_custom(output, len);
                    }
                }
                Body::Compare { series } => self.fill_compare(series, &mut source.outputs[0]),
            }
        }
        self.sources = sources;
    }

    /// Aligned compare values for the displayed bars `output` has none for: known ones
    /// while there are, worked out otherwise. The compare bars do not change with live
    /// data, so the values of the bars already aligned stay right.
    fn fill_compare(&self, series: &Series, output: &mut Output) {
        let len = self.displayed().len();
        for index in output.values.len()..len {
            let value = match output.known.get(index) {
                Some(&value) => value,
                None => self.bucket(index).map_or(f64::NAN, |(start, end)| {
                    align_compare_one(start, end, series)
                }),
            };
            push_value(&mut output.values, value);
        }
    }

    /// Every source after a replay jump: the displayed bars from `from` on changed.
    pub(crate) fn sources_jumped(&mut self, from: usize) {
        let len = self.displayed().len();
        let mut sources = std::mem::take(&mut self.sources);
        for source in &mut sources {
            match &mut source.body {
                Body::Indicator {
                    indicator,
                    checkpoints,
                    ..
                } => Run {
                    indicator,
                    checkpoints,
                    outputs: &mut source.outputs,
                    replaying: self.replaying,
                }
                .rewind(self.displayed(), from),
                Body::Custom => {
                    for output in &mut source.outputs {
                        output.values.truncate(from.min(len));
                        fill_custom(output, len);
                    }
                }
                Body::Compare { series } => {
                    let output = &mut source.outputs[0];
                    output.values.truncate(from.min(len));
                    self.fill_compare(series, output);
                }
            }
        }
        self.sources = sources;
    }

    /// Every source as a replay starts, while the whole history is displayed: indicators
    /// are computed again, keeping checkpoints and known values; the columns of the other
    /// sources become their known values.
    pub(crate) fn sources_start_replay(&mut self) {
        let mut sources = std::mem::take(&mut self.sources);
        for source in &mut sources {
            match &mut source.body {
                Body::Indicator {
                    indicator,
                    checkpoints,
                    ..
                } => Run {
                    indicator,
                    checkpoints,
                    outputs: &mut source.outputs,
                    replaying: true,
                }
                .replay(self.displayed()),
                Body::Custom | Body::Compare { .. } => {
                    for output in &mut source.outputs {
                        output.known.clone_from(&output.values);
                    }
                }
            }
        }
        self.sources = sources;
    }

    /// Every source once a replay is over: the checkpoints and known values go.
    pub(crate) fn sources_end_replay(&mut self) {
        for source in &mut self.sources {
            if let Body::Indicator { checkpoints, .. } = &mut source.body {
                checkpoints.clear();
            }
            for output in &mut source.outputs {
                output.known = Vec::new();
            }
        }
    }

    /// Builds the Heikin Ashi bars again, when the chart shows them.
    pub(crate) fn heikin_rebuild(&mut self) {
        if self.chart_type == nxt_protocol::ChartType::HeikinAshi {
            let series = shown(&self.base, &self.resampled, &self.derived);
            self.heikin.rebuild(series);
        }
    }

    /// Removes a pane and every source in it.
    pub(crate) fn remove_pane(&mut self, id: u32) {
        if id == 0 {
            return;
        }
        let Some(at) = self.pane_index(id) else {
            return;
        };
        self.panes.remove(at);
        self.sources.retain(|source| source.pane != id);
        self.palette_again();
        self.layout_panes();
        self.dirty = [true; LAYERS];
    }

    /// With no source left, the palette starts again at its first plot color.
    fn palette_again(&mut self) {
        if self.sources.is_empty() {
            self.plot_seq = 0;
        }
    }
}

use crate::shown;
