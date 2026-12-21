//! Text widths. The core never sees a font: it keeps the widths a host has measured, asks
//! for the ones it lacks through `MeasureText` events and uses an estimate until the answer
//! arrives.
//!
//! A number changes with every pointer move, so its width is never asked for as a whole.
//! Each character a number can be made of is measured once on its own, and the width of a
//! number is the sum of its characters. Any other run of characters (a month name, a
//! letter of the readout) is measured as one string.

use nxt_protocol::EventList;

/// Most widths the cache holds. When one more would be added, all of them are forgotten.
/// A frame starts with room for what it may add, so the cache is also emptied at the start
/// of a frame that finds it nearly full.
pub const CACHE_CAPACITY: usize = 4096;

/// Layers of a frame: base, drawings and overlay.
pub const LAYERS: usize = nxt_protocol::LAYER_COUNT as usize;

/// Room a frame needs in the cache. A frame adds a few dozen widths at most: the
/// characters of numbers, the letters of the readout and the month names on the time axis.
const FRAME_ROOM: usize = 128;

/// The one font role this version draws with: the interface font.
pub const FONT: u8 = 0;

/// The one font size this version draws with, in CSS pixels.
pub const FONT_SIZE: f32 = 12.0;

/// Width of a character that has not been measured, as a fraction of the font size.
pub const ESTIMATE_PER_CHAR: f32 = 0.6;

/// The characters a number is written with. Each is measured on its own.
const GLYPHS: [&str; 17] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ".", ",", "-", "+", "%", ":", " ",
];

/// An empty place in the index, and a glyph whose entry is not known.
const NONE: u32 = u32::MAX;

/// Smallest index, in places. Always a power of two.
const MIN_INDEX_LEN: usize = 64;

/// Position of `c` in [`GLYPHS`], or `None` when a number is not written with it.
#[inline]
fn glyph_index(c: char) -> Option<usize> {
    match c {
        '0'..='9' => Some(c as usize - '0' as usize),
        '.' => Some(10),
        ',' => Some(11),
        '-' => Some(12),
        '+' => Some(13),
        '%' => Some(14),
        ':' => Some(15),
        ' ' => Some(16),
        _ => None,
    }
}

#[derive(Debug)]
struct Entry {
    font: u32,
    size_bits: u32,
    text: String,
    width: f32,
    /// For each layer, the picture of that layer that used this width: the value
    /// `TextCache::pictures` had when it was painted. Zero is "never".
    used: [u32; LAYERS],
}

impl Entry {
    fn is(&self, font: u32, size_bits: u32, text: &str) -> bool {
        self.font == font && self.size_bits == size_bits && self.text == text
    }
}

/// FNV-1a over the three parts of a key. The same on every target.
fn hash(font: u32, size_bits: u32, text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let head = font
        .to_le_bytes()
        .into_iter()
        .chain(size_bits.to_le_bytes());
    for byte in head.chain(text.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The widths the host has measured, by font role, size and string.
#[derive(Debug)]
pub struct TextCache {
    entries: Vec<Entry>,
    /// Open addressing with linear probing: each place holds a position in `entries`, or
    /// [`NONE`]. Its length is a power of two and at least twice `entries.len()`.
    index: Vec<u32>,
    /// Position in `entries` of each of [`GLYPHS`] in the interface font, once looked up.
    glyphs: [u32; GLYPHS.len()],
    /// A number per layer that changes each time the layer is painted. Never zero once the
    /// layer has been painted.
    pictures: [u32; LAYERS],
    /// Whether a width was asked for since [`TextCache::start_frame`].
    asked: bool,
}

impl Default for TextCache {
    fn default() -> Self {
        TextCache {
            entries: Vec::new(),
            index: Vec::new(),
            glyphs: [NONE; GLYPHS.len()],
            pictures: [0; LAYERS],
            asked: false,
        }
    }
}

impl TextCache {
    /// Number of widths held, measured or still asked for.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }

    /// Forgets that anything was asked for. Call before building a frame.
    ///
    /// A cache that is nearly full is emptied here and not in the middle of the frame, so
    /// that a frame never asks for the same string twice.
    pub fn start_frame(&mut self) {
        self.asked = false;
        if self.entries.len() + FRAME_ROOM > CACHE_CAPACITY {
            self.clear();
        }
    }

    /// Forgets every width: when the cache is full, and when the host's text metrics
    /// changed. Every string is asked for again when it is next needed.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.fill(NONE);
        self.glyphs = [NONE; GLYPHS.len()];
    }

    /// Whether a `MeasureText` was written since [`TextCache::start_frame`], which means the
    /// frame was laid out with at least one estimated width.
    pub fn asked(&self) -> bool {
        self.asked
    }

    /// Says that `layer` is about to be painted again: the widths its previous picture used
    /// no longer matter to it.
    pub fn start_layer(&mut self, layer: usize) {
        if let Some(picture) = self.pictures.get_mut(layer) {
            *picture = picture.wrapping_add(1).max(1);
        }
    }

    /// Place of the key in `index`: where it is, or the empty place where it belongs.
    /// `index` must not be empty.
    #[inline]
    fn place(&self, font: u32, size_bits: u32, text: &str) -> usize {
        let mask = self.index.len() - 1;
        let mut at = hash(font, size_bits, text) as usize & mask;
        loop {
            match self.index.get(at).copied() {
                Some(NONE) | None => return at,
                Some(entry) => {
                    let found = self
                        .entries
                        .get(entry as usize)
                        .is_some_and(|entry| entry.is(font, size_bits, text));
                    if found {
                        return at;
                    }
                }
            }
            at = (at + 1) & mask;
        }
    }

    /// Position in `entries` of the key, if it is held.
    fn find(&self, font: u32, size_bits: u32, text: &str) -> Option<usize> {
        if self.index.is_empty() {
            return None;
        }
        let at = self.place(font, size_bits, text);
        match self.index.get(at).copied() {
            Some(NONE) | None => None,
            Some(entry) => Some(entry as usize),
        }
    }

    /// Adds a key that is not held and returns its position in `entries`. A full cache is
    /// emptied first.
    fn insert(&mut self, font: u32, size_bits: u32, text: &str, width: f32) -> usize {
        if self.entries.len() >= CACHE_CAPACITY {
            self.clear();
        }
        if self.index.len() < (self.entries.len() + 1) * 2 {
            self.grow();
        }
        let position = self.entries.len();
        let at = self.place(font, size_bits, text);
        if let Some(place) = self.index.get_mut(at) {
            *place = position as u32;
        }
        self.entries.push(Entry {
            font,
            size_bits,
            text: text.to_owned(),
            width,
            used: [0; LAYERS],
        });
        position
    }

    /// Doubles the index and puts every entry back in it.
    fn grow(&mut self) {
        let len = (self.index.len() * 2).max(MIN_INDEX_LEN);
        self.index.clear();
        self.index.resize(len, NONE);
        for position in 0..self.entries.len() {
            let Some(entry) = self.entries.get(position) else {
                break;
            };
            let at = self.place(entry.font, entry.size_bits, &entry.text);
            if let Some(place) = self.index.get_mut(at) {
                *place = position as u32;
            }
        }
    }

    /// Stores a width the host measured. Returns one flag per layer: whether the last
    /// picture of that layer was laid out with another width for this string, so that it
    /// must be painted again.
    pub fn store(&mut self, font: u32, size: f32, text: &str, width: f32) -> [bool; LAYERS] {
        let size_bits = size.to_bits();
        let Some(position) = self.find(font, size_bits, text) else {
            // Nobody asked for it, or the question was forgotten with the rest of a full
            // cache. Kept all the same: it will be needed again.
            self.insert(font, size_bits, text, width);
            return [false; LAYERS];
        };
        let pictures = self.pictures;
        let Some(entry) = self.entries.get_mut(position) else {
            return [false; LAYERS];
        };
        if entry.width.to_bits() == width.to_bits() {
            return [false; LAYERS];
        }
        entry.width = width;
        [0, 1, 2].map(|layer| entry.used[layer] != 0 && entry.used[layer] == pictures[layer])
    }

    /// Width held at `position`, noted as used by the picture of `layer` being painted.
    fn entry_width(&mut self, layer: usize, position: usize) -> f64 {
        let picture = self.pictures.get(layer).copied().unwrap_or(0);
        match self.entries.get_mut(position) {
            Some(entry) => {
                if let Some(used) = entry.used.get_mut(layer) {
                    *used = picture;
                }
                f64::from(entry.width)
            }
            None => 0.0,
        }
    }

    /// Position of a string of the interface font, added and asked for when it is not held.
    fn position(&mut self, events: &mut EventList, text: &str) -> usize {
        let font = u32::from(FONT);
        let size_bits = FONT_SIZE.to_bits();
        if let Some(position) = self.find(font, size_bits, text) {
            return position;
        }
        let estimate = text.chars().count() as f32 * FONT_SIZE * ESTIMATE_PER_CHAR;
        events.measure_text(font, FONT_SIZE, text);
        self.asked = true;
        self.insert(font, size_bits, text, estimate)
    }

    /// Width of glyph `glyph` of [`GLYPHS`].
    #[inline]
    fn glyph_width(&mut self, events: &mut EventList, layer: usize, glyph: usize) -> f64 {
        let known = self.glyphs.get(glyph).copied().unwrap_or(NONE);
        let position = if known == NONE {
            let text = GLYPHS.get(glyph).copied().unwrap_or(" ");
            let position = self.position(events, text);
            // `position` may have emptied a full cache, which also forgot every glyph.
            if let Some(slot) = self.glyphs.get_mut(glyph) {
                *slot = position as u32;
            }
            position
        } else {
            known as usize
        };
        self.entry_width(layer, position)
    }

    /// Asks for every character a number is written with that is not held yet. After the
    /// answers no number, whatever its digits, needs a measurement.
    pub fn ask_glyphs(&mut self, events: &mut EventList) {
        for glyph in 0..GLYPHS.len() {
            if self.glyphs.get(glyph).copied() == Some(NONE) {
                let text = GLYPHS.get(glyph).copied().unwrap_or(" ");
                let position = self.position(events, text);
                if let Some(slot) = self.glyphs.get_mut(glyph) {
                    *slot = position as u32;
                }
            }
        }
    }

    /// Width of the widest digit.
    pub fn digit_width(&mut self, events: &mut EventList, layer: usize) -> f64 {
        (0..10).fold(0.0, |widest: f64, digit| {
            widest.max(self.glyph_width(events, layer, digit))
        })
    }

    /// Width of `text` in the interface font, in CSS pixels, for a picture of `layer`.
    ///
    /// Characters of numbers are summed one by one; every other run of characters is one
    /// string. What is not held is estimated, and asked for with a `MeasureText` in `events`.
    pub fn width(&mut self, events: &mut EventList, layer: usize, text: &str) -> f64 {
        self.measure(events, layer, text, false)
    }

    /// As [`TextCache::width`], with every digit as wide as the widest one: a width that
    /// does not change when the digits of a number do.
    pub fn steady_width(&mut self, events: &mut EventList, layer: usize, text: &str) -> f64 {
        self.measure(events, layer, text, true)
    }

    fn measure(&mut self, events: &mut EventList, layer: usize, text: &str, steady: bool) -> f64 {
        let digit = if steady {
            self.digit_width(events, layer)
        } else {
            0.0
        };
        let mut total = 0.0;
        // Start of the run of other characters being collected.
        let mut run: Option<usize> = None;
        for (at, c) in text.char_indices() {
            match glyph_index(c) {
                Some(glyph) => {
                    if let Some(start) = run.take() {
                        total += self.string_width(events, layer, text.get(start..at));
                    }
                    total += if steady && glyph < 10 {
                        digit
                    } else {
                        self.glyph_width(events, layer, glyph)
                    };
                }
                None => {
                    run.get_or_insert(at);
                }
            }
        }
        if let Some(start) = run {
            total += self.string_width(events, layer, text.get(start..));
        }
        total
    }

    /// Width of `text` from what is held, with an estimate for what is not, and without
    /// asking for anything or marking a picture: for hit-testing between frames, which must
    /// not ask (the answer would be laid to no frame's account).
    pub fn quiet_width(&self, text: &str) -> f64 {
        let font = u32::from(FONT);
        let size_bits = FONT_SIZE.to_bits();
        let held = |cache: &TextCache, part: &str| {
            cache
                .find(font, size_bits, part)
                .and_then(|position| cache.entries.get(position))
                .map_or(
                    f64::from(part.chars().count() as f32 * FONT_SIZE * ESTIMATE_PER_CHAR),
                    |entry| f64::from(entry.width),
                )
        };
        let mut total = 0.0;
        let mut run: Option<usize> = None;
        for (at, c) in text.char_indices() {
            if glyph_index(c).is_some() {
                if let Some(start) = run.take() {
                    total += held(self, text.get(start..at).unwrap_or(""));
                }
                total += held(self, text.get(at..at + c.len_utf8()).unwrap_or(""));
            } else {
                run.get_or_insert(at);
            }
        }
        if let Some(start) = run {
            total += held(self, text.get(start..).unwrap_or(""));
        }
        total
    }

    fn string_width(&mut self, events: &mut EventList, layer: usize, text: Option<&str>) -> f64 {
        let Some(text) = text else {
            return 0.0;
        };
        let position = self.position(events, text);
        self.entry_width(layer, position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nxt_protocol::{decode_events, Event};

    fn asked(events: &EventList) -> Vec<String> {
        decode_events(events.as_bytes())
            .expect("valid events")
            .into_iter()
            .map(|event| match event {
                Event::MeasureText { font, size, text } => {
                    assert_eq!((font, size), (u32::from(FONT), FONT_SIZE));
                    text
                }
                other => panic!("unexpected event {other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_number_is_asked_for_one_character_at_a_time_and_only_once() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.start_frame();
        let estimate = f64::from(FONT_SIZE * ESTIMATE_PER_CHAR);
        assert_eq!(cache.width(&mut events, 0, "101.5"), 5.0 * estimate);
        assert_eq!(asked(&events), ["1", "0", ".", "5"]);
        assert!(cache.asked());

        events.clear();
        cache.start_frame();
        assert_eq!(cache.width(&mut events, 0, "5.01"), 4.0 * estimate);
        assert_eq!(asked(&events), [] as [&str; 0]);
        assert!(!cache.asked());
    }

    #[test]
    fn every_character_of_a_number_can_be_asked_for_at_once() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.width(&mut events, 0, "1.5");
        events.clear();
        cache.start_frame();
        cache.ask_glyphs(&mut events);
        assert!(cache.asked());
        assert_eq!(
            asked(&events),
            ["0", "2", "3", "4", "6", "7", "8", "9", ",", "-", "+", "%", ":", " "]
        );

        // Nothing is left to ask, for this or for any number.
        events.clear();
        cache.start_frame();
        cache.ask_glyphs(&mut events);
        cache.width(&mut events, 0, "-1,234.50 +6.78% 09:00");
        assert_eq!(asked(&events), [] as [&str; 0]);
        assert!(!cache.asked());

        // Asking uses no width, so an answer makes no layer stale.
        cache.start_layer(0);
        cache.ask_glyphs(&mut events);
        assert_eq!(cache.store(0, FONT_SIZE, "8", 3.0), [false, false, false]);
    }

    #[test]
    fn other_characters_are_asked_for_as_whole_runs() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.width(&mut events, 0, "Vol");
        cache.width(&mut events, 0, "1.5K");
        cache.width(&mut events, 0, "+2 (éa%)");
        assert_eq!(
            asked(&events),
            ["Vol", "1", ".", "5", "K", "+", "2", " ", "(éa", "%", ")"]
        );
    }

    #[test]
    fn a_stored_width_replaces_the_estimate() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.width(&mut events, 0, "12");
        cache.store(0, FONT_SIZE, "1", 5.0);
        cache.store(0, FONT_SIZE, "2", 6.5);
        assert_eq!(cache.width(&mut events, 0, "1221"), 23.0);
        // The other eight digits are still estimates, and wider.
        let estimate = f64::from(FONT_SIZE * ESTIMATE_PER_CHAR);
        assert_eq!(cache.steady_width(&mut events, 0, "12"), 2.0 * estimate);
    }

    #[test]
    fn a_steady_width_counts_every_digit_as_the_widest() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        for (digit, width) in ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
            .iter()
            .zip([6.0, 4.0, 6.0, 6.0, 6.5, 6.0, 6.0, 5.5, 6.0, 6.0])
        {
            cache.store(0, FONT_SIZE, digit, width);
        }
        cache.store(0, FONT_SIZE, ".", 3.0);
        cache.store(0, FONT_SIZE, "-", 4.0);
        assert_eq!(cache.width(&mut events, 0, "-11.7"), 4.0 + 8.0 + 3.0 + 5.5);
        assert_eq!(
            cache.steady_width(&mut events, 0, "-11.7"),
            4.0 + 3.0 + 3.0 * 6.5
        );
        assert_eq!(asked(&events), [] as [&str; 0]);
    }

    #[test]
    fn storing_tells_which_layers_used_the_old_width() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.start_layer(0);
        cache.width(&mut events, 0, "Jan");
        cache.start_layer(1);
        cache.width(&mut events, 1, "Vol");

        assert_eq!(cache.store(0, FONT_SIZE, "Jan", 20.0), [true, false, false]);
        assert_eq!(cache.store(0, FONT_SIZE, "Vol", 19.0), [false, true, false]);
        // The same width again changes nothing.
        assert_eq!(
            cache.store(0, FONT_SIZE, "Jan", 20.0),
            [false, false, false]
        );
        // A string nobody used, a string in another size, a string in another font.
        assert_eq!(
            cache.store(0, FONT_SIZE, "Feb", 20.0),
            [false, false, false]
        );
        assert_eq!(cache.store(0, 11.0, "Jan", 18.0), [false, false, false]);
        assert_eq!(
            cache.store(1, FONT_SIZE, "Jan", 18.0),
            [false, false, false]
        );

        // Once the layer is painted again without the string, its width no longer matters.
        cache.start_layer(0);
        assert_eq!(
            cache.store(0, FONT_SIZE, "Jan", 21.0),
            [false, false, false]
        );
        cache.width(&mut events, 0, "Jan");
        assert_eq!(cache.store(0, FONT_SIZE, "Jan", 22.0), [true, false, false]);
    }

    #[test]
    fn a_full_cache_is_emptied_and_asks_again() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        cache.width(&mut events, 0, "7");
        cache.store(0, FONT_SIZE, "7", 9.0);
        let mut name = String::new();
        for n in 1..CACHE_CAPACITY {
            name.clear();
            name.push('s');
            name.push_str(&n.to_string());
            cache.store(0, FONT_SIZE, &name, 1.0);
            assert_eq!(cache.len(), n + 1);
        }
        assert_eq!(cache.len(), CACHE_CAPACITY);
        events.clear();
        assert_eq!(cache.width(&mut events, 0, "7"), 9.0);
        assert_eq!(asked(&events), [] as [&str; 0]);

        // One more does not fit: everything goes, the new one stays.
        cache.store(0, FONT_SIZE, "one more", 3.0);
        assert_eq!(cache.len(), 1);
        let estimate = f64::from(FONT_SIZE * ESTIMATE_PER_CHAR);
        assert_eq!(cache.width(&mut events, 0, "7"), estimate);
        assert_eq!(asked(&events), ["7"]);
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn a_nearly_full_cache_is_emptied_before_a_frame_and_not_during_it() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        let mut name = String::new();
        // At most `upto` stores, so a cache that does not grow fails instead of hanging.
        let mut fill = |cache: &mut TextCache, upto: usize| {
            for _ in 0..upto {
                if cache.len() >= upto {
                    break;
                }
                name.clear();
                name.push('s');
                name.push_str(&cache.len().to_string());
                cache.store(0, FONT_SIZE, &name, 1.0);
            }
            assert_eq!(cache.len(), upto, "the cache did not grow to {upto}");
        };
        fill(&mut cache, CACHE_CAPACITY - FRAME_ROOM);
        cache.start_frame();
        assert_eq!(cache.len(), CACHE_CAPACITY - FRAME_ROOM);
        fill(&mut cache, CACHE_CAPACITY - FRAME_ROOM + 1);
        cache.start_frame();
        assert_eq!(cache.len(), 0);
        cache.width(&mut events, 0, "Jan");
        assert_eq!(asked(&events), ["Jan"]);
    }

    #[test]
    fn keys_that_differ_in_one_part_are_different() {
        let mut cache = TextCache::default();
        cache.store(0, 12.0, "a", 1.0);
        cache.store(1, 12.0, "a", 2.0);
        cache.store(0, 12.5, "a", 3.0);
        cache.store(0, 12.0, "b", 4.0);
        cache.store(0, 12.0, "", 5.0);
        assert_eq!(cache.len(), 5);
        let mut events = EventList::new();
        assert_eq!(cache.width(&mut events, 0, "a"), 1.0);
        assert_eq!(cache.width(&mut events, 0, "b"), 4.0);
        assert_eq!(asked(&events), [] as [&str; 0]);
    }

    #[test]
    fn many_keys_survive_the_growth_of_the_index() {
        let mut cache = TextCache::default();
        let mut events = EventList::new();
        // Letters only: a digit would be measured on its own.
        let names: Vec<String> = (0..1000u32)
            .map(|n| {
                [n / 100, n / 10 % 10, n % 10]
                    .iter()
                    .filter_map(|&digit| char::from_u32('a' as u32 + digit))
                    .collect()
            })
            .collect();
        for (n, name) in names.iter().enumerate() {
            cache.store(0, FONT_SIZE, name, n as f32);
        }
        for (n, name) in names.iter().enumerate() {
            assert_eq!(cache.width(&mut events, 0, name), n as f64, "{name}");
        }
        assert_eq!(asked(&events), [] as [&str; 0]);
    }
}
