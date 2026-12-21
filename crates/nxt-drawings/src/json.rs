//! The saved document: `{"version":1,"drawings":[…]}`, written and read here so every
//! platform saves the same text.
//!
//! A drawing is
//! `{"id":7,"tool":"trend_line","pane":0,"z":0,"locked":false,"hidden":false,
//! "anchors":[{"time":1767225600000,"price":100.5}],"style":{"line_color":"#2962ffff"}}`.
//! Screen-anchored tools write `{"x":0.25,"y":0.5}`, fractions of the plot. Colors are
//! `#rrggbbaa`; a level table is `[{"ratio":0.5,"color":"#…","visible":true,"label":"…"}]`
//! with `label` left out when there is none. A drawing of a tool this version does not
//! know, and a style key it does not know, are kept as they were read and written back.

use core::fmt::Write as _;
use core::ops::Range;

use nxt_protocol::{
    Anchor, Clamp, OwnedValue, PropKey, ValueKind, ALL_DRAWINGS, MAX_LEVELS, MAX_TEXT_LEN,
};

use crate::model::{Drawing, SCREEN_X};
use crate::style::Style;
use crate::tools;

/// The version this code writes and reads.
pub const VERSION: u32 = 1;

/// Deepest nesting of arrays and objects read.
const MAX_DEPTH: usize = 32;

// --- writing ---

/// Writes `s` as a JSON string.
pub fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_color(out: &mut String, rgba: u32) {
    let _ = write!(out, "\"#{rgba:08x}\"");
}

/// Writes a finite number the shortest way that reads back to the same value.
fn write_number(out: &mut String, value: f64) {
    if value == 0.0 {
        out.push('0');
    } else {
        let _ = write!(out, "{value}");
    }
}

fn write_value(out: &mut String, value: &OwnedValue) {
    match value {
        OwnedValue::Color(c) => write_color(out, *c),
        OwnedValue::Number(n) => write_number(out, *n),
        OwnedValue::Integer(i) => {
            let _ = write!(out, "{i}");
        }
        OwnedValue::Boolean(b) => out.push_str(if *b { "true" } else { "false" }),
        OwnedValue::Text(t) => write_string(out, t),
        OwnedValue::Levels(levels) => {
            out.push('[');
            for (i, (ratio, rgba, visible, label)) in levels.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str("{\"ratio\":");
                write_number(out, *ratio);
                out.push_str(",\"color\":");
                write_color(out, *rgba);
                out.push_str(",\"visible\":");
                out.push_str(if *visible { "true" } else { "false" });
                if let Some(label) = label {
                    out.push_str(",\"label\":");
                    write_string(out, label);
                }
                out.push('}');
            }
            out.push(']');
        }
    }
}

/// Writes one drawing of a known tool.
pub fn write_drawing(out: &mut String, d: &Drawing) {
    let Some(tool) = tools::find(d.tool) else {
        return;
    };
    let _ = write!(out, "{{\"id\":{},\"tool\":", d.id);
    write_string(out, tool.name);
    let _ = write!(
        out,
        ",\"pane\":{},\"z\":{},\"locked\":{},\"hidden\":{},",
        d.pane, d.z, d.locked, d.hidden
    );
    if d.unselectable {
        out.push_str("\"selectable\":false,");
    }
    if d.no_undo {
        out.push_str("\"excludeFromUndo\":true,");
    }
    out.push_str("\"anchors\":[");
    for (i, a) in d.anchors.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if tool.screen {
            out.push_str("{\"x\":");
            write_number(out, a.time_ms as f64 / SCREEN_X);
            out.push_str(",\"y\":");
            write_number(out, a.price);
        } else {
            let _ = write!(out, "{{\"time\":{},\"price\":", a.time_ms);
            write_number(out, a.price);
        }
        out.push('}');
    }
    out.push_str("],\"style\":{");
    let mut first = true;
    for key in tool.props {
        if !first {
            out.push(',');
        }
        first = false;
        write_string(out, key.name());
        out.push(':');
        write_value(out, &d.style.get(*key));
    }
    for (key, raw) in &d.extra {
        if !first {
            out.push(',');
        }
        first = false;
        write_string(out, key);
        out.push(':');
        out.push_str(raw);
    }
    out.push_str("}}");
}

/// Writes a whole document: the drawings in paint order, then those of unknown tools.
pub fn write_document<'a>(
    out: &mut String,
    drawings: impl IntoIterator<Item = &'a Drawing>,
    unknown: &[String],
) {
    let _ = write!(out, "{{\"version\":{VERSION},\"drawings\":[");
    let mut first = true;
    for d in drawings.into_iter().filter(|d| !d.no_export) {
        if !first {
            out.push(',');
        }
        first = false;
        write_drawing(out, d);
    }
    for raw in unknown {
        if !first {
            out.push(',');
        }
        first = false;
        out.push_str(raw);
    }
    out.push_str("]}");
}

// --- reading ---

/// A JSON value. Numbers keep their text so a time reads back exactly.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(Range<usize>),
    String(String),
    Array(Vec<Spanned>),
    Object(Vec<(String, Spanned)>),
}

/// A value and where its text is in the document.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    pub value: Json,
    pub span: Range<usize>,
}

/// Why a document was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError(pub &'static str);

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&self) -> &'a [u8] {
        self.text.as_bytes()
    }

    /// The text not read yet. The reader only stops between characters.
    fn rest(&self) -> &'a str {
        // `get` rather than an index: the same check, and the WebAssembly core does not carry
        // the code that formats the panic message of a string index.
        self.text
            .get(self.at..)
            .expect("the reader stops between characters")
    }

    fn skip_space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.bytes().get(self.at) {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.at).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), JsonError> {
        self.skip_space();
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(JsonError("unexpected character"))
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        if self.rest().starts_with(word) {
            self.at += word.len();
            Ok(value)
        } else {
            Err(JsonError("unknown word"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Spanned, JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError("nested too deep"));
        }
        self.skip_space();
        let start = self.at;
        let value = match self.peek().ok_or(JsonError("unexpected end"))? {
            b'n' => self.literal("null", Json::Null)?,
            b't' => self.literal("true", Json::Bool(true))?,
            b'f' => self.literal("false", Json::Bool(false))?,
            b'"' => Json::String(self.string()?),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                self.skip_space();
                if self.peek() == Some(b']') {
                    self.at += 1;
                } else {
                    loop {
                        items.push(self.value(depth + 1)?);
                        self.skip_space();
                        match self.peek() {
                            Some(b',') => self.at += 1,
                            Some(b']') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(JsonError("expected , or ]")),
                        }
                    }
                }
                Json::Array(items)
            }
            b'{' => {
                self.at += 1;
                let mut members = Vec::new();
                self.skip_space();
                if self.peek() == Some(b'}') {
                    self.at += 1;
                } else {
                    loop {
                        self.skip_space();
                        if self.peek() != Some(b'"') {
                            return Err(JsonError("expected a key"));
                        }
                        let key = self.string()?;
                        self.expect(b':')?;
                        let value = self.value(depth + 1)?;
                        members.push((key, value));
                        self.skip_space();
                        match self.peek() {
                            Some(b',') => self.at += 1,
                            Some(b'}') => {
                                self.at += 1;
                                break;
                            }
                            _ => return Err(JsonError("expected , or }")),
                        }
                    }
                }
                Json::Object(members)
            }
            b'-' | b'0'..=b'9' => self.number()?,
            _ => return Err(JsonError("unexpected character")),
        };
        Ok(Spanned {
            value,
            span: start..self.at,
        })
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.at;
        let digits = |r: &mut Self| {
            let from = r.at;
            while let Some(b'0'..=b'9') = r.peek() {
                r.at += 1;
            }
            r.at > from
        };
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        if !digits(self) {
            return Err(JsonError("bad number"));
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if !digits(self) {
                return Err(JsonError("bad number"));
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.at += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.at += 1;
            }
            if !digits(self) {
                return Err(JsonError("bad number"));
            }
        }
        Ok(Json::Number(start..self.at))
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let text = self
            .text
            .get(self.at..self.at + 4)
            .ok_or(JsonError("bad escape"))?;
        self.at += 4;
        u32::from_str_radix(text, 16).map_err(|_| JsonError("bad escape"))
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = self.rest();
            let stop = rest
                .find(['"', '\\'])
                .ok_or(JsonError("unterminated string"))?;
            let plain = rest.get(..stop).expect("find stops between characters");
            if plain.chars().any(|c| (c as u32) < 0x20) {
                return Err(JsonError("control character in string"));
            }
            out.push_str(plain);
            self.at += stop;
            if self.peek() == Some(b'"') {
                self.at += 1;
                return Ok(out);
            }
            self.at += 1;
            let escape = self.peek().ok_or(JsonError("bad escape"))?;
            self.at += 1;
            match escape {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{8}'),
                b'f' => out.push('\u{c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let mut code = self.hex4()?;
                    if (0xD800..0xDC00).contains(&code) {
                        if !self.rest().starts_with("\\u") {
                            return Err(JsonError("lone surrogate"));
                        }
                        self.at += 2;
                        let low = self.hex4()?;
                        if !(0xDC00..0xE000).contains(&low) {
                            return Err(JsonError("lone surrogate"));
                        }
                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                    }
                    out.push(char::from_u32(code).ok_or(JsonError("lone surrogate"))?);
                }
                _ => return Err(JsonError("bad escape")),
            }
        }
    }
}

/// Reads one JSON value that fills the whole text.
pub fn parse(text: &str) -> Result<Spanned, JsonError> {
    let mut reader = Reader { text, at: 0 };
    let value = reader.value(0)?;
    reader.skip_space();
    if reader.at != text.len() {
        return Err(JsonError("text after the value"));
    }
    Ok(value)
}

/// What a document holds.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Document {
    /// The drawings of known tools, in the order of the document. `seq` is their place.
    pub drawings: Vec<Drawing>,
    /// The raw text of each drawing of a tool this version does not know.
    pub unknown: Vec<String>,
}

fn member<'a>(members: &'a [(String, Spanned)], key: &str) -> Option<&'a Json> {
    members
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| &v.value)
}

/// The text of a span of the parsed `text`.
fn spanned<'a>(text: &'a str, span: &Range<usize>) -> &'a str {
    // `get` rather than an index: the same check, and the WebAssembly core does not carry the
    // code that formats the panic message of a string index.
    text.get(span.clone()).expect("a span of the parsed text")
}

fn number(text: &str, value: &Json) -> Result<f64, JsonError> {
    match value {
        Json::Number(span) => spanned(text, span)
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or(JsonError("number out of range")),
        _ => Err(JsonError("expected a number")),
    }
}

fn integer(text: &str, value: &Json) -> Result<i64, JsonError> {
    match value {
        Json::Number(span) => spanned(text, span)
            .parse::<i64>()
            .map_err(|_| JsonError("expected an integer")),
        _ => Err(JsonError("expected an integer")),
    }
}

fn boolean(value: Option<&Json>, default: bool) -> Result<bool, JsonError> {
    match value {
        None => Ok(default),
        Some(Json::Bool(b)) => Ok(*b),
        Some(_) => Err(JsonError("expected true or false")),
    }
}

fn color(value: &Json) -> Result<u32, JsonError> {
    let Json::String(s) = value else {
        return Err(JsonError("expected a color"));
    };
    let hex = s.strip_prefix('#').ok_or(JsonError("expected a color"))?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(JsonError("expected a color"));
    }
    let n = u32::from_str_radix(hex, 16).map_err(|_| JsonError("expected a color"))?;
    match hex.len() {
        8 => Ok(n),
        6 => Ok((n << 8) | 0xFF),
        _ => Err(JsonError("expected a color")),
    }
}

/// A style value of `kind`, checked as the wire checks it.
fn style_value(text: &str, key: PropKey, value: &Json) -> Result<OwnedValue, JsonError> {
    let bad = JsonError("style value out of range");
    Ok(match key.kind() {
        ValueKind::Color => OwnedValue::Color(color(value)?),
        ValueKind::Number => {
            let n = number(text, value)?;
            if !key.number_valid(n) {
                return Err(bad);
            }
            OwnedValue::Number(n)
        }
        ValueKind::Integer => {
            let i = integer(text, value)?;
            if !key.integer_valid(i) {
                return Err(bad);
            }
            OwnedValue::Integer(i)
        }
        ValueKind::Boolean => OwnedValue::Boolean(boolean(Some(value), false)?),
        ValueKind::String => match value {
            Json::String(s) if s.len() <= MAX_TEXT_LEN as usize => OwnedValue::Text(s.clone()),
            _ => return Err(JsonError("expected a string")),
        },
        ValueKind::Levels => {
            let Json::Array(items) = value else {
                return Err(JsonError("expected a level table"));
            };
            if items.len() > MAX_LEVELS as usize {
                return Err(JsonError("too many levels"));
            }
            let mut levels = Vec::with_capacity(items.len());
            for item in items {
                let Json::Object(m) = &item.value else {
                    return Err(JsonError("expected a level"));
                };
                let ratio = number(text, member(m, "ratio").ok_or(bad.clone())?)?;
                let rgba = color(member(m, "color").ok_or(bad.clone())?)?;
                let visible = boolean(member(m, "visible"), true)?;
                let label = match member(m, "label") {
                    None | Some(Json::Null) => None,
                    Some(Json::String(s)) if s.len() <= MAX_TEXT_LEN as usize => Some(s.clone()),
                    Some(_) => return Err(JsonError("expected a label")),
                };
                levels.push((ratio, rgba, visible, label));
            }
            OwnedValue::Levels(levels)
        }
    })
}

/// Reads a document. Errors in the drawings of known tools fail the whole document, so a
/// document is never half read.
pub fn read_document(text: &str) -> Result<Document, JsonError> {
    let root = parse(text)?;
    let Json::Object(members) = &root.value else {
        return Err(JsonError("expected an object"));
    };
    match member(members, "version") {
        Some(v) if integer(text, v)? == i64::from(VERSION) => {}
        _ => return Err(JsonError("unknown version")),
    }
    let Some(Json::Array(items)) = member(members, "drawings") else {
        return Err(JsonError("expected drawings"));
    };
    let mut doc = Document::default();
    for (seq, item) in items.iter().enumerate() {
        let Json::Object(m) = &item.value else {
            return Err(JsonError("expected a drawing"));
        };
        let Some(Json::String(name)) = member(m, "tool") else {
            return Err(JsonError("expected a tool name"));
        };
        let Some(tool) = tools::by_name(name) else {
            doc.unknown.push(spanned(text, &item.span).to_owned());
            continue;
        };
        let id = integer(text, member(m, "id").ok_or(JsonError("expected an id"))?)?;
        let id = u32::try_from(id)
            .ok()
            .filter(|id| *id != 0 && *id != ALL_DRAWINGS)
            .ok_or(JsonError("bad id"))?;
        let pane = match member(m, "pane") {
            None => 0,
            Some(v) => u32::try_from(integer(text, v)?).map_err(|_| JsonError("bad pane"))?,
        };
        let z = match member(m, "z") {
            None => 0,
            Some(v) => i32::try_from(integer(text, v)?).map_err(|_| JsonError("bad z"))?,
        };
        let Some(Json::Array(points)) = member(m, "anchors") else {
            return Err(JsonError("expected anchors"));
        };
        let mut anchors = Vec::with_capacity(points.len());
        for point in points {
            let Json::Object(p) = &point.value else {
                return Err(JsonError("expected an anchor"));
            };
            let anchor = if tool.screen {
                let x = number(text, member(p, "x").ok_or(JsonError("expected x"))?)?;
                let y = number(text, member(p, "y").ok_or(JsonError("expected y"))?)?;
                Anchor {
                    time_ms: libm::round(x.clamped(0.0, 1.0) * SCREEN_X) as i64,
                    price: y,
                }
            } else {
                Anchor {
                    time_ms: integer(text, member(p, "time").ok_or(JsonError("expected time"))?)?,
                    price: number(text, member(p, "price").ok_or(JsonError("expected price"))?)?,
                }
            };
            anchors.push(anchor);
        }
        if !tool.count.accepts(anchors.len()) {
            return Err(JsonError("wrong number of anchors"));
        }
        let mut style: Style = tool.style();
        let mut extra = Vec::new();
        if let Some(Json::Object(s)) = member(m, "style") {
            for (key, value) in s {
                match PropKey::ALL.iter().find(|k| k.name() == key) {
                    Some(k) if tool.has(*k) => {
                        style.set_owned(*k, &style_value(text, *k, &value.value)?)
                    }
                    _ => extra.push((key.clone(), spanned(text, &value.span).to_owned())),
                }
            }
        }
        doc.drawings.push(Drawing {
            id,
            tool: tool.id,
            pane,
            locked: boolean(member(m, "locked"), false)?,
            hidden: boolean(member(m, "hidden"), false)?,
            unselectable: !boolean(member(m, "selectable"), true)?,
            no_export: false,
            no_undo: boolean(member(m, "excludeFromUndo"), false)?,
            z,
            seq: seq as u64,
            anchors,
            style,
            extra,
        });
    }
    Ok(doc)
}
