//! Panes: the plot split into stacked areas that share the time axis, each with a price
//! scale on the right and one on the left.
//!
//! - Pane 0, the main pane, holds the main series and cannot be removed.
//! - A pane's height is its share of the sum of the weights, worked out in whole device
//!   pixels. Panes are separated by a line one device line wide.
//! - Dragging a separator moves height between the two panes beside it.

use crate::layout::Region;
use crate::Engine;
use nxt_core::{Clamp, PriceScale, ScaleMode};

/// The right price scale of a pane.
pub(crate) const RIGHT: usize = 0;
/// The left price scale of a pane.
pub(crate) const LEFT: usize = 1;

/// Weight of the main pane in a new engine.
pub const MAIN_PANE_WEIGHT: f64 = 3.0;
/// Weight of a pane the core makes for an indicator.
pub const AUTO_PANE_WEIGHT: f64 = 1.0;
/// Smallest height of a pane in CSS pixels, while the plot is high enough for every pane
/// to have it.
pub const MIN_PANE_HEIGHT: f64 = 24.0;
/// A pointer this close to a separator, in CSS pixels, grabs it.
pub const SEPARATOR_GRAB: f64 = 4.0;
/// Margins of the price scales of a pane other than the main one.
pub const PANE_MARGIN: f64 = 0.1;

/// One price scale of a pane.
#[derive(Debug, Clone)]
pub(crate) struct Scale {
    pub(crate) price: PriceScale,
    pub(crate) mode: ScaleMode,
    /// Whether anything is drawn on the scale. Set when the base layer is arranged.
    pub(crate) used: bool,
    /// Decimals of the scale's tick labels, as the last base layer chose them.
    pub(crate) decimals: u8,
}

impl Scale {
    fn new(top: f64, bottom: f64) -> Scale {
        let mut price = PriceScale::new();
        price.set_margins(top, bottom);
        Scale {
            price,
            mode: ScaleMode::Normal,
            used: false,
            decimals: 2,
        }
    }
}

/// One pane.
#[derive(Debug, Clone)]
pub(crate) struct Pane {
    pub(crate) id: u32,
    pub(crate) weight: f64,
    /// Made by the core for a source; removed with the last source in it.
    pub(crate) auto: bool,
    pub(crate) scales: [Scale; 2],
    /// First row of the pane in device pixels, from the top of the plot.
    pub(crate) top: f64,
    /// Height of the pane in device pixels.
    pub(crate) rows: f64,
}

impl Pane {
    pub(crate) fn new(id: u32, weight: f64, auto: bool, margins: (f64, f64)) -> Pane {
        Pane {
            id,
            weight,
            auto,
            scales: [
                Scale::new(margins.0, margins.1),
                Scale::new(margins.0, margins.1),
            ],
            top: 0.0,
            rows: 0.0,
        }
    }

    /// Top of the pane in CSS pixels.
    pub(crate) fn top_css(&self, grid: crate::layout::Grid) -> f64 {
        grid.css(self.top)
    }

    /// Height of the pane in CSS pixels.
    pub(crate) fn height_css(&self, grid: crate::layout::Grid) -> f64 {
        grid.css(self.rows)
    }
}

/// Splits `available` device rows among `weights`, keeping every share at least `least`
/// when there is room for that, and rounding so that the shares add up exactly. Writes
/// the shares to `out`.
pub(crate) fn split_rows(weights: &[f64], available: f64, least: f64, out: &mut [f64]) {
    let n = weights.len().min(out.len());
    if n == 0 {
        return;
    }
    let available = available.max(0.0);
    let total: f64 = weights.iter().take(n).sum();
    let sane = total.is_finite() && total > 0.0;
    for (k, share) in out.iter_mut().take(n).enumerate() {
        *share = if sane {
            weights[k] / total * available
        } else {
            available / n as f64
        };
    }
    // Lift shares below the least height, taking the difference from the others in
    // proportion. A few rounds settle it; each round lifts at least one more pane.
    if least > 0.0 && least * n as f64 <= available {
        for _ in 0..n {
            let short: f64 = out[..n].iter().map(|&s| (least - s).max(0.0)).sum();
            if short <= 0.0 {
                break;
            }
            let spare: f64 = out[..n].iter().map(|&s| (s - least).max(0.0)).sum();
            for share in out[..n].iter_mut() {
                if *share < least {
                    *share = least;
                } else if spare > 0.0 {
                    *share -= (*share - least) / spare * short;
                }
            }
        }
    }
    // Whole rows: each edge is the rounded running sum, so the shares add up.
    let mut sum = 0.0;
    let mut edge = 0.0;
    for share in out[..n].iter_mut() {
        sum += *share;
        let next = sum.round().min(available.round());
        *share = (next - edge).max(0.0);
        edge = next;
    }
    if let Some(last) = out[..n].last_mut() {
        *last += (available.round() - edge).max(0.0);
    }
}

impl Engine {
    /// Index of the pane with this id.
    pub(crate) fn pane_index(&self, id: u32) -> Option<usize> {
        self.panes.iter().position(|pane| pane.id == id)
    }

    /// Gives every pane its rows and its scales their heights.
    pub(crate) fn layout_panes(&mut self) {
        let grid = self.layout.grid;
        let total = grid.device(self.layout.plot_height).round();
        let line = grid.line_width();
        let n = self.panes.len();
        let available = (total - line * (n.saturating_sub(1)) as f64).max(0.0);
        let least = grid.device(MIN_PANE_HEIGHT).round();
        // At most a handful of panes: the weights fit on the stack.
        let mut weights = [0.0; MAX_PANES];
        let mut rows = [0.0; MAX_PANES];
        for (k, pane) in self.panes.iter().enumerate().take(MAX_PANES) {
            weights[k] = pane.weight;
        }
        let n = n.min(MAX_PANES);
        split_rows(&weights[..n], available, least, &mut rows[..n]);
        let mut top: f64 = 0.0;
        for (k, pane) in self.panes.iter_mut().enumerate() {
            pane.top = top.min(total);
            pane.rows = if k < n { rows[k] } else { 0.0 };
            top = pane.top + pane.rows + line;
            let height = grid.css(pane.rows);
            for scale in &mut pane.scales {
                scale.price.set_pane(0.0, height);
            }
        }
    }

    /// The region under a point.
    pub(crate) fn region_at(&self, x: f64, y: f64) -> Region {
        let layout = &self.layout;
        let grid = layout.grid;
        if y >= layout.plot_height {
            return if x >= layout.plot_left && x < layout.plot_right() {
                Region::TimeAxis
            } else {
                Region::Corner
            };
        }
        let side = if x >= layout.plot_right() {
            Some(self.side_drawn(true))
        } else if x < layout.plot_left {
            Some(self.side_drawn(false))
        } else {
            None
        };
        // A separator is grabbed a few pixels either side of its line, over the plot.
        if side.is_none() {
            let above = self.panes.len().saturating_sub(1);
            for (k, pane) in self.panes.iter().enumerate().take(above) {
                let line = grid.css(pane.top + pane.rows) + grid.css(grid.line_width()) / 2.0;
                if (y - line).abs() <= SEPARATOR_GRAB {
                    return Region::Separator(k);
                }
            }
        }
        let pane = self.pane_at(y);
        match side {
            Some(side) => Region::PriceAxis(pane, side),
            None => Region::Plot(pane),
        }
    }

    /// The pane at the height `y`: the one it is in, or the one above the separator it is
    /// on.
    pub(crate) fn pane_at(&self, y: f64) -> usize {
        let grid = self.layout.grid;
        let row = grid.device(y);
        self.panes
            .iter()
            .position(|pane| row < pane.top + pane.rows + grid.line_width())
            .unwrap_or(self.panes.len().saturating_sub(1))
    }

    /// Moves the separator below pane `k` by `dy` CSS pixels: height goes from one of the
    /// two panes beside it to the other, and their weights follow. The sum of all weights
    /// stays the same.
    pub(crate) fn drag_separator(&mut self, k: usize, dy: f64) {
        let grid = self.layout.grid;
        let (Some(upper), Some(lower)) = (self.panes.get(k), self.panes.get(k + 1)) else {
            return;
        };
        let (h0, h1) = (grid.css(upper.rows), grid.css(lower.rows));
        let both = h0 + h1;
        if both <= 0.0 || !dy.is_finite() {
            return;
        }
        let least = MIN_PANE_HEIGHT.min(both / 2.0);
        let h0_new = (h0 + dy).clamped(least, both - least);
        let weight = upper.weight + lower.weight;
        let w0 = weight * h0_new / both;
        let w1 = weight - w0;
        if w0 > 0.0 && w1 > 0.0 {
            self.panes[k].weight = w0;
            self.panes[k + 1].weight = w1;
            self.layout_panes();
        }
    }

    /// A number that changes when a gesture changes what the base layer shows: the panes'
    /// weights and the ranges of their scales. Commands that change anything else mark the
    /// layers themselves.
    pub(crate) fn panes_state(&self) -> u64 {
        let mut hash = Fnv::new();
        for pane in &self.panes {
            hash.add(u64::from(pane.id));
            hash.add(pane.weight.to_bits());
            for scale in &pane.scales {
                hash.add(scale.price.min().to_bits());
                hash.add(scale.price.max().to_bits());
                hash.add(u64::from(scale.price.is_auto()));
            }
        }
        hash.0
    }
}

/// The most panes an engine lays out. Panes beyond it get no height.
pub const MAX_PANES: usize = 32;

/// FNV-1a over 64-bit words: a cheap, deterministic hash for change detection.
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xCBF2_9CE4_8422_2325)
    }

    fn add(&mut self, word: u64) {
        for byte in word.to_le_bytes() {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split_rows;

    #[test]
    fn shares_add_up_to_the_rows_available() {
        for available in [0.0, 1.0, 7.0, 100.0, 1201.0] {
            for weights in [
                &[3.0][..],
                &[3.0, 1.0],
                &[1.0, 1.0, 1.0],
                &[5.0, 0.5, 2.0, 1.0],
            ] {
                let mut out = vec![0.0; weights.len()];
                split_rows(weights, available, 0.0, &mut out);
                let sum: f64 = out.iter().sum();
                assert_eq!(sum, available, "{weights:?} over {available}");
                assert!(out.iter().all(|&s| s >= 0.0 && s.fract() == 0.0), "{out:?}");
            }
        }
    }

    #[test]
    fn shares_follow_the_weights() {
        let mut out = [0.0; 2];
        split_rows(&[3.0, 1.0], 400.0, 0.0, &mut out);
        assert_eq!(out, [300.0, 100.0]);
        let mut one = [0.0];
        split_rows(&[3.0], 517.0, 48.0, &mut one);
        assert_eq!(one, [517.0]);
    }

    #[test]
    fn a_small_pane_is_lifted_to_the_least_height_when_there_is_room() {
        let mut out = [0.0; 3];
        split_rows(&[100.0, 1.0, 1.0], 300.0, 48.0, &mut out);
        assert!(out[1] >= 48.0 && out[2] >= 48.0, "{out:?}");
        assert_eq!(out.iter().sum::<f64>(), 300.0);
        // Without room, the weights decide.
        split_rows(&[100.0, 1.0, 1.0], 100.0, 48.0, &mut out);
        assert!(out[1] < 48.0, "{out:?}");
        assert_eq!(out.iter().sum::<f64>(), 100.0);
    }
}
