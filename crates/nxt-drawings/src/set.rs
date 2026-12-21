//! A set of drawings that the user does not edit: built from data by the signal overlay,
//! painted and hit-tested like the engine's drawings, never selected, saved or undone.

use core::ops::Range;

use nxt_protocol::DisplayList;

use crate::engine::{paint_within, Engine, MOUSE_REACH};
use crate::geom::{Geometry, Rect, P};
use crate::model::{Chart, Drawing, Measure};

/// Where a drawing's pieces are in the set's geometry.
#[derive(Debug, Clone)]
struct Span {
    owner: u32,
    pane: u32,
    pieces: Range<usize>,
    bounds: Rect,
}

/// Drawings, each with the id of what it belongs to.
#[derive(Debug, Default)]
pub struct DrawingSet {
    drawings: Vec<Drawing>,
    owners: Vec<u32>,
    /// Geometry of every drawing, rebuilt by each paint and hit-test. The buffers keep
    /// their capacity, so a frame with the same drawings does not allocate.
    cache: Geometry,
    spans: Vec<Span>,
    px: Vec<P>,
    scratch: String,
}

impl DrawingSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes every drawing, keeping the allocations.
    pub fn clear(&mut self) {
        self.drawings.clear();
        self.owners.clear();
    }

    /// Adds `drawing`, which belongs to `owner`.
    pub fn push(&mut self, owner: u32, drawing: Drawing) {
        self.owners.push(owner);
        self.drawings.push(drawing);
    }

    pub fn len(&self) -> usize {
        self.drawings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.drawings.is_empty()
    }

    /// The drawings and their owners.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &Drawing)> {
        self.owners.iter().copied().zip(&self.drawings)
    }

    /// Builds the geometry of every drawing, in paint order.
    fn build_cache(&mut self, chart: &dyn Chart, measure: &mut dyn Measure) {
        self.cache.clear();
        self.spans.clear();
        for (owner, d) in self.owners.iter().zip(&self.drawings) {
            if d.hidden {
                continue;
            }
            if let Some(pieces) = Engine::build(
                &mut self.cache,
                &mut self.px,
                &mut self.scratch,
                chart,
                measure,
                d,
            ) {
                let bounds = self.cache.bounds(pieces.clone());
                self.spans.push(Span {
                    owner: *owner,
                    pane: d.pane,
                    pieces,
                    bounds,
                });
            }
        }
    }

    /// Paints every drawing, each clipped to its pane. A drawing wholly outside its
    /// pane's plot is not sent.
    pub fn paint(&mut self, chart: &dyn Chart, measure: &mut dyn Measure, list: &mut DisplayList) {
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

    /// The owner of the topmost drawing within the engine's mouse reach of `p`.
    pub fn hit(&mut self, chart: &dyn Chart, measure: &mut dyn Measure, p: P) -> Option<u32> {
        self.build_cache(chart, measure);
        self.spans
            .iter()
            .rev()
            .find(|span| {
                span.bounds.near(p, MOUSE_REACH)
                    && self.cache.hit(span.pieces.clone(), p, MOUSE_REACH)
            })
            .map(|span| span.owner)
    }
}
