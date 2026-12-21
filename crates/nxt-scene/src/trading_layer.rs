//! The trading overlay: order lines, position lines and trade markers that the host sends,
//! drawn in the drawings layer under the user's drawings, and the user's hand on them.
//!
//! The chart does not trade. A drag of a line, or a press on a label's button, becomes an
//! event; the host's broker decides what follows and sends the lines again.
//!
//! A level is one horizontal line: an order's price or second price, a position's average
//! price, stop-loss or take-profit. Each has a line across the plot, a label box at the
//! plot's right edge and a price tag on the right axis. While a level is dragged it is
//! painted in the overlay layer, so a drag repaints nothing else.

use nxt_core::{format_price, Clamp};
use nxt_drawings::{Chart, Measure};
use nxt_protocol::{
    order_flag, position_flag, trading_scope, Align, Baseline, Command, Cursor, Dash, DragPhase,
    EventList, OrderKind, OrderStyle, PathVerb, Pointer, PointerKind, TextStyle, TradeSide,
    MAX_TRADES, MAX_TRADING_LINES, ORDER_FROM_SINCE,
};

use crate::drawing_layer::{ChartView, Measurer, QuietMeasurer};
use crate::layout::Layout;
use crate::plots::{px, Plot};
use crate::theme::Palette;
use crate::{Engine, AXIS_PADDING, DRAWINGS, FONT, FONT_SIZE, OVERLAY};

/// Height of a label box and of an axis tag, in CSS pixels.
const BOX_HEIGHT: f32 = 18.0;
/// Space on each side of a label box's text.
const CELL_PAD: f32 = 6.0;
/// Space between a label box and the right edge of the plot.
const BOX_MARGIN: f32 = 8.0;
/// How far from a line a press still takes it.
const GRAB: f32 = 4.0;
/// Half the width, and the height, of a trade's marker.
const MARK: f32 = 6.0;
/// Trades' labels are drawn only when bars are at least this far apart.
const LABEL_SPACING: f64 = 6.0;
/// The first tool number that makes a drawing: below it are the cursor tools.
const FIRST_DRAWING_TOOL: u32 = 10;
/// The text of a label's close or cancel button.
const CLOSE: &str = "\u{00D7}";
/// The primary button in a pointer's `buttons`.
const PRIMARY: u32 = 1;

/// Whose level a grip is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Order,
    Position,
}

/// One level of a line. For an order `which` is 0 for the price and 1 for the second
/// price; for a position 0 for the stop-loss, 1 for the take-profit and 2 for the average
/// price. The first two numbers are those of the drag events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grip {
    owner: Owner,
    id: u32,
    which: u32,
}

#[derive(Debug)]
struct Order {
    id: u32,
    side: TradeSide,
    kind: OrderKind,
    flags: u32,
    price: f64,
    /// NaN when there is none.
    price2: f64,
    since_ms: i64,
    qty: String,
    label: String,
    style: OrderStyle,
}

#[derive(Debug)]
struct Position {
    id: u32,
    side: TradeSide,
    flags: u32,
    sign: i32,
    price: f64,
    /// NaN when there is none.
    stop: f64,
    /// NaN when there is none.
    target: f64,
    since_ms: i64,
    qty: String,
    pnl: String,
}

#[derive(Debug)]
struct Trade {
    entry_ms: i64,
    entry_price: f64,
    exit_ms: i64,
    exit_price: f64,
    closed: bool,
    side: TradeSide,
    result: i32,
    /// The label's bytes in [`Trades::labels`].
    label: (u32, u32),
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    grip: Grip,
    pointer_id: u32,
    /// The pointer's height above the line when it was pressed.
    offset: f32,
    /// The level's price before the drag.
    from: f64,
    /// Where the level is now.
    price: f64,
}

/// The lines and where a drag is: what the levels are made of.
#[derive(Debug, Default)]
struct Book {
    orders: Vec<Order>,
    positions: Vec<Position>,
    /// The replay's cursor: a line placed after it is not shown.
    limit: Option<i64>,
    drag: Option<Drag>,
}

/// A level as it is drawn.
struct Level<'a> {
    grip: Grip,
    price: f64,
    rgba: u32,
    dash: Dash,
    /// Width of the line in CSS pixels; `None` for one device line.
    width: Option<f32>,
    /// Fill of the label box; `None` for the background.
    body: Option<u32>,
    /// Where the line starts: a time, or `None` for the plot's left edge.
    from_ms: Option<i64>,
    draggable: bool,
    /// The texts of the label box before its button and their colors; empty ones are left
    /// out.
    cells: [(&'a str, u32); 2],
    button: bool,
}

/// The color of a style, or the default when it is 0.
fn or_default(rgba: u32, default: u32) -> u32 {
    if rgba == 0 {
        default
    } else {
        rgba
    }
}

#[derive(Debug, Default)]
struct Trades {
    list: Vec<Trade>,
    labels: String,
}

/// Buffers filled and emptied by every paint, that keep their allocations.
#[derive(Debug, Default)]
struct Scratch {
    /// Triangles of markers, by color: buy, sell, loss, even, profit.
    marks: [Vec<[f32; 2]>; 5],
    /// Move, line, line, close: the verbs of triangles.
    verbs: Vec<PathVerb>,
    /// Ends of the lines from entries to exits, by result: loss, even, profit. Drawn as
    /// paths, which the clip cuts, since a trade may reach past the plot.
    links: [Vec<[f32; 2]>; 3],
    /// Move, line: the verbs of links.
    link_verbs: Vec<PathVerb>,
    lines: Vec<[f32; 4]>,
    text: String,
}

/// What a point of the plot is on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// A label's close or cancel button.
    Button(Grip),
    /// A line that can be dragged, or its label box: its grip, height and price.
    Line(Grip, f32, f64),
    /// A label box of a line that cannot be dragged.
    Label,
    Trade(u32),
}

/// The trading overlay's state.
#[derive(Debug, Default)]
pub(crate) struct Trading {
    book: Book,
    trades: Trades,
    scratch: Scratch,
    /// The cursor the overlay wants at the pointer, if any.
    pub(crate) cursor: Option<Cursor>,
}

fn set_text(to: &mut String, text: &str) {
    to.clear();
    to.push_str(text);
}

/// The color of a sign: −1 loss, 0 even, 1 profit.
fn sign_rgba(palette: &Palette, sign: i32) -> u32 {
    match sign {
        1 => palette.profit,
        -1 => palette.loss,
        _ => palette.axis_text,
    }
}

fn side_rgba(palette: &Palette, side: TradeSide) -> u32 {
    match side {
        TradeSide::Buy => palette.buy,
        TradeSide::Sell => palette.sell,
    }
}

fn text_style(rgba: u32, align: Align) -> TextStyle {
    TextStyle {
        rgba,
        font: FONT,
        size: FONT_SIZE,
        align,
        baseline: Baseline::Middle,
    }
}

/// `price` rounded to `decimals` decimals.
fn round_price(price: f64, decimals: u8) -> f64 {
    let mut scale = 1.0;
    for _ in 0..decimals {
        scale *= 10.0;
    }
    (price * scale).round() / scale
}

impl Book {
    fn is_empty(&self) -> bool {
        self.orders.is_empty() && self.positions.is_empty()
    }

    fn shown(&self, since_ms: i64) -> bool {
        self.limit.is_none_or(|limit| since_ms <= limit)
    }

    /// Calls `each` with every level shown, in the order they are painted. A level being
    /// dragged is at the drag's price.
    fn levels<'a>(&'a self, palette: &Palette, each: &mut dyn FnMut(Level<'a>)) {
        let mut level = |level: Level<'a>| {
            let price = match self.drag {
                Some(drag) if drag.grip == level.grip => drag.price,
                _ => level.price,
            };
            if price.is_finite() {
                each(Level { price, ..level });
            }
        };
        for order in self.orders.iter().filter(|o| self.shown(o.since_ms)) {
            let style = &order.style;
            let natural = match order.kind {
                OrderKind::TakeProfit => palette.profit,
                _ => side_rgba(palette, order.side),
            };
            let rgba = or_default(style.line_rgba, natural);
            let text = or_default(style.text_rgba, rgba);
            let width = (style.line_width > 0.0).then_some(style.line_width);
            let body = (style.body_rgba != 0).then_some(style.body_rgba);
            let from_ms = (style.flags & ORDER_FROM_SINCE != 0 && order.since_ms != i64::MIN)
                .then_some(order.since_ms);
            let draggable = order.flags & order_flag::DRAGGABLE != 0;
            let grip = |which| Grip {
                owner: Owner::Order,
                id: order.id,
                which,
            };
            if order.price2.is_finite() {
                // The trigger of a stop-limit: a line and a tag, no label.
                level(Level {
                    grip: grip(1),
                    price: order.price2,
                    rgba,
                    dash: Dash::Dotted,
                    width,
                    body,
                    from_ms,
                    draggable,
                    cells: [("", 0); 2],
                    button: false,
                });
            }
            level(Level {
                grip: grip(0),
                price: order.price,
                rgba,
                dash: match (style.dash, order.kind) {
                    (0, _) => Dash::Solid,
                    (1, _) => Dash::Dashed,
                    (2, _) => Dash::Dotted,
                    (_, OrderKind::Limit | OrderKind::StopLimit | OrderKind::TakeProfit) => {
                        Dash::Dashed
                    }
                    (_, OrderKind::Stop) => Dash::Dotted,
                    (_, OrderKind::MarketPending) => Dash::Solid,
                },
                width,
                body,
                from_ms,
                draggable,
                cells: [(&order.label, text), (&order.qty, text)],
                button: order.flags & order_flag::CANCELLABLE != 0,
            });
        }
        for position in self.positions.iter().filter(|p| self.shown(p.since_ms)) {
            let grip = |which| Grip {
                owner: Owner::Position,
                id: position.id,
                which,
            };
            for (which, price, rgba, text, draggable) in [
                (
                    0,
                    position.stop,
                    palette.loss,
                    "SL",
                    position_flag::STOP_DRAGGABLE,
                ),
                (
                    1,
                    position.target,
                    palette.profit,
                    "TP",
                    position_flag::TARGET_DRAGGABLE,
                ),
            ] {
                level(Level {
                    grip: grip(which),
                    price,
                    rgba,
                    dash: Dash::Dashed,
                    width: None,
                    body: None,
                    from_ms: None,
                    draggable: position.flags & draggable != 0,
                    cells: [(text, rgba), ("", 0)],
                    button: false,
                });
            }
            let rgba = side_rgba(palette, position.side);
            level(Level {
                grip: grip(2),
                price: position.price,
                rgba,
                dash: Dash::Solid,
                width: None,
                body: None,
                from_ms: None,
                draggable: false,
                cells: [
                    (&position.qty, rgba),
                    (&position.pnl, sign_rgba(palette, position.sign)),
                ],
                button: position.flags & position_flag::CLOSABLE != 0,
            });
        }
    }

    /// Whether a grip's level still exists.
    fn has(&self, grip: Grip) -> bool {
        match grip.owner {
            Owner::Order => self.orders.iter().any(|o| o.id == grip.id),
            Owner::Position => self.positions.iter().any(|p| p.id == grip.id),
        }
    }

    /// Sets a grip's level to `price`.
    fn place(&mut self, grip: Grip, price: f64) {
        match grip.owner {
            Owner::Order => {
                if let Some(order) = self.orders.iter_mut().find(|o| o.id == grip.id) {
                    *[&mut order.price, &mut order.price2][grip.which.min(1) as usize] = price;
                }
            }
            Owner::Position => {
                if let Some(position) = self.positions.iter_mut().find(|p| p.id == grip.id) {
                    *[&mut position.stop, &mut position.target][grip.which.min(1) as usize] = price;
                }
            }
        }
    }
}

/// The label box of a level with its right edge at `right`: its left edge and the widths
/// of its two text cells and its button. Its left edge is `right` when it has none.
fn label_box(measure: &mut dyn Measure, level: &Level<'_>, right: f32) -> (f32, [f32; 3]) {
    let mut widths = [0.0; 3];
    for (width, (text, _)) in widths.iter_mut().zip(level.cells) {
        if !text.is_empty() {
            *width = measure.width(text) + 2.0 * CELL_PAD;
        }
    }
    if level.button {
        widths[2] = BOX_HEIGHT;
    }
    (right - widths.iter().sum::<f32>(), widths)
}

/// Where everything is painted: the main pane, its plot and the frame's colors.
struct Place<'a> {
    pane: u32,
    plot: Plot,
    layout: Layout,
    palette: &'a Palette,
    decimals: u8,
    /// Whether the main price axis is on the left of the plot.
    axis_left: bool,
}

impl Place<'_> {
    /// Height of a level's line in the drawing area, on the device pixel grid. `None`
    /// when it is outside the main pane.
    fn line_y(&self, view: &ChartView<'_>, price: f64) -> Option<f32> {
        let y = view.y(self.pane, price);
        if !y.is_finite() {
            return None;
        }
        self.plot.horizontal(f64::from(y - self.plot.y0()))
    }

    /// The right edge of the label boxes.
    fn box_right(&self) -> f32 {
        self.plot.x1() - BOX_MARGIN
    }

    /// Paints the levels for which `wanted` holds: lines and labels clipped to the plot,
    /// then their tags on the right axis.
    fn paint_levels(
        &self,
        book: &Book,
        view: &ChartView<'_>,
        measure: &mut dyn Measure,
        display: &mut nxt_protocol::DisplayList,
        scratch: &mut Scratch,
        wanted: &dyn Fn(Grip) -> bool,
    ) {
        let plot = self.plot;
        let width = plot.line_width();
        let right = self.box_right();
        let half = BOX_HEIGHT / 2.0;
        let background = self.palette.background;
        display.clip_set(plot.x0(), plot.y0(), px(plot.width()), px(plot.height()));
        book.levels(self.palette, &mut |level| {
            let Some(y) = self
                .line_y(view, level.price)
                .filter(|_| wanted(level.grip))
            else {
                return;
            };
            let line_width = level.width.unwrap_or(width);
            // A time the view cannot place (NaN) starts the line at the left edge.
            let start = level
                .from_ms
                .map(|ms| view.x(ms))
                .filter(|x| x.is_finite())
                .map_or(plot.x0(), |x| x.clamped(plot.x0(), right));
            display.lines(level.rgba, line_width, level.dash, &[[start, y, right, y]]);
            let (x0, widths) = label_box(measure, &level, right);
            if x0 >= right || x0 < plot.x0() || plot.height() < f64::from(BOX_HEIGHT) {
                // No label, or no room for it: the line runs to the edge.
                display.lines(
                    level.rgba,
                    line_width,
                    level.dash,
                    &[[right, y, plot.x1(), y]],
                );
                return;
            }
            // Kept inside the pane, as the tags are.
            let top = (y - half).clamped(plot.y0(), plot.y1() - BOX_HEIGHT);
            let (y, bottom) = (top + half, top + BOX_HEIGHT);
            display.rect_batch(
                level.body.unwrap_or(background),
                &[[x0, top, right - x0, BOX_HEIGHT]],
            );
            let lines = &mut scratch.lines;
            lines.clear();
            lines.extend([
                [x0, top, right, top],
                [x0, bottom, right, bottom],
                [x0, top, x0, bottom],
                [right, top, right, bottom],
            ]);
            let mut x = x0;
            for (k, w) in widths.into_iter().enumerate() {
                if w <= 0.0 {
                    continue;
                }
                if x > x0 {
                    lines.push([x, top, x, bottom]);
                }
                let (text, rgba) = level.cells.get(k).copied().unwrap_or((CLOSE, level.rgba));
                display.text(text_style(rgba, Align::Center), x + w / 2.0, y, text);
                x += w;
            }
            display.lines(level.rgba, width, Dash::Solid, lines);
        });
        display.clip_clear();
        // Tags on the main price axis, beside the plot.
        let layout = self.layout;
        let (left, axis, x, align) = if self.axis_left {
            (
                0.0,
                layout.plot_left,
                layout.grid.snap(layout.plot_left - AXIS_PADDING),
                Align::Right,
            )
        } else {
            (
                layout.plot_right(),
                layout.width - layout.plot_right(),
                layout.grid.snap(layout.plot_right() + AXIS_PADDING),
                Align::Left,
            )
        };
        if axis <= 0.0 || plot.height() < f64::from(BOX_HEIGHT) {
            return;
        }
        let (left, x) = (px(left), px(x));
        book.levels(self.palette, &mut |level| {
            let Some(y) = self
                .line_y(view, level.price)
                .filter(|_| wanted(level.grip))
            else {
                return;
            };
            let top = (y - half).clamped(plot.y0(), plot.y1() - BOX_HEIGHT);
            display.rect_batch(level.rgba, &[[left, top, px(axis), BOX_HEIGHT]]);
            let text = &mut scratch.text;
            text.clear();
            format_price(text, level.price, self.decimals);
            display.text(
                text_style(self.palette.last_label_text, align),
                x,
                top + half,
                text,
            );
        });
    }

    /// What the point `at` is on: the topmost level's button, line or label, or else the
    /// last trade whose marker holds it.
    fn hit(
        &self,
        book: &Book,
        trades: &Trades,
        view: &ChartView<'_>,
        measure: &mut dyn Measure,
        at: [f32; 2],
    ) -> Option<Hit> {
        let right = self.box_right();
        let mut found = None;
        book.levels(self.palette, &mut |level| {
            let Some(y) = self.line_y(view, level.price) else {
                return;
            };
            let (x0, widths) = label_box(measure, &level, right);
            let room = self.plot.height() >= f64::from(BOX_HEIGHT);
            let top = if room {
                (y - BOX_HEIGHT / 2.0).clamped(self.plot.y0(), self.plot.y1() - BOX_HEIGHT)
            } else {
                y
            };
            let in_box = room
                && x0 < right
                && x0 >= self.plot.x0()
                && at[0] >= x0
                && at[0] <= right
                && at[1] >= top
                && at[1] <= top + BOX_HEIGHT;
            let line = if level.draggable {
                Some(Hit::Line(level.grip, y, level.price))
            } else if in_box {
                Some(Hit::Label)
            } else {
                None
            };
            if level.button && in_box && at[0] >= right - widths[2] {
                found = Some(Hit::Button(level.grip));
            } else if in_box || (at[1] - y).abs() <= GRAB {
                found = line.or(found);
            }
        });
        if found.is_some() {
            return found;
        }
        let limit = book.limit;
        let (from, to) = (view.time(at[0] - MARK), view.time(at[0] + MARK));
        trades
            .list
            .iter()
            .enumerate()
            .rev()
            .find(|(_, trade)| {
                if limit.is_some_and(|limit| trade.entry_ms > limit)
                    || trade.entry_ms < from
                    || trade.entry_ms > to
                {
                    return false;
                }
                let (x, y) = (view.x(trade.entry_ms), view.y(self.pane, trade.entry_price));
                let dy = match trade.side {
                    TradeSide::Buy => at[1] - y,
                    TradeSide::Sell => y - at[1],
                };
                (at[0] - x).abs() <= MARK && (-1.0..=MARK + 1.0).contains(&dy)
            })
            .map(|(index, _)| Hit::Trade(index as u32))
    }

    /// Paints the trades: dashed lines from entries to exits, then the markers, then the
    /// labels when the bars are far enough apart.
    fn paint_trades(
        &self,
        trades: &Trades,
        limit: Option<i64>,
        view: &ChartView<'_>,
        display: &mut nxt_protocol::DisplayList,
        scratch: &mut Scratch,
        bar_spacing: f64,
    ) {
        if trades.list.is_empty() {
            return;
        }
        let plot = self.plot;
        let palette = self.palette;
        let (left, right) = (plot.x0() - MARK, plot.x1() + MARK);
        for marks in &mut scratch.marks {
            marks.clear();
        }
        for links in &mut scratch.links {
            links.clear();
        }
        let labels = bar_spacing >= LABEL_SPACING;
        let before = |ms: i64| limit.is_none_or(|limit| ms <= limit);
        let triangle = |marks: &mut Vec<[f32; 2]>, x: f32, y: f32, up: bool| {
            let base = if up { y + MARK } else { y - MARK };
            marks.extend([[x, y], [x + MARK, base], [x - MARK, base]]);
        };
        // Trades outside the times in view are passed over without placing them.
        let (from, to) = (view.time(left), view.time(right));
        display.clip_set(plot.x0(), plot.y0(), px(plot.width()), px(plot.height()));
        for trade in trades.list.iter().filter(|t| before(t.entry_ms)) {
            let closed = trade.closed && before(trade.exit_ms);
            let end = if closed {
                trade.exit_ms
            } else {
                trade.entry_ms
            };
            if end < from || trade.entry_ms > to {
                continue;
            }
            let (x, y) = (view.x(trade.entry_ms), view.y(self.pane, trade.entry_price));
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let exit = closed
                .then(|| (view.x(trade.exit_ms), view.y(self.pane, trade.exit_price)))
                .filter(|(x, y)| x.is_finite() && y.is_finite());
            let (low, high) = exit.map_or((x, x), |(x1, _)| (x.min(x1), x.max(x1)));
            if high < left || low > right {
                continue;
            }
            let buy = trade.side == TradeSide::Buy;
            triangle(&mut scratch.marks[usize::from(!buy)], x, y, buy);
            let result = (trade.result.clamp(-1, 1) + 1) as usize;
            if let Some((x1, y1)) = exit {
                scratch.links[result].extend([[x, y], [x1, y1]]);
                triangle(&mut scratch.marks[2 + result], x1, y1, !buy);
            }
            let (from, to) = (trade.label.0 as usize, trade.label.1 as usize);
            if labels && to > from {
                let below = if buy { MARK + 8.0 } else { -MARK - 8.0 };
                display.text(
                    text_style(palette.axis_text, Align::Center),
                    x,
                    y + below,
                    trades.labels.get(from..to).unwrap_or(""),
                );
            }
        }
        let width = plot.line_width();
        for (links, sign) in scratch.links.iter().zip(-1..) {
            let count = links.len();
            while scratch.link_verbs.len() < count {
                scratch.link_verbs.extend([PathVerb::Move, PathVerb::Line]);
            }
            if count > 0 {
                let verbs = &scratch.link_verbs[..count];
                display.path(
                    0,
                    sign_rgba(palette, sign),
                    width,
                    Dash::Dashed,
                    verbs,
                    links,
                );
            }
        }
        let rgba = [
            palette.buy,
            palette.sell,
            palette.loss,
            palette.axis_text,
            palette.profit,
        ];
        for (marks, rgba) in scratch.marks.iter().zip(rgba) {
            let count = marks.len() / 3 * 4;
            if count == 0 {
                continue;
            }
            while scratch.verbs.len() < count {
                scratch.verbs.extend([
                    PathVerb::Move,
                    PathVerb::Line,
                    PathVerb::Line,
                    PathVerb::Close,
                ]);
            }
            display.path(rgba, 0, 0.0, Dash::Solid, &scratch.verbs[..count], marks);
        }
        display.clip_clear();
    }
}

impl Trading {
    fn is_empty(&self) -> bool {
        self.book.is_empty() && self.trades.list.is_empty()
    }

    /// Whether a line is being dragged.
    pub(crate) fn dragging(&self) -> bool {
        self.book.drag.is_some()
    }

    /// Sets the replay's cursor. Returns whether something shown changed.
    pub(crate) fn set_limit(&mut self, limit: Option<i64>) -> bool {
        let changed = self.book.limit != limit;
        self.book.limit = limit;
        changed && !self.is_empty()
    }

    /// Applies one trading command. Returns whether the drawings changed.
    fn command(&mut self, command: &Command<'_>) -> bool {
        let book = &mut self.book;
        match command {
            Command::SetOrderLine(line) => {
                let at = book.orders.iter().position(|o| o.id == line.id);
                let order = match at {
                    Some(at) => &mut book.orders[at],
                    None if book.orders.len() < MAX_TRADING_LINES => {
                        book.orders.push(Order {
                            id: line.id,
                            side: line.side,
                            kind: line.kind,
                            flags: 0,
                            price: 0.0,
                            price2: f64::NAN,
                            since_ms: 0,
                            qty: String::new(),
                            label: String::new(),
                            style: OrderStyle::DEFAULT,
                        });
                        book.orders.last_mut().expect("just pushed")
                    }
                    None => return false,
                };
                order.side = line.side;
                order.kind = line.kind;
                order.flags = line.flags;
                order.price = line.price;
                order.price2 = line.price2.unwrap_or(f64::NAN);
                order.since_ms = line.since_ms;
                set_text(&mut order.qty, line.qty);
                set_text(&mut order.label, line.label);
                order.style = line.style.unwrap_or(OrderStyle::DEFAULT);
            }
            Command::SetPositionLine(line) => {
                let at = book.positions.iter().position(|p| p.id == line.id);
                let position = match at {
                    Some(at) => &mut book.positions[at],
                    None if book.positions.len() < MAX_TRADING_LINES => {
                        book.positions.push(Position {
                            id: line.id,
                            side: line.side,
                            flags: 0,
                            sign: 0,
                            price: 0.0,
                            stop: f64::NAN,
                            target: f64::NAN,
                            since_ms: 0,
                            qty: String::new(),
                            pnl: String::new(),
                        });
                        book.positions.last_mut().expect("just pushed")
                    }
                    None => return false,
                };
                position.side = line.side;
                position.flags = line.flags;
                position.sign = line.pnl_sign;
                position.price = line.price;
                position.stop = line.stop.unwrap_or(f64::NAN);
                position.target = line.target.unwrap_or(f64::NAN);
                position.since_ms = line.since_ms;
                set_text(&mut position.qty, line.qty);
                set_text(&mut position.pnl, line.pnl);
            }
            Command::RemoveOrderLine { id } => book.orders.retain(|o| o.id != *id),
            Command::RemovePositionLine { id } => book.positions.retain(|p| p.id != *id),
            Command::SetTrades { append, trades } => {
                let list = &mut self.trades;
                if !append {
                    list.list.clear();
                    list.labels.clear();
                }
                let room = (MAX_TRADES as usize).saturating_sub(list.list.len());
                for trade in trades.iter().take(room) {
                    let from = list.labels.len() as u32;
                    list.labels.push_str(trade.label);
                    let (exit_ms, exit_price) = trade.exit.unwrap_or((0, f64::NAN));
                    list.list.push(Trade {
                        entry_ms: trade.entry_ms,
                        entry_price: trade.entry_price,
                        exit_ms,
                        exit_price,
                        closed: trade.exit.is_some(),
                        side: trade.side,
                        result: trade.result,
                        label: (from, list.labels.len() as u32),
                    });
                }
            }
            Command::ClearTrading { scope } => {
                if scope & trading_scope::ORDERS != 0 {
                    book.orders.clear();
                }
                if scope & trading_scope::POSITIONS != 0 {
                    book.positions.clear();
                }
                if scope & trading_scope::TRADES != 0 {
                    self.trades.list.clear();
                    self.trades.labels.clear();
                }
            }
            _ => return false,
        }
        // A drag whose line went ends without an event: the host removed it.
        if let Some(drag) = self.book.drag {
            if !self.book.has(drag.grip) {
                self.book.drag = None;
            }
        }
        true
    }
}

/// Runs `$body` with `$view`, the chart view, `$place`, where the overlay is painted, and
/// the trading overlay, the text cache, the pending events and the display list borrowed
/// from the engine.
macro_rules! with_trading {
    ($engine:expr, |$view:ident, $place:ident, $trading:ident, $text:ident, $pending:ident, $display:ident, $spacing:ident| $body:expr) => {{
        let plot = $engine.pane_plot(0);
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
            palette,
            axis_left,
            trading: $trading,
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
        let $spacing = time.bar_spacing();
        let $place = Place {
            pane: panes[0].id,
            plot,
            layout: *layout,
            palette,
            decimals: *price_decimals,
            axis_left: *axis_left,
        };
        let $view = ChartView::new(series, time, panes, layout, sources, *price_decimals);
        $body
    }};
}

impl Engine {
    /// Applies a trading command.
    pub(crate) fn trading_command(&mut self, command: &Command<'_>) {
        let dragging = self.trading.dragging();
        if self.trading.command(command) {
            self.dirty[DRAWINGS] = true;
            self.dirty[OVERLAY] |= dragging;
        }
    }

    /// Paints the trading overlay: in the drawings layer every level but the one dragged,
    /// and the trades; in the overlay the level dragged.
    pub(crate) fn paint_trading(&mut self, overlay: bool) {
        let dragged = self.trading.book.drag.map(|d| d.grip);
        if self.trading.is_empty() || (overlay && !self.trading.dragging()) {
            return;
        }
        let layer = if overlay { OVERLAY } else { DRAWINGS };
        with_trading!(self, |view,
                             place,
                             trading,
                             text,
                             pending,
                             display,
                             spacing| {
            let mut measure = Measurer {
                text,
                events: pending,
                layer,
            };
            let Trading {
                book,
                trades,
                scratch,
                ..
            } = trading;
            if !overlay {
                place.paint_trades(trades, book.limit, &view, display, scratch, spacing);
            }
            place.paint_levels(book, &view, &mut measure, display, scratch, &|grip| {
                (Some(grip) == dragged) == overlay
            });
        });
    }

    /// Offers a pointer event to the trading overlay. Returns whether it used it: then
    /// nothing else sees it.
    ///
    /// A press with a cursor tool on a label's button sends its click; on a line that can
    /// be dragged, or its label, it starts a drag that takes every event of the pointer
    /// until it is released or cancelled. A press during a drag ends it first, as a
    /// release would. A press on a trade's marker sends TradeClicked and is not
    /// used. Moves without a drag only choose the cursor.
    pub(crate) fn trading_pointer(&mut self, pointer: &Pointer) -> bool {
        if let Some(drag) = self.trading.book.drag {
            if pointer.kind != PointerKind::Down {
                self.trading_drag(pointer);
                return true;
            }
            // A press during a drag: the release was lost. The drag ends where it is and
            // the press is handled as any other.
            self.trading_drop(drag, drag.price, DragPhase::Done);
        }
        self.trading.cursor = None;
        let (x, y) = (f64::from(pointer.x), f64::from(pointer.y));
        let pressed = match pointer.kind {
            PointerKind::Down => pointer.buttons == 0 || pointer.buttons & PRIMARY != 0,
            PointerKind::Move => false,
            _ => return false,
        };
        if self.trading.is_empty()
            || self.drawings.tool() >= FIRST_DRAWING_TOOL
            || self.drawings.busy()
            || self.input_dragging()
            || !self.layout.in_plot(x, y)
            || (pointer.kind == PointerKind::Down && !pressed)
        {
            return false;
        }
        let at = [pointer.x, pointer.y];
        let hit = with_trading!(self, |view,
                                       place,
                                       trading,
                                       text,
                                       _pending,
                                       _display,
                                       _spacing| {
            let mut measure = QuietMeasurer { text };
            place.hit(&trading.book, &trading.trades, &view, &mut measure, at)
        });
        let Some(hit) = hit else {
            return false;
        };
        if !pressed {
            self.trading.cursor = Some(match hit {
                Hit::Line(..) => Cursor::ResizeVertical,
                Hit::Label => Cursor::Default,
                Hit::Button(_) | Hit::Trade(_) => Cursor::Pointer,
            });
            return false;
        }
        match hit {
            Hit::Button(grip) => match grip.owner {
                Owner::Order => self.pending.order_cancel_clicked(grip.id),
                Owner::Position => self.pending.position_close_clicked(grip.id),
            },
            Hit::Line(grip, line, price) => {
                self.trading.book.drag = Some(Drag {
                    grip,
                    pointer_id: pointer.pointer_id,
                    offset: pointer.y - line,
                    from: price,
                    price,
                });
                self.trading.cursor = Some(Cursor::ResizeVertical);
                self.dirty[DRAWINGS] = true;
                self.dirty[OVERLAY] = true;
            }
            Hit::Label => {}
            Hit::Trade(index) => {
                self.pending.trade_clicked(index);
                return false;
            }
        }
        true
    }

    /// A pointer event during a drag of a line.
    fn trading_drag(&mut self, pointer: &Pointer) {
        let Some(drag) = self.trading.book.drag else {
            return;
        };
        if pointer.pointer_id != drag.pointer_id {
            return;
        }
        match pointer.kind {
            PointerKind::Move | PointerKind::Up => {
                let y = pointer.y - drag.offset;
                let decimals = self.price_decimals;
                let price =
                    with_trading!(self, |view,
                                         place,
                                         _trading,
                                         _text,
                                         _pending,
                                         _display,
                                         _spacing| {
                        round_price(view.price(place.pane, y), decimals)
                    });
                if pointer.kind == PointerKind::Up {
                    self.trading_drop(drag, price, DragPhase::Done);
                } else if price != drag.price && price.is_finite() {
                    self.trading.book.drag = Some(Drag { price, ..drag });
                    self.dragged_event(drag.grip, price, DragPhase::Moving);
                    self.dirty[OVERLAY] = true;
                }
            }
            PointerKind::Cancel => self.trading_cancel(),
            _ => {}
        }
    }

    /// Ends a drag: the level stays at `price` and the host is told.
    fn trading_drop(&mut self, drag: Drag, price: f64, phase: DragPhase) {
        let price = if price.is_finite() { price } else { drag.price };
        self.trading.book.drag = None;
        self.trading.book.place(drag.grip, price);
        self.trading.cursor = None;
        self.dragged_event(drag.grip, price, phase);
        self.dirty[DRAWINGS] = true;
        self.dirty[OVERLAY] = true;
    }

    /// Cancels a drag: the level goes back to where it was.
    pub(crate) fn trading_cancel(&mut self) {
        if let Some(drag) = self.trading.book.drag {
            self.trading_drop(drag, drag.from, DragPhase::Cancelled);
        }
    }

    fn dragged_event(&mut self, grip: Grip, price: f64, phase: DragPhase) {
        let events: &mut EventList = &mut self.pending;
        match grip.owner {
            Owner::Order => events.order_line_dragged(grip.id, grip.which, price, phase),
            Owner::Position => events.position_level_dragged(grip.id, grip.which, price, phase),
        }
    }
}
