//! Pointer and wheel input: which region a gesture belongs to and what it does to the
//! scales.
//!
//! A gesture starts when a pointer goes down and belongs to the region it started in until
//! that pointer goes up or is cancelled, wherever it moves in between. While one pointer is
//! down in the plot, a second one turns the drag into a pinch.

use crate::layout::Region;
use crate::Engine;
use nxt_core::Clamp;
use nxt_protocol::{modifier, Cursor, Pointer, PointerKind, PointerType};

/// How strongly a wheel turn zooms, per CSS pixel of vertical scroll: a notch of 100 pixels
/// changes the bar spacing by about 16%.
pub const WHEEL_GAIN: f64 = 0.0015;

/// How strongly a trackpad pinch (a wheel turn with control held) zooms, per CSS pixel: a
/// browser reports a pinch in much smaller steps than a wheel.
pub const PINCH_GAIN: f64 = 0.01;

/// How strongly a drag on an axis zooms, per CSS pixel dragged: 100 pixels change the scale
/// by about 65%.
pub const AXIS_DRAG_GAIN: f64 = 0.005;

/// Two touch pointers closer than this, in CSS pixels, pan and do not zoom: the ratio of two
/// tiny distances is noise.
pub const MIN_PINCH_DISTANCE: f64 = 8.0;

/// The DOM's bit for the primary button in `buttons`.
const PRIMARY_BUTTON: u32 = 1;

/// A zoom factor for a signed amount: above one for a positive amount, and
/// `zoom_factor(-x) == 1 / zoom_factor(x)`.
///
/// This is `(2 + x) / (2 - x)`, which follows `e^x` closely for small `x` (two steps of
/// `x / 2` and one of `x` differ by `x³ / 16`), without calling a function whose last bit
/// differs from one platform to the next. One step is limited to a factor of 3.
fn zoom_factor(amount: f64) -> f64 {
    let amount = amount.clamped(-1.0, 1.0);
    (2.0 + amount) / (2.0 - amount)
}

/// A pointer that is down and part of the gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Contact {
    id: u32,
    x: f64,
    y: f64,
}

/// What the pointers are doing.
#[derive(Debug)]
pub(crate) struct Input {
    /// The pointers of the gesture in progress: none, the one that drags, or the two that
    /// pinch. The first place is filled whenever the second is.
    contacts: [Option<Contact>; 2],
    /// The region the gesture started in. Means something only while a pointer is down.
    region: Region,
    /// Where the mouse or the pen is, while it is over the chart.
    pointer: Option<(f64, f64)>,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            contacts: [None; 2],
            region: Region::Plot(0),
            pointer: None,
        }
    }
}

impl Input {
    /// Whether a pointer is down in a gesture.
    fn dragging(&self) -> bool {
        self.contacts[0].is_some()
    }

    /// Place of the pointer `id` in the gesture.
    fn slot(&self, id: u32) -> Option<usize> {
        self.contacts
            .iter()
            .position(|contact| contact.is_some_and(|contact| contact.id == id))
    }
}

impl Engine {
    /// Where the crosshair is: the position of the mouse or pen while it is over the plot,
    /// there are bars to point at, and no gesture is in progress.
    pub(crate) fn crosshair(&self) -> Option<(f64, f64)> {
        if self.input.dragging() || self.displayed().is_empty() {
            return None;
        }
        if let Some(at) = self.input.pointer {
            return Some(at).filter(|&(x, y)| self.layout.in_plot(x, y));
        }
        let (time_ms, price) = self.linked_crosshair?;
        let view = crate::drawing_layer::ChartView::new(
            crate::shown(&self.base, &self.resampled, &self.derived),
            &self.time,
            &self.panes,
            &self.layout,
            &self.sources,
            self.price_decimals,
        );
        let x = f64::from(nxt_drawings::Chart::x(&view, time_ms));
        let y = f64::from(nxt_drawings::Chart::y(&view, self.panes[0].id, price));
        Some((x, y)).filter(|&(x, y)| self.layout.in_plot(x, y))
    }

    /// The `y` of the crosshair's line at bar `index`: with the magnet on and `y` in the
    /// main pane, that of the nearest of the bar's open, high, low and close in pixels;
    /// otherwise `y` itself.
    pub(crate) fn magnet_y(&self, index: usize, y: f64) -> f64 {
        if self.crosshair_mode != nxt_protocol::CrosshairMode::Magnet || self.pane_at(y) != 0 {
            return y;
        }
        let Some(bar) = self.drawn().bar(index) else {
            return y;
        };
        let view = crate::drawing_layer::ChartView::new(
            crate::shown(&self.base, &self.resampled, &self.derived),
            &self.time,
            &self.panes,
            &self.layout,
            &self.sources,
            self.price_decimals,
        );
        let id = self.panes[0].id;
        [bar.open, bar.high, bar.low, bar.close]
            .map(|price| f64::from(nxt_drawings::Chart::y(&view, id, price)))
            .into_iter()
            .filter(|&at| at.is_finite() && self.pane_at(at) == 0)
            .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
            .unwrap_or(y)
    }

    /// The cursor the chart wants now.
    pub(crate) fn wanted_cursor(&self) -> Cursor {
        if self.input.dragging() {
            return match self.input.region {
                Region::Plot(_) => Cursor::Grabbing,
                Region::PriceAxis(..) | Region::Separator(_) => Cursor::ResizeVertical,
                Region::TimeAxis => Cursor::ResizeHorizontal,
                Region::Corner => Cursor::Default,
            };
        }
        // A pointer that left the area during a drag is still known, and has no cursor.
        let inside = self
            .input
            .pointer
            .filter(|&(x, y)| self.layout.contains(x, y));
        match inside.map(|(x, y)| self.region_at(x, y)) {
            Some(Region::Plot(_)) => {
                self.trading.cursor.or(self.draw_cursor).unwrap_or(
                    match self.drawings.crosshair() {
                        nxt_drawings::Crosshair::Lines => Cursor::Crosshair,
                        nxt_drawings::Crosshair::Dot => Cursor::None,
                        nxt_drawings::Crosshair::Hidden => Cursor::Default,
                    },
                )
            }
            Some(Region::PriceAxis(..) | Region::Separator(_)) => Cursor::ResizeVertical,
            Some(Region::TimeAxis) => Cursor::ResizeHorizontal,
            Some(Region::Corner) | None => Cursor::Default,
        }
    }

    /// Whether the chart has a gesture of its own in progress.
    pub(crate) fn input_dragging(&self) -> bool {
        self.input.dragging()
    }

    /// Follows a mouse or a pen with the crosshair, for an event the drawing engine used.
    pub(crate) fn hover(&mut self, pointer: &Pointer) {
        if pointer.pointer_type != PointerType::Touch {
            self.input.pointer = Some((f64::from(pointer.x), f64::from(pointer.y)));
        }
    }

    pub(crate) fn pointer(&mut self, pointer: &Pointer) {
        let (x, y) = (f64::from(pointer.x), f64::from(pointer.y));
        // A finger is nowhere until it touches, so only a mouse and a pen have a position
        // to hover at.
        let hovers = pointer.pointer_type != PointerType::Touch;
        match pointer.kind {
            PointerKind::Down => {
                if hovers {
                    self.input.pointer = Some((x, y));
                }
                // A press without the primary button (a context menu, a middle click)
                // starts nothing. Hosts that do not report buttons send 0.
                if pointer.buttons == 0 || pointer.buttons & PRIMARY_BUTTON != 0 {
                    self.down(pointer.pointer_id, x, y);
                }
            }
            PointerKind::Move => {
                if hovers {
                    self.input.pointer = Some((x, y));
                }
                self.moved(pointer.pointer_id, x, y);
            }
            PointerKind::Up => {
                if hovers {
                    self.input.pointer = Some((x, y));
                }
                self.lift(pointer.pointer_id);
            }
            PointerKind::Cancel => self.lift(pointer.pointer_id),
            PointerKind::Leave => {
                if hovers {
                    self.input.pointer = None;
                }
            }
            PointerKind::DoubleClick => match self.region_at(x, y) {
                Region::Plot(_) => self.fit(),
                Region::PriceAxis(pane, side) => self.panes[pane].scales[side].price.set_auto(),
                Region::Separator(_) | Region::TimeAxis | Region::Corner => {}
            },
        }
    }

    fn down(&mut self, id: u32, x: f64, y: f64) {
        let contact = Some(Contact { id, x, y });
        match (self.input.slot(id), self.input.contacts) {
            // A second down of a pointer that is down: it continues from here, and a lone
            // pointer also starts over in the region it is in now.
            (Some(slot), [_, second]) => {
                self.input.contacts[slot] = contact;
                if second.is_none() {
                    self.input.region = self.region_at(x, y);
                }
            }
            (None, [None, _]) => {
                self.input.contacts = [contact, None];
                self.input.region = self.region_at(x, y);
            }
            // A second pointer joins a drag in the plot, wherever it lands.
            (None, [Some(_), None]) => {
                if matches!(self.input.region, Region::Plot(_)) {
                    self.input.contacts[1] = contact;
                }
            }
            // A third pointer is not part of the gesture.
            (None, [Some(_), Some(_)]) => {}
        }
    }

    fn moved(&mut self, id: u32, x: f64, y: f64) {
        let Some(slot) = self.input.slot(id) else {
            return;
        };
        let before = self.input.contacts;
        self.input.contacts[slot] = Some(Contact { id, x, y });
        match (before, self.input.contacts) {
            ([Some(from), None], [Some(to), None]) => self.drag(to.x - from.x, to.y - from.y),
            ([Some(a0), Some(b0)], [Some(a1), Some(b1)]) => self.pinch([a0, b0], [a1, b1]),
            _ => {}
        }
    }

    fn lift(&mut self, id: u32) {
        match self.input.slot(id) {
            // The other pointer, if there is one, carries on as a drag from where it is.
            Some(0) => self.input.contacts = [self.input.contacts[1], None],
            Some(_) => self.input.contacts[1] = None,
            None => {}
        }
    }

    /// One pointer moved by `(dx, dy)` while down.
    fn drag(&mut self, dx: f64, dy: f64) {
        match self.input.region {
            Region::Plot(pane) => {
                self.pan_time(dx);
                self.pan_price(pane, dy);
            }
            // Up stretches the prices apart, down pushes them together.
            Region::PriceAxis(pane, side) => {
                if dy != 0.0 {
                    if let Some(pane) = self.panes.get_mut(pane) {
                        pane.scales[side]
                            .price
                            .scale_by(zoom_factor(-dy * AXIS_DRAG_GAIN));
                    }
                }
            }
            // The separator follows the pointer.
            Region::Separator(k) => {
                if dy != 0.0 {
                    self.drag_separator(k, dy);
                }
            }
            // The right edge stays where it is: left stretches the bars, right squeezes.
            Region::TimeAxis => {
                if dx != 0.0 {
                    self.sticky = None;
                    self.time.zoom_from_right(zoom_factor(-dx * AXIS_DRAG_GAIN));
                }
            }
            Region::Corner => {}
        }
    }

    /// One of two pointers moved. The bar under their old midpoint ends under the new one,
    /// and the bar spacing follows the distance between them.
    fn pinch(&mut self, before: [Contact; 2], after: [Contact; 2]) {
        let middle = |[a, b]: [Contact; 2]| ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let distance = |[a, b]: [Contact; 2]| {
            let (dx, dy) = (a.x - b.x, a.y - b.y);
            (dx * dx + dy * dy).sqrt()
        };
        let (x0, y0) = middle(before);
        let (x1, y1) = middle(after);
        let (d0, d1) = (distance(before), distance(after));
        if d0 >= MIN_PINCH_DISTANCE && d1 >= MIN_PINCH_DISTANCE {
            self.zoom_time(x0 - self.layout.plot_left, d1 / d0);
        }
        self.pan_time(x1 - x0);
        if let Region::Plot(pane) = self.input.region {
            self.pan_price(pane, y1 - y0);
        }
    }

    pub(crate) fn wheel(&mut self, x: f32, dx: f32, dy: f32, modifiers: u32) {
        let anchor = (f64::from(x) - self.layout.plot_left).clamped(0.0, self.layout.plot_width);
        let (dx, dy) = (f64::from(dx), f64::from(dy));
        if modifiers & modifier::CONTROL != 0 {
            // A trackpad pinch. Fingers moving apart arrive as a negative `dy`.
            self.zoom_time(anchor, zoom_factor(-dy * PINCH_GAIN));
        } else if modifiers & modifier::SHIFT != 0 {
            // Some platforms turn shift + wheel into a horizontal scroll themselves.
            self.pan_time(-if dx != 0.0 { dx } else { dy });
        } else if dx.abs() > dy.abs() {
            self.pan_time(-dx);
        } else {
            // Scrolling up zooms in.
            self.zoom_time(anchor, zoom_factor(-dy * WHEEL_GAIN));
        }
    }

    /// Moves the bars `dx` CSS pixels to the right.
    fn pan_time(&mut self, dx: f64) {
        if dx != 0.0 {
            self.sticky = None;
            self.time.pan_by_pixels(dx);
        }
    }

    /// Moves the prices of pane `pane` `dy` CSS pixels down, on each of its scales that is
    /// under manual control.
    fn pan_price(&mut self, pane: usize, dy: f64) {
        if dy == 0.0 {
            return;
        }
        if let Some(pane) = self.panes.get_mut(pane) {
            for scale in &mut pane.scales {
                if !scale.price.is_auto() {
                    scale.price.pan_by_pixels(dy);
                }
            }
        }
    }

    /// Multiplies the bar spacing by `factor` and keeps the bar at `x`, from the left of
    /// the plot, where it is.
    fn zoom_time(&mut self, x: f64, factor: f64) {
        if factor != 1.0 {
            self.sticky = None;
            // At a limit of the bar spacing this moves nothing, so a wheel that keeps
            // turning there paints no frame.
            self.time.zoom_at(x, factor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::zoom_factor;

    #[test]
    fn a_zoom_factor_is_undone_by_the_opposite_amount() {
        assert_eq!(zoom_factor(0.0), 1.0);
        for amount in [0.001, 0.05, 0.15, 0.5, 1.0] {
            let there = zoom_factor(amount);
            let back = zoom_factor(-amount);
            assert!(there > 1.0 && back < 1.0, "{amount}");
            assert!((there * back - 1.0).abs() < 1e-15, "{amount}");
        }
    }

    #[test]
    fn a_zoom_factor_grows_with_the_amount_and_stops_at_three() {
        let mut previous = zoom_factor(-2.0);
        assert_eq!(previous, 1.0 / 3.0);
        for step in -99..=100 {
            let factor = zoom_factor(f64::from(step) / 100.0);
            assert!(factor > previous, "{step}");
            previous = factor;
        }
        assert_eq!(zoom_factor(1.0), 3.0);
        assert_eq!(zoom_factor(50.0), 3.0);
    }

    #[test]
    fn small_steps_add_up_like_one_large_step() {
        let whole = zoom_factor(0.2);
        let halves = zoom_factor(0.1) * zoom_factor(0.1);
        assert!((whole / halves - 1.0).abs() < 1e-3);
    }
}
