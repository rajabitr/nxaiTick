//! The signal overlay: signals the application computed, drawn through a mapping table
//! the application supplies as data.
//!
//! A signal is points, optional entry, stop and target levels, a type, a label and a
//! direction. A mapping table says, for each type, which drawings its signals become. The
//! overlay keeps both, expands them into a [`DrawingSet`] whenever the table, the signals
//! or the interval of the displayed series change, and paints and hit-tests that set.
#![forbid(unsafe_code)]

use std::collections::HashMap;

use nxt_drawings::set::DrawingSet;
use nxt_drawings::style::Style;
use nxt_drawings::tools::{self, id};
use nxt_drawings::{Chart, Drawing, Measure};
use nxt_protocol::{
    Anchor, AnchorRef, Clamp, Command, Direction, DirectionFilter, DisplayList, EventList,
    OwnedValue, PropKey, RejectCode, Signal, SignalScope, Template, MAX_SIGNALS, NO_DRAWING,
    PRESET_LEVELS, SOURCE_ENTRY, SOURCE_STOP, SOURCE_TARGET, TEMPLATE_LABEL_TEXT,
};

/// Most signal types that have a mapping.
pub const MAX_TYPES: usize = 256;

/// Points a signal has, so a price source below this is a point.
const POINT_SOURCES: u32 = 16;

/// Properties the levels preset accepts.
const PRESET_PROPS: [PropKey; 6] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TargetColor,
    PropKey::StopColor,
];

/// Colors of a level line the template gave none for.
const STOP_LINE: u32 = 0xF236_45FF;
const TARGET_LINE: u32 = 0x0898_81FF;

/// One template, owned.
#[derive(Debug, Clone)]
struct Rule {
    tool: u32,
    flags: u32,
    direction: DirectionFilter,
    /// The pane of the template's drawings.
    pane: u32,
    anchors: Vec<AnchorRef>,
    properties: Vec<(PropKey, OwnedValue)>,
}

impl Rule {
    fn property(&self, key: PropKey) -> Option<&OwnedValue> {
        self.properties
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    }

    fn color(&self, key: PropKey) -> Option<u32> {
        match self.property(key) {
            Some(OwnedValue::Color(c)) => Some(*c),
            _ => None,
        }
    }

    fn number(&self, key: PropKey) -> Option<f64> {
        match self.property(key) {
            Some(OwnedValue::Number(n)) => Some(*n),
            _ => None,
        }
    }
}

/// One signal, owned.
#[derive(Debug, Clone)]
struct Held {
    id: u32,
    direction: Direction,
    kind: String,
    label: String,
    entry: Option<f64>,
    stop: Option<f64>,
    points: Vec<Anchor>,
    targets: Vec<f64>,
}

impl Held {
    fn new(signal: &Signal<'_>) -> Self {
        Self {
            id: signal.id,
            direction: signal.direction,
            kind: signal.kind.to_owned(),
            label: signal.label.to_owned(),
            entry: signal.entry,
            stop: signal.stop,
            points: signal.points().collect(),
            targets: signal.targets().collect(),
        }
    }

    /// The time of an anchor reference: its point's time moved by whole intervals.
    fn time(&self, r: &AnchorRef, interval_ms: i64) -> Option<i64> {
        let point = self.points.get(r.time_point as usize)?;
        Some(
            point
                .time_ms
                .saturating_add(i64::from(r.offset).saturating_mul(interval_ms)),
        )
    }

    /// The price of an anchor reference: a point's or a level's.
    fn price(&self, r: &AnchorRef) -> Option<f64> {
        let source = r.price_source;
        if source < POINT_SOURCES {
            self.points.get(source as usize).map(|p| p.price)
        } else if source == SOURCE_ENTRY {
            self.entry
        } else if source == SOURCE_STOP {
            self.stop
        } else if source >= SOURCE_TARGET {
            self.targets.get((source - SOURCE_TARGET) as usize).copied()
        } else {
            None
        }
    }

    fn anchor(&self, r: &AnchorRef, interval_ms: i64) -> Option<Anchor> {
        Some(Anchor {
            time_ms: self.time(r, interval_ms)?,
            price: self.price(r)?,
        })
    }
}

/// Checks one template of a SetSignalMap.
fn check(template: &Template<'_>) -> Result<(), RejectCode> {
    let count = template.anchors().len();
    if template.tool == PRESET_LEVELS {
        if count != 2 {
            return Err(RejectCode::AnchorCount);
        }
        if template
            .properties
            .iter()
            .any(|(key, _)| !PRESET_PROPS.contains(&key))
        {
            return Err(RejectCode::BadProperty);
        }
        return Ok(());
    }
    let tool = tools::find(template.tool).ok_or(RejectCode::UnknownTool)?;
    if !tool.count.accepts(count) {
        return Err(RejectCode::AnchorCount);
    }
    if template.properties.iter().any(|(key, _)| !tool.has(key))
        || (template.flags & TEMPLATE_LABEL_TEXT != 0 && !tool.has(PropKey::Text))
    {
        return Err(RejectCode::BadProperty);
    }
    Ok(())
}

/// The mapping table, the signals, and the drawings they expand into.
#[derive(Debug, Default)]
pub struct Overlay {
    maps: HashMap<String, Vec<Rule>>,
    signals: Vec<Held>,
    interval_ms: i64,
    set: DrawingSet,
    /// Signals whose first point is after this time are not drawn: replay shows nothing
    /// after its cursor.
    limit_ms: Option<i64>,
    /// How many signals the limit lets through.
    shown: usize,
}

impl Overlay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies SetSignalMap, SetSignals or ClearSignals. `interval_ms` is the interval of
    /// the displayed series. Returns whether the drawings changed. A command that is
    /// rejected changes nothing and emits one `DrawingRejected` with no drawing.
    pub fn command(
        &mut self,
        command: &Command<'_>,
        interval_ms: i64,
        events: &mut EventList,
    ) -> bool {
        self.interval_ms = interval_ms;
        let result = match command {
            Command::SetSignalMap { kind, templates } => {
                self.set_map(kind, templates.iter().collect())
            }
            Command::SetSignals { merge, signals } => self.set_signals(*merge, signals.iter()),
            Command::ClearSignals { scope } => Ok(self.clear(*scope)),
            _ => Ok(false),
        };
        match result {
            Ok(true) => {
                self.expand();
                true
            }
            Ok(false) => false,
            Err(code) => {
                events.drawing_rejected(NO_DRAWING, code);
                false
            }
        }
    }

    /// The displayed series' interval changed: the anchors moved by whole intervals move.
    /// Returns whether the drawings changed.
    pub fn set_interval(&mut self, interval_ms: i64) -> bool {
        if interval_ms == self.interval_ms {
            return false;
        }
        self.interval_ms = interval_ms;
        let had = !self.set.is_empty();
        self.expand();
        had || !self.set.is_empty()
    }

    /// Hides the signals whose first point is after `limit_ms`, or shows every signal for
    /// `None`. Replay sets it to the time of its last visible bar. Returns whether the
    /// drawings changed; nothing is rebuilt, or allocated, while the same signals stay shown.
    pub fn set_limit(&mut self, limit_ms: Option<i64>) -> bool {
        if limit_ms == self.limit_ms {
            return false;
        }
        self.limit_ms = limit_ms;
        let shown = self.signals.iter().filter(|s| self.within(s)).count();
        if shown == self.shown {
            return false;
        }
        self.expand();
        true
    }

    /// Whether `signal` is within the limit.
    fn within(&self, signal: &Held) -> bool {
        let first = signal.points.iter().map(|p| p.time_ms).min();
        match (self.limit_ms, first) {
            (Some(limit), Some(first)) => first <= limit,
            _ => true,
        }
    }

    /// Paints the signals' drawings.
    pub fn paint(&mut self, chart: &dyn Chart, measure: &mut dyn Measure, list: &mut DisplayList) {
        self.set.paint(chart, measure, list);
    }

    /// The id of the signal whose drawing is at `p`, if any.
    pub fn hit(
        &mut self,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        p: [f32; 2],
    ) -> Option<u32> {
        self.set.hit(chart, measure, p)
    }

    /// Whether there are drawings to paint.
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// The drawings the signals expanded into, with the id of each one's signal.
    pub fn drawings(&self) -> impl Iterator<Item = (u32, &Drawing)> {
        self.set.iter()
    }

    /// How many signals are held.
    pub fn signal_count(&self) -> usize {
        self.signals.len()
    }

    fn set_map(&mut self, kind: &str, templates: Vec<Template<'_>>) -> Result<bool, RejectCode> {
        for template in &templates {
            check(template)?;
        }
        if templates.is_empty() {
            return Ok(self.maps.remove(kind).is_some());
        }
        if !self.maps.contains_key(kind) && self.maps.len() >= MAX_TYPES {
            return Err(RejectCode::TooMany);
        }
        let rules = templates
            .iter()
            .map(|t| Rule {
                tool: t.tool,
                flags: t.flags,
                direction: t.direction,
                pane: t.pane,
                anchors: t.anchors().collect(),
                properties: t
                    .properties
                    .iter()
                    .map(|(key, value)| (key, OwnedValue::from(value)))
                    .collect(),
            })
            .collect();
        self.maps.insert(kind.to_owned(), rules);
        Ok(true)
    }

    fn set_signals<'a>(
        &mut self,
        merge: bool,
        incoming: impl Iterator<Item = Signal<'a>>,
    ) -> Result<bool, RejectCode> {
        let mut next: Vec<Held> = if merge {
            self.signals.clone()
        } else {
            Vec::new()
        };
        let mut index: HashMap<u32, usize> =
            next.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
        for signal in incoming {
            let held = Held::new(&signal);
            match index.get(&held.id) {
                Some(&at) => next[at] = held,
                None => {
                    index.insert(held.id, next.len());
                    next.push(held);
                }
            }
        }
        if next.len() > MAX_SIGNALS as usize {
            return Err(RejectCode::TooMany);
        }
        let changed = !next.is_empty() || !self.signals.is_empty();
        self.signals = next;
        Ok(changed)
    }

    fn clear(&mut self, scope: SignalScope<'_>) -> bool {
        let before = self.signals.len();
        match scope {
            SignalScope::All => self.signals.clear(),
            SignalScope::Id(id) => self.signals.retain(|s| s.id != id),
            SignalScope::Kind(kind) => self.signals.retain(|s| s.kind != kind),
        }
        self.signals.len() != before
    }

    /// Rebuilds the drawings of every signal.
    fn expand(&mut self) {
        self.set.clear();
        let interval = self.interval_ms;
        self.shown = 0;
        for signal in &self.signals {
            if !self.within(signal) {
                continue;
            }
            self.shown += 1;
            let Some(rules) = self.maps.get(&signal.kind) else {
                continue;
            };
            for rule in rules {
                let matches = match rule.direction {
                    DirectionFilter::Any => true,
                    DirectionFilter::Long => signal.direction == Direction::Long,
                    DirectionFilter::Short => signal.direction == Direction::Short,
                };
                if matches {
                    if rule.tool == PRESET_LEVELS {
                        levels(&mut self.set, signal, rule, interval);
                    } else {
                        tool_drawing(&mut self.set, signal, rule, interval);
                    }
                }
            }
        }
    }
}

fn drawing(set: &DrawingSet, pane: u32, tool: u32, anchors: Vec<Anchor>, style: Style) -> Drawing {
    let at = set.len();
    Drawing {
        id: at as u32,
        tool,
        pane,
        locked: false,
        hidden: false,
        unselectable: false,
        no_export: false,
        no_undo: false,
        z: 0,
        seq: at as u64,
        anchors,
        style,
        extra: Vec::new(),
    }
}

/// One drawing of a tool template: the tool's defaults, then the template's properties.
fn tool_drawing(set: &mut DrawingSet, signal: &Held, rule: &Rule, interval: i64) {
    let Some(tool) = tools::find(rule.tool) else {
        return;
    };
    let anchors: Option<Vec<Anchor>> = rule
        .anchors
        .iter()
        .map(|r| signal.anchor(r, interval))
        .collect();
    let Some(anchors) = anchors else {
        return;
    };
    let mut style = tool.style();
    for (key, value) in &rule.properties {
        style.set_owned(*key, value);
    }
    if tool.text_follows_line() && rule.property(PropKey::TextColor).is_none() {
        if let Some(c) = rule.color(PropKey::LineColor) {
            style.text_color = c;
        }
    }
    if rule.flags & TEMPLATE_LABEL_TEXT != 0 {
        style.text.clone_from(&signal.label);
    }
    let d = drawing(set, rule.pane, tool.id, anchors, style);
    set.push(signal.id, d);
}

/// The levels preset: a position box and a labeled line for each level.
fn levels(set: &mut DrawingSet, signal: &Held, rule: &Rule, interval: i64) {
    let (Some(r0), Some(r1)) = (rule.anchors.first(), rule.anchors.get(1)) else {
        return;
    };
    let (Some(t0), Some(t1)) = (signal.time(r0, interval), signal.time(r1, interval)) else {
        return;
    };
    if let (Some(entry), Some(stop), Some(&target)) =
        (signal.entry, signal.stop, signal.targets.first())
    {
        let tool = match signal.direction {
            Direction::Long => Some(id::LONG_POSITION),
            Direction::Short => Some(id::SHORT_POSITION),
            Direction::None => None,
        };
        if let (Some(tool), true) = (tool, target != entry) {
            let mut style = tools::find(tool).map(|t| t.style()).unwrap_or_default();
            style.stop_ratio = ((entry - stop).abs() / (target - entry).abs()).clamped(0.01, 100.0);
            if let Some(c) = rule.color(PropKey::TargetColor) {
                style.target_color = c;
            }
            if let Some(c) = rule.color(PropKey::StopColor) {
                style.stop_color = c;
            }
            let anchors = vec![
                Anchor {
                    time_ms: t0,
                    price: entry,
                },
                Anchor {
                    time_ms: t1,
                    price: target,
                },
            ];
            let d = drawing(set, rule.pane, tool, anchors, style);
            set.push(signal.id, d);
        }
    }
    let line_color = rule.color(PropKey::LineColor);
    let stop_color = rule.color(PropKey::StopColor).unwrap_or(STOP_LINE);
    let target_color = rule.color(PropKey::TargetColor).unwrap_or(TARGET_LINE);
    let mut level = |price: f64, color: Option<u32>, name: String| {
        let anchors = |t: i64| Anchor { time_ms: t, price };
        let mut line = tools::find(id::TREND_LINE)
            .map(|t| t.style())
            .unwrap_or_default();
        if let Some(c) = color {
            line.line_color = c;
        }
        if let Some(w) = rule.number(PropKey::LineWidth) {
            line.line_width = w;
        }
        let d = drawing(
            set,
            rule.pane,
            id::TREND_LINE,
            vec![anchors(t0), anchors(t1)],
            line,
        );
        set.push(signal.id, d);
        let mut text = tools::find(id::TEXT).map(|t| t.style()).unwrap_or_default();
        if let Some(c) = rule.color(PropKey::TextColor) {
            text.text_color = c;
        }
        if let Some(n) = rule.number(PropKey::FontSize) {
            text.font_size = n;
        }
        text.text = name;
        let d = drawing(set, rule.pane, id::TEXT, vec![anchors(t1)], text);
        set.push(signal.id, d);
    };
    if let Some(entry) = signal.entry {
        level(entry, line_color, "Entry".to_owned());
    }
    if let Some(stop) = signal.stop {
        level(stop, Some(stop_color), "Stop".to_owned());
    }
    for (k, &target) in signal.targets.iter().enumerate() {
        level(target, Some(target_color), format!("TP{}", k + 1));
    }
}
