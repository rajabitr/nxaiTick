//! A time zone as a table of offsets from UTC.
//!
//! The core has no time-zone database. A host gives it the offsets that apply over the time
//! it shows (a browser reads them from `Intl`), and the core does every conversion with
//! that table: one binary search per lookup.

use crate::calendar::DateTime;
use core::fmt;

/// Milliseconds in one second.
const MS_PER_SECOND: i64 = 1_000;

/// Largest offset from UTC, in seconds: 18 hours either way.
pub const MAX_OFFSET_SECONDS: i32 = 18 * 3600;

/// Largest offset from UTC, in milliseconds.
pub const MAX_OFFSET_MS: i64 = MAX_OFFSET_SECONDS as i64 * MS_PER_SECOND;

/// Why a table of offsets was refused. A refused table leaves the zone as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneError {
    /// Entry `index` does not start after the entry before it.
    NotIncreasing {
        /// Position of the entry in the input.
        index: usize,
    },
    /// Entry `index` has an offset beyond [`MAX_OFFSET_SECONDS`] either way.
    OffsetOutOfRange {
        /// Position of the entry in the input.
        index: usize,
    },
}

impl fmt::Display for ZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            ZoneError::NotIncreasing { index } => {
                write!(f, "entry {index} does not start after the entry before it")
            }
            ZoneError::OffsetOutOfRange { index } => {
                write!(f, "entry {index} has an offset of more than 18 hours")
            }
        }
    }
}

impl std::error::Error for ZoneError {}

/// Offsets from UTC by time: from `from[k]` on, local time is UTC plus `offset[k]`, until
/// the next entry. Before the first entry the first offset applies. No entries is UTC.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeZone {
    from: Vec<i64>,
    offset: Vec<i64>,
}

impl TimeZone {
    /// UTC: no entries.
    pub fn utc() -> TimeZone {
        TimeZone::default()
    }

    /// A zone of `(from_ms, offset_seconds)` entries in increasing `from_ms`.
    pub fn new<I>(entries: I) -> Result<TimeZone, ZoneError>
    where
        I: IntoIterator<Item = (i64, i32)>,
    {
        let mut zone = TimeZone::utc();
        zone.set(entries)?;
        Ok(zone)
    }

    /// A zone with one offset at all times.
    pub fn fixed(offset_seconds: i32) -> Result<TimeZone, ZoneError> {
        TimeZone::new([(i64::MIN, offset_seconds)])
    }

    /// Replaces the entries, or changes nothing.
    pub fn set<I>(&mut self, entries: I) -> Result<(), ZoneError>
    where
        I: IntoIterator<Item = (i64, i32)>,
    {
        let mut next = TimeZone::utc();
        for (index, (from_ms, offset_seconds)) in entries.into_iter().enumerate() {
            if next
                .from
                .last()
                .is_some_and(|&previous| from_ms <= previous)
            {
                return Err(ZoneError::NotIncreasing { index });
            }
            if !(-MAX_OFFSET_SECONDS..=MAX_OFFSET_SECONDS).contains(&offset_seconds) {
                return Err(ZoneError::OffsetOutOfRange { index });
            }
            next.from.push(from_ms);
            next.offset.push(i64::from(offset_seconds) * MS_PER_SECOND);
        }
        *self = next;
        Ok(())
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.from.len()
    }

    /// Whether the zone has no entries, which makes it UTC.
    pub fn is_empty(&self) -> bool {
        self.from.is_empty()
    }

    /// Whether every offset is zero.
    pub fn is_utc(&self) -> bool {
        self.offset.iter().all(|&offset| offset == 0)
    }

    /// Offset from UTC at the instant `utc`, in milliseconds.
    pub fn offset_ms(&self, utc: i64) -> i64 {
        self.offset.get(self.entry_at(utc)).copied().unwrap_or(0)
    }

    /// Local time at the instant `utc`, as milliseconds since 1970-01-01 00:00 local time.
    /// Saturates at the limits of `i64`.
    pub fn to_local(&self, utc: i64) -> i64 {
        utc.saturating_add(self.offset_ms(utc))
    }

    /// The local date and time of the instant `utc`.
    pub fn civil(&self, utc: i64) -> DateTime {
        DateTime::from_unix_ms(self.to_local(utc))
    }

    /// The first instant whose local time is `local` or later.
    ///
    /// This is the inverse of [`TimeZone::to_local`] for bucket boundaries. A local time
    /// that a forward jump skips gives the instant of the jump. A local time that a backward
    /// jump repeats gives its first occurrence. The result never decreases as `local` grows.
    pub fn first_at_or_after_local(&self, local: i64) -> i64 {
        self.first_local_from(i64::MIN, local)
    }

    /// The first instant at or after `from` whose local time is `local` or later.
    pub fn first_local_from(&self, from: i64, local: i64) -> i64 {
        if self.from.is_empty() {
            return local.max(from);
        }
        // Every instant in this window has a local time within reach of `local`, and the
        // last one is always late enough.
        let low = local.saturating_sub(MAX_OFFSET_MS).max(from);
        let high = local.saturating_add(MAX_OFFSET_MS).max(from);
        let first = self.entry_at(low);
        let last = self.entry_at(high);
        let mut best = high;
        for entry in first..=last {
            let Some(&offset) = self.offset.get(entry) else {
                break;
            };
            let end = self.from.get(entry + 1).copied().unwrap_or(i64::MAX);
            // Inside one entry local time grows with the instant, so the earliest instant
            // that is late enough is the latest of the entry's start, `from` and
            // `local - offset`.
            let candidate = self
                .start_of(entry)
                .max(from)
                .max(local.saturating_sub(offset));
            if candidate < end && candidate < best {
                best = candidate;
            }
        }
        best
    }

    /// The entry in force at `utc`; entry 0 before the first one.
    fn entry_at(&self, utc: i64) -> usize {
        self.from
            .partition_point(|&from| from <= utc)
            .saturating_sub(1)
    }

    /// The instant entry `entry` starts; the first entry reaches back to the start of time.
    fn start_of(&self, entry: usize) -> i64 {
        if entry == 0 {
            i64::MIN
        } else {
            self.from.get(entry).copied().unwrap_or(i64::MAX)
        }
    }
}
