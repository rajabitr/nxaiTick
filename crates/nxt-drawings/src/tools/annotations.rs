//! Annotations: text, notes, callouts, labels, arrows, flags and icons.

use nxt_protocol::{Align, Baseline, PropKey};

use super::{id, Build, Count, TextBox, Tool};
use crate::geom::{add, length, scale, sub, Rect, Stroke, P};
use crate::style::Style;

const TEXT: [PropKey; 6] = [
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
    PropKey::BackgroundColor,
    PropKey::BorderColor,
];

/// Text in a box with a marker or a pointer in `line_color`.
const NOTE: [PropKey; 7] = [
    PropKey::LineColor,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
    PropKey::TextAlign,
    PropKey::BackgroundColor,
    PropKey::BorderColor,
];

const PRICE_LABEL: [PropKey; 3] = [PropKey::LineColor, PropKey::TextColor, PropKey::FontSize];

const PRICE_NOTE: [PropKey; 5] = [
    PropKey::LineColor,
    PropKey::LineWidth,
    PropKey::LineDash,
    PropKey::TextColor,
    PropKey::FontSize,
];

const MARK: [PropKey; 4] = [
    PropKey::FillColor,
    PropKey::Text,
    PropKey::TextColor,
    PropKey::FontSize,
];

const FLAG: [PropKey; 1] = [PropKey::FillColor];

const ICON: [PropKey; 3] = [PropKey::Icon, PropKey::FillColor, PropKey::FontSize];

const GREEN: u32 = 0x0898_81FF;
const RED: u32 = 0xF236_45FF;
const PANEL: u32 = 0x1E22_2DF2;
const WHITE: u32 = 0xFFFF_FFFF;

fn text_defaults(style: &mut Style) {
    style.text = "Text".into();
}

fn note_defaults(style: &mut Style) {
    style.text = "Note".into();
    style.background_color = PANEL;
    style.border_color = style.line_color;
}

fn signpost_defaults(style: &mut Style) {
    style.text = "Signpost".into();
    style.background_color = style.line_color;
    style.text_color = WHITE;
    style.text_align = 1;
}

fn callout_defaults(style: &mut Style) {
    style.text = "Callout".into();
    style.background_color = PANEL;
    style.border_color = style.line_color;
}

fn balloon_defaults(style: &mut Style) {
    style.text = "Comment".into();
    style.background_color = 0x2962_FFE6;
    style.text_color = WHITE;
}

fn price_label_defaults(style: &mut Style) {
    style.text_color = WHITE;
    style.font_size = 12.0;
}

fn price_note_defaults(style: &mut Style) {
    style.font_size = 12.0;
    style.line_width = 1.0;
}

fn green(style: &mut Style) {
    style.fill_color = GREEN;
    style.font_size = 12.0;
}

fn red(style: &mut Style) {
    style.fill_color = RED;
    style.font_size = 12.0;
}

fn blue(style: &mut Style) {
    style.fill_color = crate::style::BLUE;
    style.font_size = 12.0;
}

fn flag_defaults(style: &mut Style) {
    style.fill_color = RED;
}

fn icon_defaults(style: &mut Style) {
    style.fill_color = 0xFF98_00FF;
    style.font_size = 24.0;
}

const fn tool(
    id: u32,
    name: &'static str,
    count: usize,
    props: &'static [PropKey],
    defaults: fn(&mut Style),
    build: fn(&mut Build<'_>),
) -> Tool {
    Tool {
        id,
        name,
        count: Count::Exactly(count),
        screen: false,
        props,
        defaults,
        build,
        handles: None,
        drag: None,
    }
}

pub(super) static TOOLS: &[Tool] = &[
    tool(id::TEXT, "text", 1, &TEXT, text_defaults, text),
    Tool {
        screen: true,
        ..tool(
            id::ANCHORED_TEXT,
            "anchored_text",
            1,
            &TEXT,
            text_defaults,
            text,
        )
    },
    tool(id::NOTE, "note", 1, &NOTE, note_defaults, note),
    Tool {
        screen: true,
        ..tool(
            id::ANCHORED_NOTE,
            "anchored_note",
            1,
            &NOTE,
            note_defaults,
            note,
        )
    },
    tool(
        id::SIGNPOST,
        "signpost",
        1,
        &NOTE,
        signpost_defaults,
        signpost,
    ),
    tool(id::CALLOUT, "callout", 2, &NOTE, callout_defaults, callout),
    tool(id::BALLOON, "balloon", 1, &NOTE, balloon_defaults, balloon),
    tool(
        id::PRICE_LABEL,
        "price_label",
        1,
        &PRICE_LABEL,
        price_label_defaults,
        price_label,
    ),
    tool(
        id::PRICE_NOTE,
        "price_note",
        2,
        &PRICE_NOTE,
        price_note_defaults,
        price_note,
    ),
    tool(
        id::ARROW_MARKER,
        "arrow_marker",
        2,
        &MARK,
        blue,
        arrow_marker,
    ),
    tool(id::ARROW_UP, "arrow_up", 1, &MARK, green, arrow_mark),
    tool(id::ARROW_DOWN, "arrow_down", 1, &MARK, red, arrow_mark),
    tool(id::ARROW_LEFT, "arrow_left", 1, &MARK, blue, arrow_mark),
    tool(id::ARROW_RIGHT, "arrow_right", 1, &MARK, blue, arrow_mark),
    tool(id::FLAG, "flag", 1, &FLAG, flag_defaults, flag),
    tool(id::ICON, "icon", 1, &ICON, icon_defaults, icon),
];

/// Text with its top-left corner at the anchor.
fn text(b: &mut Build<'_>) {
    let at = b.at(0);
    b.own_text(at, Align::Left, Baseline::Top, 4.0, 2.0);
}

/// A pin at the anchor with the text in a box above it.
fn note(b: &mut Build<'_>) {
    let at = b.at(0);
    let color = b.style().line_color;
    b.g.ellipse(at, [5.0, 0.0], [0.0, 5.0], color, Stroke::solid(WHITE, 1.5));
    b.own_text(
        [at[0], at[1] - 10.0],
        Align::Center,
        Baseline::Bottom,
        8.0,
        4.0,
    );
}

/// A pole up from the anchor with the text on a sign at its top.
fn signpost(b: &mut Build<'_>) {
    let at = b.at(0);
    let top = [at[0], at[1] - 48.0];
    let color = b.style().line_color;
    b.g.segment(at, top, Stroke::solid(color, 2.0));
    b.g.ellipse(at, [3.0, 0.0], [0.0, 3.0], color, Stroke::NONE);
    b.own_text(top, Align::Center, Baseline::Bottom, 6.0, 4.0);
}

/// A box at the second anchor, pointing at the first.
fn callout(b: &mut Build<'_>) {
    let (target, at) = (b.at(0), b.at(1));
    let (fill, border) = (b.style().background_color, b.style().border_color);
    // The pointer goes under the box: it is moved before the box's pieces below.
    let mark = b.g.pieces.len();
    let r = b.own_text(at, Align::Left, Baseline::Top, 8.0, 4.0);
    let text = b.g.pieces.len() - mark;
    pointer(b, r, target, fill, border);
    b.g.pieces[mark..].rotate_left(text);
}

/// A triangle from the middle of `r` to `target`, `width` wide where it leaves the box.
fn pointer(b: &mut Build<'_>, r: Rect, target: P, fill: u32, border: u32) {
    let c = r.center();
    let d = sub(target, c);
    let len = length(d);
    if len < 1.0 || r.near(target, 0.0) {
        return;
    }
    let n = scale([-d[1], d[0]], 8.0 / len);
    b.g.polyline(
        &[add(c, n), target, sub(c, n)],
        true,
        fill,
        Stroke::solid(border, 1.0),
    );
}

/// A speech balloon above the anchor, its tail ending at the anchor.
fn balloon(b: &mut Build<'_>) {
    let at = b.at(0);
    let fill = b.style().background_color;
    b.g.polyline(
        &[
            at,
            [at[0] - 4.0, at[1] - 14.0],
            [at[0] + 10.0, at[1] - 14.0],
        ],
        true,
        fill,
        Stroke::NONE,
    );
    b.own_text(
        [at[0] - 12.0, at[1] - 12.0],
        Align::Left,
        Baseline::Bottom,
        8.0,
        10.0,
    );
}

/// The price of the anchor in a box that points left at it.
fn price_label(b: &mut Build<'_>) {
    let at = b.at(0);
    let line_color = b.style().line_color;
    let tb = TextBox {
        size: b.style().font_size as f32,
        color: b.style().text_color,
        background: 0,
        border: 0,
        pad: 4.0,
        radius: 0.0,
        align: Align::Left,
    };
    let price = b.shape.drawing.anchors.first().map_or(0.0, |a| a.price);
    // The outline goes under the text: it is moved before the text's pieces below.
    let mark = b.g.pieces.len();
    let origin = [at[0] + 8.0, at[1]];
    let r = b.format_box(
        origin,
        Align::Left,
        Baseline::Middle,
        tb,
        |out, chart, pane| chart.format_price(pane, price, out),
    );
    let text = b.g.pieces.len() - mark;
    b.g.polyline(
        &[
            at,
            [r.x0, r.y0],
            [r.x1 + 2.0, r.y0],
            [r.x1 + 2.0, r.y1],
            [r.x0, r.y1],
        ],
        true,
        line_color,
        Stroke::NONE,
    );
    b.g.pieces[mark..].rotate_left(text);
}

/// A line from a point to a label with the point's price.
fn price_note(b: &mut Build<'_>) {
    let (point, at) = (b.at(0), b.at(1));
    let stroke = b.stroke();
    b.g.segment(point, at, stroke);
    b.g.ellipse(point, [3.0, 0.0], [0.0, 3.0], stroke.rgba, Stroke::NONE);
    let style = b.style();
    let tb = TextBox {
        size: style.font_size as f32,
        color: style.text_color,
        background: PANEL,
        border: style.line_color,
        pad: 4.0,
        radius: 3.0,
        align: Align::Left,
    };
    let price = b.shape.drawing.anchors.first().map_or(0.0, |a| a.price);
    let h = if at[0] >= point[0] {
        Align::Left
    } else {
        Align::Right
    };
    b.format_box(at, h, Baseline::Middle, tb, |out, chart, pane| {
        chart.format_price(pane, price, out)
    });
}

/// Outline of a thick arrow from `tail` to `tip`.
fn thick_arrow(tail: P, tip: P, shaft: f32, head: f32) -> Option<[P; 7]> {
    let d = sub(tip, tail);
    let len = length(d);
    if len < 1.0 {
        return None;
    }
    let u = scale(d, 1.0 / len);
    let n = [-u[1], u[0]];
    let head_len = head.min(len);
    let neck = sub(tip, scale(u, head_len));
    let s = scale(n, shaft / 2.0);
    let h = scale(n, head / 2.0);
    Some([
        add(tail, s),
        add(neck, s),
        add(neck, h),
        tip,
        sub(neck, h),
        sub(neck, s),
        sub(tail, s),
    ])
}

/// The mark's text beyond the tail, away from the tip.
fn mark_text(b: &mut Build<'_>, tail: P, tip: P) {
    let d = sub(tail, tip);
    let (h, v) = if d[1].abs() >= d[0].abs() {
        let v = if d[1] >= 0.0 {
            Baseline::Top
        } else {
            Baseline::Bottom
        };
        (Align::Center, v)
    } else if d[0] >= 0.0 {
        (Align::Left, Baseline::Middle)
    } else {
        (Align::Right, Baseline::Middle)
    };
    let len = length(d).max(1.0);
    let origin = add(tail, scale(d, 4.0 / len));
    let drawing = b.shape.drawing;
    let tb = TextBox {
        background: 0,
        border: 0,
        ..drawing.style.text_box(2.0, 0.0)
    };
    b.text_box(origin, h, v, &drawing.style.text, tb);
}

fn arrow_marker(b: &mut Build<'_>) {
    let (tail, tip) = (b.at(0), b.at(1));
    let fill = b.style().fill_color;
    if let Some(outline) = thick_arrow(tail, tip, 8.0, 20.0) {
        b.g.polyline(&outline, true, fill, Stroke::NONE);
    }
    mark_text(b, tail, tip);
}

/// A short arrow whose tip is at the anchor, pointing the tool's way.
fn arrow_mark(b: &mut Build<'_>) {
    let tip = b.at(0);
    let direction: P = match b.shape.drawing.tool {
        id::ARROW_UP => [0.0, -1.0],
        id::ARROW_DOWN => [0.0, 1.0],
        id::ARROW_LEFT => [-1.0, 0.0],
        _ => [1.0, 0.0],
    };
    let tail = sub(tip, scale(direction, 22.0));
    let fill = b.style().fill_color;
    if let Some(outline) = thick_arrow(tail, tip, 7.0, 16.0) {
        b.g.polyline(&outline, true, fill, Stroke::NONE);
    }
    mark_text(b, tail, tip);
}

fn flag(b: &mut Build<'_>) {
    let at = b.at(0);
    let fill = b.style().fill_color;
    let top = [at[0], at[1] - 28.0];
    b.g.segment(at, top, Stroke::solid(fill, 2.0));
    b.g.begin();
    b.g.move_to(top);
    b.g.cubic_to(
        [top[0] + 6.0, top[1] - 3.0],
        [top[0] + 12.0, top[1] + 3.0],
        [top[0] + 18.0, top[1]],
    );
    b.g.line_to([top[0] + 18.0, top[1] + 12.0]);
    b.g.cubic_to(
        [top[0] + 12.0, top[1] + 15.0],
        [top[0] + 6.0, top[1] + 9.0],
        [top[0], top[1] + 12.0],
    );
    b.g.close();
    b.g.end(fill, Stroke::NONE);
}

/// Points of a five-pointed star of radius 1 around the origin, from the top, clockwise.
const STAR: [P; 10] = [
    [0.0, -1.0],
    [0.224_514, -0.309_017],
    [0.951_057, -0.309_017],
    [0.363_271, 0.118_034],
    [0.587_785, 0.809_017],
    [0.0, 0.381_966],
    [-0.587_785, 0.809_017],
    [-0.363_271, 0.118_034],
    [-0.951_057, -0.309_017],
    [-0.224_514, -0.309_017],
];

/// Number of built-in icons. A larger number picks `icon % ICON_COUNT`.
pub const ICON_COUNT: i64 = 8;

/// A built-in icon centred on the anchor: 0 star, 1 heart, 2 check, 3 cross, 4 circle,
/// 5 square, 6 triangle, 7 diamond.
fn icon(b: &mut Build<'_>) {
    let c = b.at(0);
    let style = &b.shape.drawing.style;
    let (fill, r) = (style.fill_color, style.font_size as f32 / 2.0);
    let at = |x: f32, y: f32| [c[0] + x * r, c[1] + y * r];
    let g = &mut *b.g;
    match style.icon.rem_euclid(ICON_COUNT) {
        0 => {
            let points = STAR.map(|[x, y]| at(x, y));
            g.polyline(&points, true, fill, Stroke::NONE);
        }
        1 => {
            g.begin();
            g.move_to(at(0.0, 0.9));
            g.cubic_to(at(-1.2, 0.0), at(-1.0, -1.1), at(0.0, -0.45));
            g.cubic_to(at(1.0, -1.1), at(1.2, 0.0), at(0.0, 0.9));
            g.close();
            g.end(fill, Stroke::NONE);
        }
        2 => {
            g.begin();
            g.move_to(at(-0.8, 0.0));
            g.line_to(at(-0.25, 0.6));
            g.line_to(at(0.85, -0.6));
            g.end(0, Stroke::solid(fill, (r * 0.35).max(1.0)));
        }
        3 => {
            let stroke = Stroke::solid(fill, (r * 0.35).max(1.0));
            g.segment(at(-0.7, -0.7), at(0.7, 0.7), stroke);
            g.segment(at(-0.7, 0.7), at(0.7, -0.7), stroke);
        }
        4 => g.ellipse(c, [r, 0.0], [0.0, r], fill, Stroke::NONE),
        5 => g.rect(
            Rect {
                x0: c[0] - r * 0.85,
                y0: c[1] - r * 0.85,
                x1: c[0] + r * 0.85,
                y1: c[1] + r * 0.85,
            },
            fill,
            Stroke::NONE,
        ),
        6 => g.polyline(
            &[at(0.0, -1.0), at(0.95, 0.75), at(-0.95, 0.75)],
            true,
            fill,
            Stroke::NONE,
        ),
        _ => g.polyline(
            &[at(0.0, -1.0), at(0.8, 0.0), at(0.0, 1.0), at(-0.8, 0.0)],
            true,
            fill,
            Stroke::NONE,
        ),
    }
}
