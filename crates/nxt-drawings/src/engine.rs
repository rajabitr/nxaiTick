//! The engine: the drawings of a chart, the commands that change them, pointer and key
//! input, selection, history, and painting to the display list.

use core::ops::Range;

use nxt_protocol::{
    drawing_flag, modifier, Anchor, Command, Cursor, Dash, DisplayList, EventList, Key, Magnet,
    OwnedValue, PointerKind, PointerType, PropKey, Properties, RejectCode, Reorder, TextStyle,
    Value, ALL_DRAWINGS, DEFAULT_PANE,
};

use crate::geom::{distance, shows, Geometry, Piece, Rect, Stroke, P};
use crate::history::{History, Op};
use crate::json;
use crate::model::{Chart, Drawing, Measure};
use crate::style::{with_wire, Style};
use crate::tools::{self, id, to_anchor, to_px, Build, Count, Shape, Tool};

/// Most drawings a chart holds.
pub const MAX_DRAWINGS: usize = 10_000;

/// First id the engine gives a drawing made with the pointer. A host that picks its own
/// ids keeps below it.
pub const FIRST_CORE_ID: u32 = 0x8000_0000;

/// Distance from a line, in CSS pixels, that still hits it with a mouse.
pub const MOUSE_REACH: f32 = 4.0;
/// The same for a finger.
pub const TOUCH_REACH: f32 = 10.0;
/// Radius of a handle as painted, and as hit with a mouse and a finger.
pub const HANDLE_RADIUS: f32 = 4.5;
pub const MOUSE_HANDLE_REACH: f32 = 7.0;
pub const TOUCH_HANDLE_REACH: f32 = 14.0;
/// A press that moves less than this is a click; more is a drag.
pub const DRAG_START: f32 = 4.0;
/// Weak magnet: snaps within this many CSS pixels of an open, high, low or close.
pub const MAGNET_REACH: f32 = 8.0;
/// A freehand stroke records a point after the pointer moves this far.
pub const STROKE_STEP: f32 = 2.0;

/// How the crosshair is painted while a cursor tool is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crosshair {
    /// Lines through the pointer (the `cursor` tool and every drawing tool).
    Lines,
    /// A dot at the pointer and no lines (`dot`).
    Dot,
    /// No crosshair (`arrow_cursor`).
    Hidden,
}

/// What the engine did with a pointer event.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reply {
    /// The engine used the event: the chart must not pan or zoom with it.
    pub consumed: bool,
    /// The cursor the engine wants; `None` leaves it to the chart.
    pub cursor: Option<Cursor>,
    /// The zoom tool finished: show the times between these two x.
    pub zoom: Option<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
enum Grab {
    Body,
    Handle(usize),
}

// A gesture holds whole drawings; there is one gesture, so its size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
enum Gesture {
    Idle,
    /// A drawing being placed. The last anchor follows the pointer until it is placed;
    /// `placed` anchors are fixed.
    Creating {
        d: Drawing,
        placed: usize,
        /// Where the button went down, while it is down.
        down: Option<P>,
    },
    /// A press on a drawing; it moves once the pointer goes far enough.
    Pressing {
        before: Drawing,
        grab: Grab,
        start: P,
        /// The pointer has moved past [`DRAG_START`]: the drawing follows it.
        moving: bool,
        d: Drawing,
    },
    Zooming {
        start: P,
        now: P,
    },
}

/// Where a drawing's pieces are in the hit-test geometry.
#[derive(Debug, Clone)]
struct Span {
    id: u32,
    pane: u32,
    pieces: Range<usize>,
    bounds: Rect,
}

/// Which layers need painting again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dirty {
    pub drawings: bool,
    pub overlay: bool,
}

/// Every drawing of a chart and what is being done to them.
#[derive(Debug)]
pub struct Engine {
    /// In paint order: by `z`, then by `seq`.
    drawings: Vec<Drawing>,
    /// Raw saved text of drawings of tools this version does not know.
    unknown: Vec<String>,
    history: History,
    selected: u32,
    tool: u32,
    stays: bool,
    magnet: Magnet,
    modifiers: u32,
    defaults: Vec<(u32, Vec<(PropKey, OwnedValue)>)>,
    next_id: u32,
    next_seq: u64,
    gesture: Gesture,
    touch: bool,
    hover: Option<Cursor>,
    /// Geometry of every drawing on the drawings layer, kept for hit-tests.
    cache: Geometry,
    spans: Vec<Span>,
    cache_valid: bool,
    /// Geometry of what the overlay shows.
    overlay: Geometry,
    handles: Vec<P>,
    px: Vec<P>,
    scratch: String,
    dirty: Dirty,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// Rejection of a command: the drawing it named and why.
type Rejected = (u32, RejectCode);

impl Engine {
    pub fn new() -> Self {
        Self {
            drawings: Vec::new(),
            unknown: Vec::new(),
            history: History::default(),
            selected: 0,
            tool: id::CURSOR,
            stays: false,
            magnet: Magnet::Off,
            modifiers: 0,
            defaults: Vec::new(),
            next_id: FIRST_CORE_ID,
            next_seq: 0,
            gesture: Gesture::Idle,
            touch: false,
            hover: None,
            cache: Geometry::new(),
            spans: Vec::new(),
            cache_valid: false,
            overlay: Geometry::new(),
            handles: Vec::new(),
            px: Vec::new(),
            scratch: String::new(),
            dirty: Dirty::default(),
        }
    }

    // --- reading ---

    /// The drawings, in paint order.
    pub fn drawings(&self) -> &[Drawing] {
        &self.drawings
    }

    pub fn get(&self, id: u32) -> Option<&Drawing> {
        self.drawings.iter().find(|d| d.id == id)
    }

    /// The selected drawing's id, or 0.
    pub fn selected(&self) -> u32 {
        self.selected
    }

    /// The chosen tool.
    pub fn tool(&self) -> u32 {
        self.tool
    }

    pub fn magnet(&self) -> Magnet {
        self.magnet
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Whether a drawing is being placed or dragged: the overlay shows it, the drawings
    /// layer does not.
    pub fn busy(&self) -> bool {
        self.active().is_some()
    }

    pub fn crosshair(&self) -> Crosshair {
        match self.tool {
            id::DOT => Crosshair::Dot,
            id::ARROW_CURSOR => Crosshair::Hidden,
            _ => Crosshair::Lines,
        }
    }

    /// Which layers changed since the last call.
    pub fn take_dirty(&mut self) -> Dirty {
        core::mem::take(&mut self.dirty)
    }

    /// The view changed: hit-tests must build the geometry again.
    pub fn invalidate(&mut self) {
        self.cache_valid = false;
    }

    /// The topmost visible drawing within reach of `p`, as a click would find it.
    pub fn hit_test(&mut self, chart: &dyn Chart, measure: &mut dyn Measure, p: P) -> Option<u32> {
        self.hit(chart, measure, p)
    }

    /// The handles of drawing `id`, in pixels.
    pub fn handles(&mut self, chart: &dyn Chart, id: u32) -> Vec<P> {
        let mut out = Vec::new();
        if let Some(d) = self.drawings.iter().find(|d| d.id == id) {
            handles_of(chart, d, &mut self.px, &mut out);
        }
        out
    }

    /// The geometry built for drawing `id` by the last paint or hit-test: the geometry
    /// and the range of its pieces.
    pub fn geometry(&self, id: u32) -> Option<(&Geometry, Range<usize>)> {
        let span = self.spans.iter().find(|span| span.id == id)?;
        Some((&self.cache, span.pieces.clone()))
    }

    /// The whole document.
    pub fn export(&self) -> String {
        let mut out = String::new();
        json::write_document(&mut out, &self.drawings, &self.unknown);
        out
    }

    // --- commands ---

    /// Applies one drawing command. Returns false for a command that is not a drawing
    /// command.
    pub fn command(
        &mut self,
        command: &Command<'_>,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> bool {
        let result = match command {
            Command::SetTool { tool, stays } => self.set_tool(*tool, *stays, events),
            Command::AddDrawing {
                header,
                anchors,
                properties,
            } => {
                let anchors: Vec<Anchor> = anchors.iter().collect();
                self.add(header, anchors, properties, chart, events)
            }
            Command::UpdateDrawing {
                id,
                pane,
                anchors,
                properties,
            } => {
                let anchors: Vec<Anchor> = anchors.iter().collect();
                self.update(*id, *pane, anchors, properties, chart, events)
            }
            Command::RemoveDrawing { id } => self.remove(*id, events),
            Command::SetDrawingFlags { id, mask, values } => {
                self.set_flags(*id, *mask, *values, events)
            }
            Command::ReorderDrawing { id, op } => self.reorder(*id, *op, events),
            Command::Key { key, modifiers } => {
                self.key(*key, *modifiers, chart, events);
                Ok(())
            }
            Command::SetMagnet { mode } => {
                self.magnet = *mode;
                Ok(())
            }
            Command::Undo => {
                self.undo(events);
                Ok(())
            }
            Command::Redo => {
                self.redo(events);
                Ok(())
            }
            Command::ImportDrawings { replace, json } => self.import(json, *replace, chart, events),
            Command::ExportDrawings { request_id } => {
                let text = self.export();
                events.exported(*request_id, &text);
                Ok(())
            }
            Command::SetToolDefaults { tool, properties } => self.set_defaults(*tool, properties),
            _ => return false,
        };
        if let Err((id, code)) = result {
            events.drawing_rejected(id, code);
        }
        true
    }

    fn set_tool(&mut self, tool: u32, stays: bool, events: &mut EventList) -> Result<(), Rejected> {
        if tools::name(tool).is_none() {
            return Err((0, RejectCode::UnknownTool));
        }
        self.cancel_gesture();
        self.tool = tool;
        self.stays = stays;
        events.tool_changed(tool, stays);
        self.dirty.overlay = true;
        Ok(())
    }

    /// The style a new drawing of `tool` starts with: the tool's defaults and the host's.
    fn new_style(&self, tool: &Tool) -> Style {
        let mut style = tool.style();
        if let Some((_, values)) = self.defaults.iter().find(|(t, _)| *t == tool.id) {
            for (key, value) in values {
                style.set_owned(*key, value);
            }
        }
        style
    }

    fn check_properties(tool: &Tool, properties: &Properties<'_>) -> Result<(), RejectCode> {
        if properties.iter().all(|(key, _)| tool.has(key)) {
            Ok(())
        } else {
            Err(RejectCode::BadProperty)
        }
    }

    fn add(
        &mut self,
        header: &nxt_protocol::DrawingHeader,
        anchors: Vec<Anchor>,
        properties: &Properties<'_>,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> Result<(), Rejected> {
        let reject = |code| (header.id, code);
        if self.get(header.id).is_some() {
            return Err(reject(RejectCode::IdInUse));
        }
        let tool = tools::find(header.tool).ok_or(reject(RejectCode::UnknownTool))?;
        if chart.plot(header.pane).is_none() {
            return Err(reject(RejectCode::UnknownPane));
        }
        if !tool.count.accepts(anchors.len()) {
            return Err(reject(RejectCode::AnchorCount));
        }
        Self::check_properties(tool, properties).map_err(reject)?;
        if self.drawings.len() >= MAX_DRAWINGS {
            return Err(reject(RejectCode::TooMany));
        }
        let mut style = self.new_style(tool);
        for (key, value) in properties.iter() {
            style.set(key, &value);
        }
        // The text of a line or a box is the color of its line unless it has a color.
        if tool.text_follows_line() && properties.get(PropKey::TextColor).is_none() {
            if let Some(Value::Color(c)) = properties.get(PropKey::LineColor) {
                style.text_color = c;
            }
        }
        let d = Drawing {
            id: header.id,
            tool: tool.id,
            pane: header.pane,
            locked: header.flags & drawing_flag::LOCKED != 0,
            hidden: header.flags & drawing_flag::HIDDEN != 0,
            unselectable: header.flags & drawing_flag::UNSELECTABLE != 0,
            no_export: header.flags & drawing_flag::NO_EXPORT != 0,
            no_undo: header.flags & drawing_flag::NO_UNDO != 0,
            z: header.z,
            seq: self.seq(),
            anchors,
            style,
            extra: Vec::new(),
        };
        self.apply(Op::Create(d.clone()), events);
        self.step(Op::Create(d));
        if header.flags & drawing_flag::SELECTED != 0 {
            self.select(header.id, events);
        }
        Ok(())
    }

    fn update(
        &mut self,
        id: u32,
        pane: u32,
        anchors: Vec<Anchor>,
        properties: &Properties<'_>,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> Result<(), Rejected> {
        let before = self
            .get(id)
            .ok_or((id, RejectCode::UnknownDrawing))?
            .clone();
        let tool = tools::find(before.tool).ok_or((id, RejectCode::UnknownTool))?;
        if pane != DEFAULT_PANE && chart.plot(pane).is_none() {
            return Err((id, RejectCode::UnknownPane));
        }
        if !anchors.is_empty() && !tool.count.accepts(anchors.len()) {
            return Err((id, RejectCode::AnchorCount));
        }
        Self::check_properties(tool, properties).map_err(|code| (id, code))?;
        let mut after = before.clone();
        if pane != DEFAULT_PANE {
            after.pane = pane;
        }
        if !anchors.is_empty() {
            after.anchors = anchors;
        }
        for (key, value) in properties.iter() {
            after.style.set(key, &value);
        }
        self.change(before, after, events);
        Ok(())
    }

    /// Replaces a drawing with `after` as one step of history.
    fn change(&mut self, before: Drawing, after: Drawing, events: &mut EventList) {
        if before == after {
            return;
        }
        let op = Op::Change { before, after };
        self.apply(op.clone(), events);
        self.step(op);
    }

    fn remove(&mut self, id: u32, events: &mut EventList) -> Result<(), Rejected> {
        let op = if id == ALL_DRAWINGS {
            Op::Batch(
                self.drawings
                    .iter()
                    .rev()
                    .cloned()
                    .map(Op::Remove)
                    .collect(),
            )
        } else {
            Op::Remove(
                self.get(id)
                    .ok_or((id, RejectCode::UnknownDrawing))?
                    .clone(),
            )
        };
        self.apply(op.clone(), events);
        self.step(op);
        Ok(())
    }

    fn set_flags(
        &mut self,
        id: u32,
        mask: u32,
        values: u32,
        events: &mut EventList,
    ) -> Result<(), Rejected> {
        let targets: Vec<Drawing> = if id == ALL_DRAWINGS {
            self.drawings.clone()
        } else {
            vec![self
                .get(id)
                .ok_or((id, RejectCode::UnknownDrawing))?
                .clone()]
        };
        let mut ops = Vec::new();
        for before in targets {
            let mut after = before.clone();
            if mask & drawing_flag::LOCKED != 0 {
                after.locked = values & drawing_flag::LOCKED != 0;
            }
            if mask & drawing_flag::HIDDEN != 0 {
                after.hidden = values & drawing_flag::HIDDEN != 0;
            }
            if mask & drawing_flag::UNSELECTABLE != 0 {
                after.unselectable = values & drawing_flag::UNSELECTABLE != 0;
            }
            if mask & drawing_flag::NO_EXPORT != 0 {
                after.no_export = values & drawing_flag::NO_EXPORT != 0;
            }
            if mask & drawing_flag::NO_UNDO != 0 {
                after.no_undo = values & drawing_flag::NO_UNDO != 0;
            }
            if after != before {
                ops.push(Op::Change { before, after });
            }
        }
        let op = Op::Batch(ops);
        self.apply(op.clone(), events);
        self.step(op);
        if mask & drawing_flag::SELECTED != 0 && id != ALL_DRAWINGS {
            if values & drawing_flag::SELECTED != 0 {
                self.select(id, events);
            } else if self.selected == id {
                self.select(0, events);
            }
        }
        Ok(())
    }

    fn reorder(&mut self, id: u32, op: Reorder, events: &mut EventList) -> Result<(), Rejected> {
        let at = self
            .drawings
            .iter()
            .position(|d| d.id == id)
            .ok_or((id, RejectCode::UnknownDrawing))?;
        let before = self.drawings[at].clone();
        let ops = match op {
            Reorder::Front | Reorder::Back => {
                let mut after = before.clone();
                let z = if op == Reorder::Front {
                    self.drawings.iter().map(|d| d.z).max().unwrap_or(0)
                } else {
                    self.drawings.iter().map(|d| d.z).min().unwrap_or(0)
                };
                after.z = z;
                // Among drawings of that z, first or last.
                after.seq = if op == Reorder::Front {
                    self.seq()
                } else {
                    self.drawings
                        .iter()
                        .map(|d| d.seq)
                        .min()
                        .unwrap_or(0)
                        .wrapping_sub(1)
                };
                vec![Op::Change { before, after }]
            }
            Reorder::Forward | Reorder::Backward => {
                let other = if op == Reorder::Forward {
                    at + 1
                } else {
                    at.wrapping_sub(1)
                };
                match self.drawings.get(other) {
                    None => Vec::new(),
                    Some(o) => {
                        let mut mine = before.clone();
                        let mut theirs = o.clone();
                        core::mem::swap(&mut mine.z, &mut theirs.z);
                        core::mem::swap(&mut mine.seq, &mut theirs.seq);
                        vec![
                            Op::Change {
                                before: before.clone(),
                                after: mine,
                            },
                            Op::Change {
                                before: o.clone(),
                                after: theirs,
                            },
                        ]
                    }
                }
            }
        };
        let ops: Vec<Op> = ops
            .into_iter()
            .filter(|op| !matches!(op, Op::Change { before, after } if before == after))
            .collect();
        let op = Op::Batch(ops);
        self.apply(op.clone(), events);
        self.step(op);
        Ok(())
    }

    fn set_defaults(&mut self, tool: u32, properties: &Properties<'_>) -> Result<(), Rejected> {
        let spec = tools::find(tool).ok_or((0, RejectCode::UnknownTool))?;
        Self::check_properties(spec, properties).map_err(|code| (0, code))?;
        let entry = match self.defaults.iter().position(|(t, _)| *t == tool) {
            Some(at) => &mut self.defaults[at].1,
            None => {
                self.defaults.push((tool, Vec::new()));
                &mut self.defaults.last_mut().expect("just pushed").1
            }
        };
        for (key, value) in properties.iter() {
            let value = OwnedValue::from(value);
            match entry.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => entry.push((key, value)),
            }
        }
        Ok(())
    }

    fn import(
        &mut self,
        text: &str,
        replace: bool,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> Result<(), Rejected> {
        let doc = json::read_document(text).map_err(|_| (0, RejectCode::BadJson))?;
        // A drawing in a pane the chart does not have fails the document, as any drawing
        // the engine cannot make does: the host adds the panes first.
        if doc.drawings.iter().any(|d| chart.plot(d.pane).is_none()) {
            return Err((0, RejectCode::BadJson));
        }
        let kept = if replace { 0 } else { self.drawings.len() };
        if kept + doc.drawings.len() > MAX_DRAWINGS {
            return Err((0, RejectCode::TooMany));
        }
        let mut ops = Vec::new();
        if replace {
            ops.extend(self.drawings.iter().rev().cloned().map(Op::Remove));
            self.unknown.clear();
        }
        // Ids already in use, or used twice in the document, get new ones.
        let mut taken: Vec<u32> = if replace {
            Vec::new()
        } else {
            self.drawings.iter().map(|d| d.id).collect()
        };
        for mut d in doc.drawings {
            if taken.contains(&d.id) {
                d.id = self.fresh_id(&taken);
            }
            taken.push(d.id);
            d.seq = self.seq();
            ops.push(Op::Create(d));
        }
        self.unknown.extend(doc.unknown);
        let op = Op::Batch(ops);
        self.apply(op.clone(), events);
        self.step(op);
        Ok(())
    }

    /// Records `op` as a step of history, without what concerns a drawing that is not part
    /// of the history.
    fn step(&mut self, op: Op) {
        if let Some(op) = strip_no_undo(op) {
            self.history.push(op);
        }
    }

    /// Does `op` for undo or redo: nothing to a drawing that is not part of the history,
    /// and no second drawing with an id that is taken.
    fn replay(&mut self, op: Op, events: &mut EventList) {
        match op {
            Op::Create(d) => {
                if self.get(d.id).is_none() {
                    self.apply(Op::Create(d), events);
                }
            }
            Op::Remove(d) => {
                if self.get(d.id).is_some_and(|c| !c.no_undo) {
                    self.apply(Op::Remove(d), events);
                }
            }
            Op::Change { before, after } => {
                if self.get(after.id).is_none_or(|c| !c.no_undo) {
                    self.apply(Op::Change { before, after }, events);
                }
            }
            Op::Batch(ops) => {
                for op in ops {
                    self.replay(op, events);
                }
            }
        }
    }

    fn seq(&mut self) -> u64 {
        self.next_seq += 1;
        self.next_seq
    }

    /// An id no drawing has, nor any in `taken`.
    fn fresh_id(&mut self, taken: &[u32]) -> u32 {
        loop {
            let id = self.next_id;
            self.next_id = if self.next_id >= ALL_DRAWINGS - 1 {
                FIRST_CORE_ID
            } else {
                self.next_id + 1
            };
            if self.get(id).is_none() && !taken.contains(&id) {
                return id;
            }
        }
    }

    // --- operations ---

    fn insert(&mut self, d: Drawing) {
        let at = self
            .drawings
            .partition_point(|other| other.order() < d.order());
        self.drawings.insert(at, d);
    }

    fn take(&mut self, id: u32) -> Option<Drawing> {
        let at = self.drawings.iter().position(|d| d.id == id)?;
        Some(self.drawings.remove(at))
    }

    fn record(&self, d: &Drawing, changed: bool, events: &mut EventList) {
        let Some(tool) = tools::find(d.tool) else {
            return;
        };
        let properties = d.style.owned(tool.props);
        let header = d.header(d.id == self.selected);
        with_wire(&properties, |wire| {
            events.drawing(changed, &header, &d.anchors, wire);
        });
    }

    /// Does `op` to the drawings and reports it in `events`.
    fn apply(&mut self, op: Op, events: &mut EventList) {
        match op {
            Op::Create(d) => {
                self.record(&d, false, events);
                self.insert(d);
            }
            Op::Remove(d) => {
                if self.take(d.id).is_some() {
                    if self.selected == d.id {
                        self.selected = 0;
                        events.selection_changed(0);
                    }
                    events.drawing_removed(d.id);
                }
            }
            Op::Change { after, .. } => {
                self.take(after.id);
                self.record(&after, true, events);
                self.insert(after);
            }
            Op::Batch(ops) => {
                for op in ops {
                    self.apply(op, events);
                }
            }
        }
        self.cache_valid = false;
        self.dirty = Dirty {
            drawings: true,
            overlay: true,
        };
    }

    pub fn undo(&mut self, events: &mut EventList) {
        self.cancel_gesture();
        if let Some(op) = self.history.undo() {
            self.replay(op, events);
        }
    }

    pub fn redo(&mut self, events: &mut EventList) {
        self.cancel_gesture();
        if let Some(op) = self.history.redo() {
            self.replay(op, events);
        }
    }

    fn select(&mut self, id: u32, events: &mut EventList) {
        if self.selected != id {
            self.selected = id;
            events.selection_changed(id);
            self.dirty.overlay = true;
        }
    }

    /// Stops what the pointer was doing. A drawing being dragged goes back.
    fn cancel_gesture(&mut self) {
        if let Gesture::Pressing { moving: true, .. } = self.gesture {
            self.dirty.drawings = true;
        }
        if !matches!(self.gesture, Gesture::Idle) {
            self.dirty.overlay = true;
        }
        self.gesture = Gesture::Idle;
    }

    // --- keys ---

    /// A key. Clone copies the selected drawing one bar to the right of it, at the same
    /// prices (a drawing anchored to the screen at the same place), unlocked and selected.
    pub fn key(&mut self, key: Key, modifiers: u32, chart: &dyn Chart, events: &mut EventList) {
        self.modifiers = modifiers;
        match key {
            Key::None => {}
            Key::Delete => {
                if let Some(d) = self
                    .get(self.selected)
                    .filter(|d| !d.locked && !d.unselectable)
                    .cloned()
                {
                    self.cancel_gesture();
                    let op = Op::Remove(d);
                    self.apply(op.clone(), events);
                    self.step(op);
                }
            }
            Key::Escape => {
                if !matches!(self.gesture, Gesture::Idle) {
                    self.cancel_gesture();
                } else if self.tool != id::CURSOR {
                    self.tool = id::CURSOR;
                    self.stays = false;
                    events.tool_changed(id::CURSOR, false);
                    self.dirty.overlay = true;
                } else {
                    self.select(0, events);
                }
            }
            Key::Enter => {
                if let Gesture::Creating { d, placed, .. } = &self.gesture {
                    if let Some(tool) = tools::find(d.tool) {
                        if matches!(tool.count, Count::AtLeast(_)) {
                            let mut d = d.clone();
                            d.anchors.truncate(*placed);
                            self.gesture = Gesture::Idle;
                            self.finish(d, events);
                        }
                    }
                }
            }
            Key::Undo => self.undo(events),
            Key::Redo => self.redo(events),
            Key::Clone => {
                if let Some(mut d) = self.get(self.selected).filter(|d| !d.unselectable).cloned() {
                    if self.drawings.len() < MAX_DRAWINGS {
                        if !tools::find(d.tool).is_some_and(|tool| tool.screen) {
                            for anchor in &mut d.anchors {
                                anchor.time_ms = chart.bar_after(anchor.time_ms);
                            }
                        }
                        d.id = self.fresh_id(&[]);
                        d.seq = self.seq();
                        d.locked = false;
                        let id = d.id;
                        let op = Op::Create(d);
                        self.apply(op.clone(), events);
                        self.step(op);
                        self.select(id, events);
                    }
                }
            }
        }
    }

    // --- pointer ---

    fn active(&self) -> Option<&Drawing> {
        match &self.gesture {
            Gesture::Creating { d, .. } => Some(d),
            Gesture::Pressing {
                d, moving: true, ..
            } => Some(d),
            _ => None,
        }
    }

    fn reach(&self) -> (f32, f32) {
        if self.touch {
            (TOUCH_REACH, TOUCH_HANDLE_REACH)
        } else {
            (MOUSE_REACH, MOUSE_HANDLE_REACH)
        }
    }

    /// The topmost visible drawing under `p`, from the hit-test geometry.
    fn hit(&mut self, chart: &dyn Chart, measure: &mut dyn Measure, p: P) -> Option<u32> {
        if !self.cache_valid {
            self.build_cache(chart, measure);
        }
        let (reach, _) = self.reach();
        self.spans
            .iter()
            .rev()
            .find(|span| {
                span.bounds.near(p, reach)
                    && self.get(span.id).is_some_and(|d| !d.unselectable)
                    && self.cache.hit(span.pieces.clone(), p, reach)
            })
            .map(|span| span.id)
    }

    /// The handle of the selected drawing under `p`.
    fn hit_handle(&mut self, chart: &dyn Chart, p: P) -> Option<usize> {
        let (_, reach) = self.reach();
        let Self {
            drawings,
            selected,
            px,
            handles,
            ..
        } = self;
        let d = drawings
            .iter()
            .find(|d| d.id == *selected && !d.hidden && !d.unselectable)?;
        handles_of(chart, d, px, handles);
        handles
            .iter()
            .enumerate()
            .filter(|(_, h)| distance(**h, p) <= reach)
            .min_by(|(_, a), (_, b)| distance(**a, p).total_cmp(&distance(**b, p)))
            .map(|(i, _)| i)
    }

    /// The anchor for the pointer at `p` while placing or dragging anchor `index` of `d`:
    /// constrained to 45° steps with shift, snapped by the magnet.
    fn snap(&self, chart: &dyn Chart, d: &Drawing, index: usize, p: P) -> Anchor {
        let Some(tool) = tools::find(d.tool) else {
            return Anchor {
                time_ms: 0,
                price: 0.0,
            };
        };
        let plot = chart.plot(d.pane).unwrap_or_default();
        let mut p = p;
        if self.modifiers & modifier::SHIFT != 0 && tool.count == Count::Exactly(2) && !tool.screen
        {
            if let Some(other) = d.anchors.get(1 - index.min(1)) {
                let o = to_px(chart, d.pane, false, plot, *other);
                p = constrain(o, p);
            }
            return to_anchor(chart, d.pane, false, plot, p);
        }
        let anchor = to_anchor(chart, d.pane, tool.screen, plot, p);
        if tool.screen || self.magnet == Magnet::Off {
            return anchor;
        }
        let Some((time, ohlc)) = chart.bar_near(d.pane, p[0]) else {
            return anchor;
        };
        let nearest = ohlc
            .iter()
            .map(|price| (*price, (chart.y(d.pane, *price) - p[1]).abs()))
            .filter(|(_, dy)| dy.is_finite())
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match nearest {
            Some((price, dy)) if self.magnet == Magnet::Strong || dy <= MAGNET_REACH => Anchor {
                time_ms: time,
                price,
            },
            _ => anchor,
        }
    }

    /// Handles one pointer event.
    pub fn pointer(
        &mut self,
        pointer: &nxt_protocol::Pointer,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        events: &mut EventList,
    ) -> Reply {
        self.touch = pointer.pointer_type == PointerType::Touch;
        self.modifiers = pointer.modifiers;
        let p = [pointer.x, pointer.y];
        let drawing_tool = tools::find(self.tool);
        let reply = match (pointer.kind, drawing_tool) {
            (PointerKind::Leave, _) => {
                self.hover = None;
                Reply::default()
            }
            (PointerKind::Cancel, _) => {
                if !matches!(self.gesture, Gesture::Creating { .. }) {
                    self.cancel_gesture();
                }
                Reply::default()
            }
            (_, Some(tool)) => self.create_input(pointer.kind, tool, p, chart, events),
            (_, None) => match self.tool {
                id::ERASER => self.erase_input(pointer.kind, p, chart, measure, events),
                id::ZOOM => self.zoom_input(pointer.kind, p, chart, events),
                _ => self.edit_input(pointer.kind, p, chart, measure, events),
            },
        };
        Reply {
            cursor: reply.cursor.or(self.hover),
            ..reply
        }
    }

    fn create_input(
        &mut self,
        kind: PointerKind,
        tool: &'static Tool,
        p: P,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> Reply {
        let consumed = Reply {
            consumed: true,
            cursor: Some(Cursor::Crosshair),
            zoom: None,
        };
        let touch = self.touch;
        match kind {
            PointerKind::Down => {
                if matches!(self.gesture, Gesture::Idle) {
                    let Some(pane) = chart.pane_at(p) else {
                        return Reply::default();
                    };
                    let mut d = Drawing {
                        id: 0,
                        tool: tool.id,
                        pane,
                        locked: false,
                        hidden: false,
                        unselectable: false,
                        no_export: false,
                        no_undo: false,
                        z: 0,
                        seq: 0,
                        anchors: Vec::new(),
                        style: self.new_style(tool),
                        extra: Vec::new(),
                    };
                    let a = self.snap(chart, &d, 0, p);
                    d.anchors.push(a);
                    if touch && tool.count != Count::Stroke {
                        // A finger places on release: until then the anchor follows it.
                        self.gesture = Gesture::Creating {
                            d,
                            placed: 0,
                            down: Some(p),
                        };
                    } else if tool.count == Count::Exactly(1) {
                        self.finish(d, events);
                    } else {
                        if tool.count != Count::Stroke {
                            d.anchors.push(a);
                        }
                        self.gesture = Gesture::Creating {
                            d,
                            placed: 1,
                            down: Some(p),
                        };
                    }
                } else if let Gesture::Creating { down, .. } = &mut self.gesture {
                    *down = Some(p);
                    if !touch {
                        self.place(tool, p, chart, events);
                    }
                }
                self.dirty.overlay = true;
                consumed
            }
            PointerKind::Move => {
                let mut stroke_point = None;
                if let Gesture::Creating { d, placed, down } = &self.gesture {
                    if tool.count == Count::Stroke {
                        if down.is_some() {
                            let last = d.anchors.last().copied();
                            let plot = chart.plot(d.pane).unwrap_or_default();
                            let far = last.is_none_or(|a| {
                                distance(to_px(chart, d.pane, false, plot, a), p) >= STROKE_STEP
                            });
                            if far && d.anchors.len() < nxt_protocol::MAX_ANCHORS as usize {
                                stroke_point = Some(to_anchor(chart, d.pane, false, plot, p));
                            }
                        }
                    } else if *placed < d.anchors.len() || touch {
                        let index = d.anchors.len() - 1;
                        stroke_point = Some(self.snap(chart, d, index, p));
                    }
                }
                if let (Some(a), Gesture::Creating { d, .. }) = (stroke_point, &mut self.gesture) {
                    if tool.count == Count::Stroke {
                        d.anchors.push(a);
                    } else if let Some(last) = d.anchors.last_mut() {
                        *last = a;
                    }
                    self.dirty.overlay = true;
                }
                if matches!(self.gesture, Gesture::Creating { .. }) {
                    consumed
                } else {
                    Reply {
                        cursor: Some(Cursor::Crosshair),
                        ..Reply::default()
                    }
                }
            }
            PointerKind::Up => {
                let Gesture::Creating { d, down, .. } = &mut self.gesture else {
                    return Reply::default();
                };
                let start = down.take();
                if tool.count == Count::Stroke {
                    let d = d.clone();
                    self.gesture = Gesture::Idle;
                    self.finish(d, events);
                } else if touch {
                    // The finger's anchor is placed where it lifts.
                    self.place(tool, p, chart, events);
                } else if start.is_some_and(|s| distance(s, p) >= DRAG_START) {
                    // Pressed, dragged and released: the release places the next anchor.
                    self.place(tool, p, chart, events);
                }
                self.dirty.overlay = true;
                consumed
            }
            PointerKind::DoubleClick => {
                if let Gesture::Creating { d, placed, .. } = &self.gesture {
                    if matches!(tool.count, Count::AtLeast(_)) {
                        let mut d = d.clone();
                        d.anchors.truncate(*placed);
                        // The second click of the double click placed the same point again.
                        let n = d.anchors.len();
                        if n >= 2 && d.anchors[n - 1] == d.anchors[n - 2] {
                            d.anchors.pop();
                        }
                        self.gesture = Gesture::Idle;
                        self.finish(d, events);
                    }
                }
                consumed
            }
            _ => Reply::default(),
        }
    }

    /// Places the anchor that follows the pointer, and finishes the drawing when it has
    /// all of them.
    fn place(&mut self, tool: &'static Tool, p: P, chart: &dyn Chart, events: &mut EventList) {
        let Gesture::Creating { d, placed, .. } = &self.gesture else {
            return;
        };
        let index = (*placed).min(d.anchors.len().saturating_sub(1));
        let a = self.snap(chart, d, index, p);
        let Gesture::Creating { d, placed, .. } = &mut self.gesture else {
            return;
        };
        if let Some(slot) = d.anchors.get_mut(index) {
            *slot = a;
        }
        *placed += 1;
        let done = match tool.count {
            Count::Exactly(n) => *placed >= n,
            _ => false,
        };
        if done {
            let mut d = d.clone();
            d.anchors.truncate(*placed);
            self.gesture = Gesture::Idle;
            self.finish(d, events);
        } else if d.anchors.len() <= *placed && d.anchors.len() < nxt_protocol::MAX_ANCHORS as usize
        {
            d.anchors.push(a);
        }
    }

    /// Adds a drawing made with the pointer.
    fn finish(&mut self, mut d: Drawing, events: &mut EventList) {
        let Some(tool) = tools::find(d.tool) else {
            return;
        };
        if !tool.count.accepts(d.anchors.len()) || self.drawings.len() >= MAX_DRAWINGS {
            self.dirty.overlay = true;
            return;
        }
        d.id = self.fresh_id(&[]);
        d.z = self.drawings.iter().map(|d| d.z).max().unwrap_or(0);
        d.seq = self.seq();
        let id = d.id;
        let op = Op::Create(d);
        self.apply(op.clone(), events);
        self.step(op);
        self.select(id, events);
        if !self.stays {
            self.tool = id::CURSOR;
            events.tool_changed(id::CURSOR, false);
        }
    }

    fn erase_input(
        &mut self,
        kind: PointerKind,
        p: P,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        events: &mut EventList,
    ) -> Reply {
        let over = self.hit(chart, measure, p);
        self.hover = over.map(|_| Cursor::Pointer);
        match (kind, over) {
            (PointerKind::Down, Some(id)) => {
                if let Some(d) = self.get(id).filter(|d| !d.locked).cloned() {
                    let op = Op::Remove(d);
                    self.apply(op.clone(), events);
                    self.step(op);
                }
                Reply {
                    consumed: true,
                    ..Reply::default()
                }
            }
            _ => Reply::default(),
        }
    }

    fn zoom_input(
        &mut self,
        kind: PointerKind,
        p: P,
        chart: &dyn Chart,
        events: &mut EventList,
    ) -> Reply {
        let cursor = Some(Cursor::ZoomIn);
        match (kind, &mut self.gesture) {
            (PointerKind::Down, Gesture::Idle) => {
                if chart.pane_at(p).is_none() {
                    return Reply::default();
                }
                self.gesture = Gesture::Zooming { start: p, now: p };
                Reply {
                    consumed: true,
                    cursor,
                    zoom: None,
                }
            }
            (PointerKind::Move, Gesture::Zooming { now, .. }) => {
                *now = p;
                self.dirty.overlay = true;
                Reply {
                    consumed: true,
                    cursor,
                    zoom: None,
                }
            }
            (PointerKind::Up, Gesture::Zooming { start, .. }) => {
                let (x0, x1) = (start[0].min(p[0]), start[0].max(p[0]));
                self.gesture = Gesture::Idle;
                self.dirty.overlay = true;
                let zoom = (x1 - x0 >= DRAG_START).then_some((x0, x1));
                if zoom.is_some() && !self.stays {
                    self.tool = id::CURSOR;
                    events.tool_changed(id::CURSOR, false);
                }
                Reply {
                    consumed: true,
                    cursor,
                    zoom,
                }
            }
            _ => Reply {
                cursor,
                ..Reply::default()
            },
        }
    }

    fn edit_input(
        &mut self,
        kind: PointerKind,
        p: P,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        events: &mut EventList,
    ) -> Reply {
        let taken = Reply {
            consumed: true,
            ..Reply::default()
        };
        match kind {
            PointerKind::Down => {
                if !matches!(self.gesture, Gesture::Idle) {
                    return taken;
                }
                let locked = self.get(self.selected).is_some_and(|d| d.locked);
                if let Some(handle) = (!locked).then(|| self.hit_handle(chart, p)).flatten() {
                    let d = self.get(self.selected).cloned().expect("selected exists");
                    self.gesture = Gesture::Pressing {
                        before: d.clone(),
                        grab: Grab::Handle(handle),
                        start: p,
                        moving: false,
                        d,
                    };
                    return Reply {
                        consumed: true,
                        cursor: Some(Cursor::Grabbing),
                        zoom: None,
                    };
                }
                match self.hit(chart, measure, p) {
                    Some(id) => {
                        self.select(id, events);
                        let d = self.get(id).cloned().expect("hit exists");
                        if !d.locked {
                            self.gesture = Gesture::Pressing {
                                before: d.clone(),
                                grab: Grab::Body,
                                start: p,
                                moving: false,
                                d,
                            };
                        }
                        Reply {
                            consumed: true,
                            cursor: Some(Cursor::Pointer),
                            zoom: None,
                        }
                    }
                    None => {
                        self.select(0, events);
                        Reply::default()
                    }
                }
            }
            PointerKind::Move => {
                if let Gesture::Pressing { .. } = self.gesture {
                    self.drag_to(p, chart);
                    return Reply {
                        consumed: true,
                        cursor: Some(Cursor::Grabbing),
                        zoom: None,
                    };
                }
                if !matches!(self.gesture, Gesture::Idle) {
                    return taken;
                }
                let over_handle = !self.drawings.is_empty()
                    && self.get(self.selected).is_some_and(|d| !d.locked)
                    && self.hit_handle(chart, p).is_some();
                self.hover = if over_handle {
                    Some(Cursor::Grab)
                } else if !self.drawings.is_empty() && self.hit(chart, measure, p).is_some() {
                    Some(Cursor::Pointer)
                } else {
                    None
                };
                Reply::default()
            }
            PointerKind::Up => {
                let gesture = core::mem::replace(&mut self.gesture, Gesture::Idle);
                match gesture {
                    Gesture::Pressing {
                        before, d, moving, ..
                    } => {
                        if moving {
                            self.dirty = Dirty {
                                drawings: true,
                                overlay: true,
                            };
                            self.change(before, d, events);
                        }
                        taken
                    }
                    _ => Reply::default(),
                }
            }
            PointerKind::DoubleClick => {
                if !self.drawings.is_empty() && self.hit(chart, measure, p).is_some() {
                    taken
                } else {
                    Reply::default()
                }
            }
            _ => Reply::default(),
        }
    }

    /// Moves the pressed drawing or handle to follow the pointer at `p`.
    fn drag_to(&mut self, p: P, chart: &dyn Chart) {
        let Gesture::Pressing {
            before,
            grab,
            start,
            moving,
            ..
        } = &self.gesture
        else {
            return;
        };
        if !*moving && distance(*start, p) < DRAG_START {
            return;
        }
        if !*moving {
            // The drawing leaves the drawings layer for the overlay.
            self.dirty.drawings = true;
        }
        let Some(tool) = tools::find(before.tool) else {
            return;
        };
        let plot = chart.plot(before.pane).unwrap_or_default();
        let to = match grab {
            Grab::Handle(handle) => self.snap(chart, before, *handle, p),
            Grab::Body => Anchor {
                time_ms: 0,
                price: 0.0,
            },
        };
        let Gesture::Pressing {
            before,
            grab,
            start,
            moving,
            d,
        } = &mut self.gesture
        else {
            return;
        };
        // The moved drawing starts again from the drawing as it was before the press, in
        // place: a drag allocates nothing after the press. Tools move anchors, and the
        // positions their stop ratio, and nothing else.
        d.anchors.clear();
        d.anchors.extend_from_slice(&before.anchors);
        d.style.stop_ratio = before.style.stop_ratio;
        match grab {
            Grab::Body => {
                let delta = [p[0] - start[0], p[1] - start[1]];
                for (slot, a) in d.anchors.iter_mut().zip(&before.anchors) {
                    let q = to_px(chart, before.pane, tool.screen, plot, *a);
                    *slot = to_anchor(
                        chart,
                        before.pane,
                        tool.screen,
                        plot,
                        [q[0] + delta[0], q[1] + delta[1]],
                    );
                }
            }
            Grab::Handle(handle) => match tool.drag {
                Some(drag) => drag(chart, before, d, *handle, to, p),
                None => {
                    if let Some(slot) = d.anchors.get_mut(*handle) {
                        *slot = to;
                    }
                }
            },
        }
        *moving = true;
        self.dirty.overlay = true;
    }

    // --- painting ---

    /// Builds the geometry of `d` into `g`, returning its pieces.
    pub(crate) fn build(
        g: &mut Geometry,
        px: &mut Vec<P>,
        scratch: &mut String,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        d: &Drawing,
    ) -> Option<Range<usize>> {
        let tool = tools::find(d.tool)?;
        let plot = chart.plot(d.pane)?;
        px.clear();
        for a in &d.anchors {
            px.push(to_px(chart, d.pane, tool.screen, plot, *a));
        }
        if px.iter().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
            return None;
        }
        let start = g.pieces.len();
        let mut b = Build {
            shape: Shape {
                chart,
                drawing: d,
                px,
                plot,
            },
            g,
            measure,
            scratch,
        };
        (tool.build)(&mut b);
        Some(start..g.pieces.len())
    }

    /// Builds the geometry of every visible drawing but the active one.
    fn build_cache(&mut self, chart: &dyn Chart, measure: &mut dyn Measure) {
        self.cache.clear();
        self.spans.clear();
        let active = self.active().map(|d| d.id);
        for d in &self.drawings {
            if d.hidden || Some(d.id) == active {
                continue;
            }
            if let Some(pieces) = Self::build(
                &mut self.cache,
                &mut self.px,
                &mut self.scratch,
                chart,
                measure,
                d,
            ) {
                let bounds = self.cache.bounds(pieces.clone());
                self.spans.push(Span {
                    id: d.id,
                    pane: d.pane,
                    pieces,
                    bounds,
                });
            }
        }
        self.cache_valid = true;
    }

    /// Paints the drawings layer: every visible drawing but the one being placed or
    /// dragged, each clipped to its pane.
    pub fn paint_drawings(
        &mut self,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        list: &mut DisplayList,
    ) {
        self.build_cache(chart, measure);
        let mut clip: Option<(u32, Rect)> = None;
        for span in &self.spans {
            let plot = match clip {
                Some((pane, plot)) if pane == span.pane => plot,
                _ => {
                    let Some(plot) = chart.plot(span.pane) else {
                        continue;
                    };
                    plot
                }
            };
            // A drawing wholly outside its pane is not sent.
            if !span.bounds.meets(&plot) {
                continue;
            }
            if clip.map(|(pane, _)| pane) != Some(span.pane) {
                list.clip_set(plot.x0, plot.y0, plot.width(), plot.height());
                clip = Some((span.pane, plot));
            }
            paint_within(&self.cache, span.pieces.clone(), plot, list);
        }
        if clip.is_some() {
            list.clip_clear();
        }
    }

    /// Paints the overlay's part: the drawing being placed or dragged, the selected
    /// drawing's handles, and the zoom tool's box.
    pub fn paint_overlay(
        &mut self,
        chart: &dyn Chart,
        measure: &mut dyn Measure,
        list: &mut DisplayList,
    ) {
        self.overlay.clear();
        if let Gesture::Zooming { start, now } = self.gesture {
            if let Some(pane) = chart.pane_at(start) {
                if let Some(plot) = chart.plot(pane) {
                    let r = Rect {
                        x0: start[0].min(now[0]),
                        x1: start[0].max(now[0]),
                        y0: plot.y0,
                        y1: plot.y1,
                    };
                    self.overlay.rect(
                        r,
                        0x2962_FF26,
                        Stroke::solid(0x2962_FFFF, 1.0).dashed(Dash::Dashed),
                    );
                }
            }
        }
        let Self {
            gesture,
            drawings,
            selected,
            overlay,
            px,
            scratch,
            handles,
            ..
        } = self;
        let active = match gesture {
            Gesture::Creating { d, .. }
            | Gesture::Pressing {
                d, moving: true, ..
            } => Some(&*d),
            _ => None,
        };
        let shown = active.or_else(|| drawings.iter().find(|d| d.id == *selected && !d.hidden));
        let Some(d) = shown else {
            paint(overlay, 0..overlay.pieces.len(), list);
            return;
        };
        let Some(plot) = chart.plot(d.pane) else {
            paint(overlay, 0..overlay.pieces.len(), list);
            return;
        };
        list.clip_set(plot.x0, plot.y0, plot.width(), plot.height());
        if active.is_some() {
            Self::build(overlay, px, scratch, chart, measure, d);
        }
        handles_of(chart, d, px, handles);
        let color = if d.locked { 0x787B_86FF } else { 0x2962_FFFF };
        for h in handles.iter() {
            overlay.ellipse(
                *h,
                [HANDLE_RADIUS, 0.0],
                [0.0, HANDLE_RADIUS],
                0xFFFF_FFFF,
                Stroke::solid(color, 1.5),
            );
        }
        paint_within(overlay, 0..overlay.pieces.len(), plot, list);
        list.clip_clear();
    }
}

/// Handles of `d` in pixels, written to `out`; `px` is room for the anchors.
/// `op` without the parts that concern a drawing with [`Drawing::no_undo`].
fn strip_no_undo(op: Op) -> Option<Op> {
    match op {
        Op::Create(ref d) | Op::Remove(ref d) if d.no_undo => None,
        Op::Change {
            ref before,
            ref after,
        } if before.no_undo || after.no_undo => None,
        Op::Batch(ops) => {
            let ops: Vec<Op> = ops.into_iter().filter_map(strip_no_undo).collect();
            (!ops.is_empty()).then_some(Op::Batch(ops))
        }
        op => Some(op),
    }
}

fn handles_of(chart: &dyn Chart, d: &Drawing, px: &mut Vec<P>, out: &mut Vec<P>) {
    out.clear();
    let Some(tool) = tools::find(d.tool) else {
        return;
    };
    let Some(plot) = chart.plot(d.pane) else {
        return;
    };
    px.clear();
    for a in &d.anchors {
        px.push(to_px(chart, d.pane, tool.screen, plot, *a));
    }
    let shape = Shape {
        chart,
        drawing: d,
        px,
        plot,
    };
    match tool.handles {
        Some(handles) => handles(&shape, out),
        // A freehand stroke has too many points to grab one by one.
        None if tool.count == Count::Stroke => {}
        None => out.extend_from_slice(px),
    }
}

/// The nearest point to `p` on one of the eight lines through `o` at 45° steps.
fn constrain(o: P, p: P) -> P {
    const S: f32 = core::f32::consts::FRAC_1_SQRT_2;
    let d = [p[0] - o[0], p[1] - o[1]];
    let directions: [P; 4] = [[1.0, 0.0], [0.0, 1.0], [S, S], [S, -S]];
    let (dir, along) = directions
        .iter()
        .map(|u| (*u, d[0] * u[0] + d[1] * u[1]))
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap_or(([1.0, 0.0], d[0]));
    [o[0] + dir[0] * along, o[1] + dir[1] * along]
}

/// Writes pieces to the display list.
pub fn paint(g: &Geometry, pieces: Range<usize>, list: &mut DisplayList) {
    paint_within(g, pieces, Rect::EVERYWHERE, list);
}

/// Writes the pieces in `pieces` that reach into `clip` to the display list; the others
/// would not show.
pub fn paint_within(g: &Geometry, pieces: Range<usize>, clip: Rect, list: &mut DisplayList) {
    for piece in g.pieces.get(pieces).unwrap_or(&[]) {
        if !g.piece_bounds(piece).meets(&clip) {
            continue;
        }
        match piece {
            Piece::Path {
                verbs,
                points,
                fill,
                stroke,
            } => {
                let stroke_rgba = if stroke.visible() { stroke.rgba } else { 0 };
                let fill = if shows(*fill) { *fill } else { 0 };
                list.path(
                    fill,
                    stroke_rgba,
                    stroke.width,
                    stroke.dash,
                    &g.verbs[verbs.start as usize..verbs.end as usize],
                    &g.points[points.start as usize..points.end as usize],
                );
            }
            Piece::Text {
                at,
                text,
                rgba,
                size,
                align,
                baseline,
                ..
            } => {
                list.text(
                    TextStyle {
                        rgba: *rgba,
                        font: 0,
                        size: *size,
                        align: *align,
                        baseline: *baseline,
                    },
                    at[0],
                    at[1],
                    g.text_of(text),
                );
            }
        }
    }
}
