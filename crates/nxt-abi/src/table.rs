//! A table of values named by generational handles.
//!
//! A handle is a `u32`. Its low 16 bits are the index of a slot in the table and its high 16
//! bits are the generation that slot had when the handle was issued. Removing a value moves
//! its slot on to the next generation, so a handle that was removed no longer matches, and
//! neither does a number that was never issued. Such a handle is looked up, found not to
//! match, and refused; nothing is ever dereferenced on its word.
//!
//! Generations start at 1 and skip 0 when they wrap, so `0` is never a valid handle.
//!
//! A generation has 16 bits. A handle that is kept while its slot is removed and reused
//! 65,535 times meets its own generation again and would match the value then in the slot.
#![forbid(unsafe_code)]

/// One place in the table.
struct Slot<T> {
    /// Generation of the only handle this slot accepts. Never 0.
    generation: u16,
    /// The value, while the slot is in use. Boxed, so growing the table never moves it.
    value: Option<Box<T>>,
    /// While the slot is free: the slot that was freed before it, if there is one.
    next_free: Option<u16>,
}

/// Up to 65,536 values, one for each value of a handle's 16-bit slot index.
pub(crate) struct Table<T> {
    slots: Vec<Slot<T>>,
    /// The slot freed most recently, if any slot is free. Free slots are used again before
    /// the table grows.
    first_free: Option<u16>,
}

/// Splits a handle into its slot index and its generation.
fn split(handle: u32) -> (u16, u16) {
    // Both casts keep the low 16 bits, which is the point.
    (handle as u16, (handle >> 16) as u16)
}

fn join(index: u16, generation: u16) -> u32 {
    u32::from(generation) << 16 | u32::from(index)
}

/// The generation after `generation`: one more, going from the last back to 1, never 0.
fn next_generation(generation: u16) -> u16 {
    generation.checked_add(1).unwrap_or(1)
}

impl<T> Table<T> {
    pub(crate) const fn new() -> Self {
        Self {
            slots: Vec::new(),
            first_free: None,
        }
    }

    /// Stores `value` and returns its handle. Returns 0, and drops `value`, if the table
    /// already holds 65,536 values or cannot grow.
    pub(crate) fn insert(&mut self, value: T) -> u32 {
        if let Some(index) = self.first_free {
            let slot = &mut self.slots[usize::from(index)];
            self.first_free = slot.next_free.take();
            slot.value = Some(Box::new(value));
            return join(index, slot.generation);
        }
        // The next index no longer fits in 16 bits when every slot exists and is in use.
        let Ok(index) = u16::try_from(self.slots.len()) else {
            return 0;
        };
        if self.slots.try_reserve(1).is_err() {
            return 0;
        }
        self.slots.push(Slot {
            generation: 1,
            value: Some(Box::new(value)),
            next_free: None,
        });
        join(index, 1)
    }

    /// The slot `handle` names, if `handle` is valid: issued by this table and not removed.
    fn slot_mut(&mut self, handle: u32) -> Option<&mut Slot<T>> {
        let (index, generation) = split(handle);
        self.slots
            .get_mut(usize::from(index))
            // A free slot already has the generation of its next handle. The second test
            // keeps that handle invalid until it is issued.
            .filter(|slot| slot.generation == generation && slot.value.is_some())
    }

    /// The value `handle` names, or `None` if `handle` is not valid.
    pub(crate) fn get_mut(&mut self, handle: u32) -> Option<&mut T> {
        self.slot_mut(handle)?.value.as_deref_mut()
    }

    /// Drops the value `handle` names and frees its slot. Does nothing if `handle` is not
    /// valid.
    pub(crate) fn remove(&mut self, handle: u32) {
        let first_free = self.first_free;
        let Some(slot) = self.slot_mut(handle) else {
            return;
        };
        slot.value = None;
        slot.generation = next_generation(slot.generation);
        slot.next_free = first_free;
        self.first_free = Some(split(handle).0);
    }
}

#[cfg(test)]
mod tests {
    use super::Table;
    use std::collections::HashSet;

    /// Number of generations a slot goes through before it meets the first one again.
    const GENERATIONS: u32 = 65_535;

    /// Most values a table holds.
    const MAX_VALUES: u32 = 65_536;

    fn slot_of(handle: u32) -> u32 {
        handle & 0xFFFF
    }

    fn generation_of(handle: u32) -> u32 {
        handle >> 16
    }

    #[test]
    fn the_first_handles_are_slots_0_1_2_in_generation_1() {
        let mut table = Table::new();
        assert_eq!(table.insert('a'), 0x0001_0000);
        assert_eq!(table.insert('b'), 0x0001_0001);
        assert_eq!(table.insert('c'), 0x0001_0002);
    }

    #[test]
    fn a_handle_gives_back_its_own_value() {
        let mut table = Table::new();
        let a = table.insert('a');
        let b = table.insert('b');
        assert_eq!(table.get_mut(a), Some(&mut 'a'));
        assert_eq!(table.get_mut(b), Some(&mut 'b'));

        *table.get_mut(a).unwrap() = 'A';
        assert_eq!(table.get_mut(a), Some(&mut 'A'));
        assert_eq!(table.get_mut(b), Some(&mut 'b'));
    }

    #[test]
    fn nothing_is_valid_in_an_empty_table() {
        let mut table: Table<char> = Table::new();
        for handle in [0, 1, 0x0001_0000, 0x0001_0001, 0x0001_FFFF, u32::MAX] {
            assert_eq!(table.get_mut(handle), None, "{handle:#010x}");
            table.remove(handle);
        }
        // The removals above did not make up a free slot.
        assert_eq!(table.insert('a'), 0x0001_0000);
    }

    #[test]
    fn handle_zero_is_never_valid() {
        let mut table = Table::new();
        let a = table.insert('a');
        assert_eq!(slot_of(a), 0, "slot 0 is in use, and still");
        assert_eq!(table.get_mut(0), None);
        table.remove(0);
        assert_eq!(table.get_mut(a), Some(&mut 'a'));
    }

    #[test]
    fn a_slot_beyond_the_table_is_not_valid() {
        let mut table = Table::new();
        table.insert('a');
        for handle in [0x0001_0001, 0x0001_0002, 0x0001_FFFF] {
            assert_eq!(table.get_mut(handle), None, "{handle:#010x}");
            table.remove(handle);
        }
        assert_eq!(table.insert('b'), 0x0001_0001);
    }

    #[test]
    fn another_generation_of_a_live_slot_is_not_valid() {
        let mut table = Table::new();
        let a = table.insert('a');
        for generation in [0, 2, 3, 0x8001, 0xFFFF] {
            let forged = generation << 16 | slot_of(a);
            assert_eq!(table.get_mut(forged), None, "{forged:#010x}");
            table.remove(forged);
        }
        assert_eq!(
            table.get_mut(a),
            Some(&mut 'a'),
            "removing those removed nothing"
        );
    }

    #[test]
    fn a_removed_handle_is_not_valid() {
        let mut table = Table::new();
        let a = table.insert('a');
        let b = table.insert('b');
        table.remove(a);
        assert_eq!(table.get_mut(a), None);
        assert_eq!(table.get_mut(b), Some(&mut 'b'));
    }

    #[test]
    fn removing_drops_the_value() {
        let value = std::rc::Rc::new(());
        let mut table = Table::new();
        let handle = table.insert(std::rc::Rc::clone(&value));
        assert_eq!(std::rc::Rc::strong_count(&value), 2);
        table.remove(handle);
        assert_eq!(std::rc::Rc::strong_count(&value), 1);
    }

    #[test]
    fn a_free_slot_is_reused_with_the_next_generation() {
        let mut table = Table::new();
        let old = table.insert('a');
        table.remove(old);
        let new = table.insert('b');

        assert_eq!(old, 0x0001_0000);
        assert_eq!(new, 0x0002_0000);
        assert_eq!(table.get_mut(old), None);
        assert_eq!(table.get_mut(new), Some(&mut 'b'));

        // Removing through the old handle again does not remove the new owner.
        table.remove(old);
        assert_eq!(table.get_mut(new), Some(&mut 'b'));
    }

    #[test]
    fn the_next_handle_of_a_free_slot_is_not_valid_before_it_is_issued() {
        let mut table = Table::new();
        let a = table.insert('a');
        let b = table.insert('b');
        table.remove(a);

        // Slot 0 is free and already in generation 2.
        let forged = 0x0002_0000;
        assert_eq!(table.get_mut(forged), None);
        // Removing it must not put the slot on the free list a second time.
        table.remove(forged);
        table.remove(forged);

        let c = table.insert('c');
        let d = table.insert('d');
        assert_eq!(c, forged, "now it is issued");
        assert_eq!(d, 0x0001_0002, "and the next value gets a slot of its own");
        assert_eq!(table.get_mut(b), Some(&mut 'b'));
        assert_eq!(table.get_mut(c), Some(&mut 'c'));
        assert_eq!(table.get_mut(d), Some(&mut 'd'));
    }

    #[test]
    fn removing_twice_frees_the_slot_once() {
        let mut table = Table::new();
        let a = table.insert('a');
        table.remove(a);
        table.remove(a);

        let b = table.insert('b');
        let c = table.insert('c');
        assert_ne!(slot_of(b), slot_of(c));
        assert_eq!(table.get_mut(b), Some(&mut 'b'));
        assert_eq!(table.get_mut(c), Some(&mut 'c'));
    }

    #[test]
    fn every_free_slot_is_reused_before_the_table_grows() {
        let mut table = Table::new();
        let first: Vec<u32> = (0..5).map(|n| table.insert(n)).collect();
        for &handle in &[first[3], first[0], first[4], first[1], first[2]] {
            table.remove(handle);
        }

        let second: Vec<u32> = (5..10).map(|n| table.insert(n)).collect();
        let slots: HashSet<u32> = second.iter().map(|&handle| slot_of(handle)).collect();
        assert_eq!(slots, HashSet::from([0, 1, 2, 3, 4]));
        for (n, &handle) in (5..10).zip(&second) {
            assert_eq!(generation_of(handle), 2);
            assert_eq!(table.get_mut(handle), Some(&mut { n }));
        }
        for &handle in &first {
            assert_eq!(table.get_mut(handle), None);
        }
        // Only now does the table grow.
        assert_eq!(table.insert(10), 0x0001_0005);
    }

    #[test]
    fn generations_wrap_past_zero() {
        let mut table = Table::new();
        let first = table.insert(0u32);
        assert_eq!(first, 0x0001_0000);

        // Reuse slot 0 until every generation has been issued once.
        let mut handle = first;
        let mut seen = HashSet::from([first]);
        for n in 1..GENERATIONS {
            table.remove(handle);
            handle = table.insert(n);
            assert_eq!(slot_of(handle), 0);
            assert_ne!(generation_of(handle), 0, "reuse {n}");
            assert!(seen.insert(handle), "reuse {n} repeats {handle:#010x}");
        }
        assert_eq!(handle, 0xFFFF_0000);
        assert_eq!(table.get_mut(first), None);

        // One more reuse wraps to generation 1, not 0. This is the limit of a 16-bit
        // generation: the very first handle matches again.
        table.remove(handle);
        let wrapped = table.insert(GENERATIONS);
        assert_eq!(wrapped, first);
        assert_eq!(table.get_mut(first), Some(&mut { GENERATIONS }));
        assert_eq!(table.get_mut(0), None);
    }

    #[test]
    fn the_table_holds_65536_values_and_no_more() {
        let mut table = Table::new();
        let handles: Vec<u32> = (0..MAX_VALUES).map(|n| table.insert(n)).collect();
        for (n, &handle) in (0..MAX_VALUES).zip(&handles) {
            assert_eq!(handle, 0x0001_0000 | n);
        }
        assert_eq!(table.insert(0), 0, "full");
        assert_eq!(table.insert(0), 0, "still full");

        // The values are all there, the last slot included.
        assert_eq!(table.get_mut(0x0001_FFFF), Some(&mut 0xFFFF));
        assert_eq!(table.get_mut(0x0001_0000), Some(&mut 0));

        // Removing one makes room for one.
        table.remove(0x0001_1234);
        assert_eq!(table.insert(7), 0x0002_1234);
        assert_eq!(table.insert(0), 0, "full again");
        assert_eq!(table.get_mut(0x0002_1234), Some(&mut 7));
    }

    #[test]
    fn a_value_that_does_not_fit_is_dropped() {
        let value = std::rc::Rc::new(());
        let mut table = Table::new();
        for _ in 0..MAX_VALUES {
            assert_ne!(table.insert(std::rc::Rc::clone(&value)), 0);
        }
        assert_eq!(std::rc::Rc::strong_count(&value), 65_537);
        assert_eq!(table.insert(std::rc::Rc::clone(&value)), 0);
        assert_eq!(std::rc::Rc::strong_count(&value), 65_537);
    }

    #[test]
    fn growing_the_table_does_not_move_a_value() {
        let mut table = Table::new();
        let first = table.insert(0u32);
        let before = std::ptr::from_mut(table.get_mut(first).unwrap());
        for n in 1..10_000 {
            table.insert(n);
        }
        let after = std::ptr::from_mut(table.get_mut(first).unwrap());
        assert_eq!(before, after);
    }
}
