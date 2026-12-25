//! How many polygons there is memory for, asked before a modifier makes
//! them.
//!
//! Modifiers on top of each other multiply: an array of a thousand arrays
//! of a thousand is a million copies. Running out of memory ends the
//! program without a word (it is no panic, so not even an emergency copy
//! is written), so a modifier that would make more than there is room for
//! is refused before it starts, with the reason, as one over
//! [`crate::MAX_SHAPE_POLYGONS`] is. Several shapes are worked out at
//! once, so what each is about to take counts until it is done
//! ([`Held`]).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The most memory a polygon takes while a modifier makes it and once it
/// is drawn: about 400 bytes for the shape at its largest and 200 for the
/// graphics card's side of it, which on many computers is the same memory
/// (measured by `memory_a_polygon_takes`).
const BYTES_A_POLYGON: u64 = 600;

/// What is left free for everything else.
const LEFT_FREE: u64 = 512 << 20;

/// This many polygons are always allowed, whatever the computer says is
/// free: too few to run any computer out of memory, and a wrong answer
/// must never stop ordinary work.
const ALWAYS: usize = 500_000;

/// How to ask how much memory is free, in bytes.
type Ask = fn() -> Option<u64>;
static ASK: OnceLock<Ask> = OnceLock::new();

/// What the modifiers being worked out now are about to take, in bytes.
static TAKEN: AtomicU64 = AtomicU64::new(0);

/// Tells the scene how to ask how much memory is free for programs, in
/// bytes (`None`: it can't be told, and then nothing is refused for lack
/// of it). Once, when the app starts; without it nothing is refused.
pub fn tell_free_memory(ask: Ask) {
    let _ = ASK.set(ask);
}

/// Room held for polygons being made, given back when dropped.
#[derive(Debug)]
pub(crate) struct Held(u64);

impl Drop for Held {
    fn drop(&mut self) {
        TAKEN.fetch_sub(self.0, Ordering::SeqCst);
    }
}

/// Holds room for `polygons` more, or how many there is room for.
pub(crate) fn hold(polygons: usize) -> Result<Held, usize> {
    let bytes = (polygons as u64).saturating_mul(BYTES_A_POLYGON);
    if polygons <= ALWAYS {
        TAKEN.fetch_add(bytes, Ordering::SeqCst);
        return Ok(Held(bytes));
    }
    let Some(free) = free() else {
        TAKEN.fetch_add(bytes, Ordering::SeqCst);
        return Ok(Held(bytes));
    };
    let before = TAKEN.fetch_add(bytes, Ordering::SeqCst);
    let held = Held(bytes);
    let most = room_in(free, before);
    if polygons <= most {
        Ok(held)
    } else {
        Err(most)
    }
}

/// The memory free for programs, in bytes, where it can be told.
fn free() -> Option<u64> {
    #[cfg(test)]
    if let Some(free) = tests::PRETEND.get() {
        return Some(free);
    }
    ASK.get().and_then(|ask| ask())
}

/// How many polygons `free` bytes have room for, with `taken` of them
/// spoken for.
fn room_in(free: u64, taken: u64) -> usize {
    let bytes = free.saturating_sub(taken).saturating_sub(LEFT_FREE);
    usize::try_from(bytes / BYTES_A_POLYGON)
        .unwrap_or(usize::MAX)
        .max(ALWAYS)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// The free memory this test's thread is told of.
        pub(crate) static PRETEND: Cell<Option<u64>> = const { Cell::new(None) };
    }

    #[test]
    fn there_is_room_for_what_is_free_and_always_for_a_little() {
        let gb = 1u64 << 30;
        // A computer with 8 GB free: about 13 million polygons.
        let room = room_in(8 * gb, 0);
        assert!((12_000_000..14_000_000).contains(&room), "{room}");
        // What others are about to take isn't free.
        assert!(room_in(8 * gb, 4 * gb) < room / 2);
        // Hardly anything free, or nonsense: ordinary shapes still work.
        assert_eq!(room_in(100 << 20, 0), ALWAYS);
        assert_eq!(room_in(0, u64::MAX), ALWAYS);
        assert!(room_in(u64::MAX, 0) > crate::MAX_SHAPE_POLYGONS);
    }

    #[test]
    fn nothing_is_refused_where_the_free_memory_isnt_known() {
        // No test tells how to ask.
        let held = hold(usize::MAX).expect("room");
        drop(held);
        assert!(hold(ALWAYS).is_ok());
    }
}
