//! Watching long work done away from the interface: how far it is, what
//! it is doing now, and whether it should stop
//! ([decision 0330](../../../docs/decisions/0330-long-work-in-the-background.md)).
//!
//! The thread doing the work has a [`Watch`] set for it ([`watched`]).
//! The work says how far it is ([`stage`], [`expect`], [`step`]) and asks
//! now and then whether to stop ([`stopped`]); what it hands back once
//! stopped is of no use and is thrown away by whoever started it. Work
//! done without a watch (on the interface thread, in a test) asks and
//! says the same things to nobody, and is never stopped, so every
//! function works the same either way.
//!
//! [`crate::parallel`]'s threads have no watch of their own: work that
//! shares itself out takes [`current`] first and hands it to its parts.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

/// How far a piece of long work is, and its Stop.
#[derive(Debug, Default)]
pub struct Watch {
    stop: AtomicBool,
    /// Steps done of this stage, and how many it has (0: not known yet).
    done: AtomicU64,
    total: AtomicU64,
    stage: Mutex<Stage>,
    /// Whether a [`Counting`] counts this stage's steps now.
    counting: AtomicBool,
    /// The farthest [`Watch::share`] has said, in millionths: a stage that
    /// counts again from its start doesn't take the bar back.
    farthest: AtomicU64,
}

/// A part of the work: what is being done, and which share of the whole
/// it is.
#[derive(Debug, Clone, Default)]
struct Stage {
    doing: String,
    from: f32,
    to: f32,
}

impl Watch {
    /// Asks the work to stop, as soon as it can.
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }

    /// Whether it was asked to stop.
    pub fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }

    /// Starts a stage called `doing`, which takes the work from `from` to
    /// `to` of the whole (0 to 1).
    pub fn stage(&self, doing: &str, from: f32, to: f32) {
        let mut stage = self.stage.lock().unwrap_or_else(PoisonError::into_inner);
        *stage = Stage {
            doing: doing.to_string(),
            from,
            to,
        };
        self.done.store(0, Relaxed);
        self.total.store(0, Relaxed);
    }

    /// This stage has `total` steps.
    pub fn expect(&self, total: usize) {
        self.done.store(0, Relaxed);
        self.total.store(total as u64, Relaxed);
    }

    /// `steps` more of them are done.
    pub fn step(&self, steps: usize) {
        self.done.fetch_add(steps as u64, Relaxed);
    }

    /// What is being done now ("" when it never said).
    pub fn doing(&self) -> String {
        let stage = self.stage.lock().unwrap_or_else(PoisonError::into_inner);
        stage.doing.clone()
    }

    /// How far the whole is, 0 to 1. Never less than it said before.
    pub fn share(&self) -> f32 {
        let (from, to) = {
            let stage = self.stage.lock().unwrap_or_else(PoisonError::into_inner);
            (stage.from, stage.to)
        };
        let (done, total) = (self.done.load(Relaxed), self.total.load(Relaxed));
        let within = match total {
            0 => 0.0,
            total => (done as f64 / total as f64).min(1.0) as f32,
        };
        let now = (from + (to - from) * within).clamp(0.0, 1.0);
        let millionths = (f64::from(now) * 1e6).round() as u64;
        let before = self.farthest.fetch_max(millionths, Relaxed);
        (before.max(millionths) as f64 / 1e6) as f32
    }
}

thread_local! {
    static CURRENT: RefCell<Option<Arc<Watch>>> = const { RefCell::new(None) };
}

/// Puts the watch there was before back, also when the work panics.
struct Before(Option<Arc<Watch>>);

impl Drop for Before {
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

/// Runs `work` on this thread with `watch` watching it.
pub fn watched<T>(watch: &Arc<Watch>, work: impl FnOnce() -> T) -> T {
    let _before = Before(CURRENT.replace(Some(Arc::clone(watch))));
    work()
}

/// The watch on this thread's work, if any: for handing it to threads
/// that share the work.
pub fn current() -> Option<Arc<Watch>> {
    CURRENT.with_borrow(Clone::clone)
}

/// Whether this thread's work was asked to stop.
pub fn stopped() -> bool {
    CURRENT.with_borrow(|w| w.as_ref().is_some_and(|w| w.stopped()))
}

/// [`Watch::stage`] on this thread's watch.
pub fn stage(doing: &str, from: f32, to: f32) {
    CURRENT.with_borrow(|w| w.iter().for_each(|w| w.stage(doing, from, to)));
}

/// [`Watch::expect`] on this thread's watch.
pub fn expect(total: usize) {
    CURRENT.with_borrow(|w| w.iter().for_each(|w| w.expect(total)));
}

/// [`Watch::step`] on this thread's watch.
pub fn step(steps: usize) {
    CURRENT.with_borrow(|w| w.iter().for_each(|w| w.step(steps)));
}

/// The steps of a loop being counted ([`counting`]).
#[derive(Debug)]
pub struct Counting(Option<Arc<Watch>>);

/// Counts the `total` steps of a loop on this thread's watch, unless a
/// loop around it is counted already: the outermost loop with something to
/// count says how far the stage is, and one of a single round leaves it to
/// the loops inside.
pub fn counting(total: usize) -> Counting {
    let watch = current().filter(|w| total > 1 && !w.counting.swap(true, Relaxed));
    if let Some(watch) = &watch {
        watch.expect(total);
    }
    Counting(watch)
}

impl Counting {
    /// One more round is done.
    pub fn step(&self) {
        if let Some(watch) = &self.0 {
            watch.step(1);
        }
    }
}

impl Drop for Counting {
    fn drop(&mut self) {
        if let Some(watch) = &self.0 {
            watch.counting.store(false, Relaxed);
        }
    }
}

/// Works out `of(0)` to `of(count - 1)`, in order in what comes back, on
/// every core: each takes the next number once it is done with its last,
/// so a few slow ones don't hold up the rest. Every one counts as a step
/// of this thread's watch; once it is stopped, `None` comes back. Fewer
/// than `few` are worked out here alone.
pub fn each<T: Send>(count: usize, few: usize, of: impl Fn(usize) -> T + Sync) -> Option<Vec<T>> {
    let watch = current();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let part = || {
        let mut out = Vec::new();
        loop {
            let index = next.fetch_add(1, Relaxed);
            if index >= count || watch.as_ref().is_some_and(|w| w.stopped()) {
                return out;
            }
            out.push((index, of(index)));
            if let Some(watch) = &watch {
                watch.step(1);
            }
        }
    };
    let threads = if count < few.max(2) {
        1
    } else {
        crate::parallel::cores().min(count)
    };
    let mut done = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads)
            .map(|_| {
                let watch = watch.clone();
                let part = &part;
                scope.spawn(move || match watch {
                    Some(watch) => watched(&watch, part),
                    None => part(),
                })
            })
            .collect();
        let mut done = part();
        for other in others {
            done.extend(
                other
                    .join()
                    .unwrap_or_else(|fault| std::panic::resume_unwind(fault)),
            );
        }
        done
    });
    if done.len() < count {
        return None;
    }
    done.sort_unstable_by_key(|(index, _)| *index);
    Some(done.into_iter().map(|(_, out)| out).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_without_a_watch_is_never_stopped() {
        stage("nothing", 0.0, 1.0);
        expect(3);
        step(1);
        assert!(!stopped());
        assert!(current().is_none());
        assert_eq!(each(5, 2, |i| i * i), Some(vec![0, 1, 4, 9, 16]));
        assert_eq!(each(0, 2, |i| i), Some(Vec::new()));
    }

    #[test]
    fn the_share_goes_through_the_stages() {
        let watch = Arc::new(Watch::default());
        assert_eq!((watch.share(), watch.doing().as_str()), (0.0, ""));
        watched(&watch, || {
            stage("first", 0.0, 0.5);
            assert_eq!(watch.share(), 0.0);
            expect(4);
            step(2);
            assert_eq!((watch.share(), watch.doing().as_str()), (0.25, "first"));
            stage("second", 0.5, 1.0);
            assert_eq!(watch.share(), 0.5);
            expect(1);
            step(3);
            assert_eq!(watch.share(), 1.0, "never past its end");
            expect(10);
            assert_eq!(watch.share(), 1.0, "nor back");
        });
        assert!(current().is_none(), "over with the work");
    }

    #[test]
    fn the_outermost_loop_that_goes_round_is_counted() {
        let watch = Arc::new(Watch::default());
        watched(&watch, || {
            stage("laying flat", 0.0, 1.0);
            // One piece: how far it is, is how far its rounds are.
            let pieces = counting(1);
            let rounds = counting(4);
            rounds.step();
            let inside = counting(100);
            inside.step();
            drop(inside);
            assert_eq!(watch.share(), 0.25);
            rounds.step();
            assert_eq!(watch.share(), 0.5);
            drop(rounds);
            pieces.step();
            // Another loop after it starts its own count.
            let more = counting(10);
            for _ in 0..9 {
                more.step();
            }
            assert_eq!(watch.share(), 0.9);
        });
    }

    #[test]
    fn the_watch_is_put_back_after_a_fault() {
        let watch = Arc::new(Watch::default());
        let inner = Arc::new(Watch::default());
        watched(&watch, || {
            let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                watched(&inner, || panic!("a fault made for a test"))
            }));
            assert!(fault.is_err());
            assert!(Arc::ptr_eq(&current().unwrap(), &watch));
        });
        assert!(current().is_none());
    }

    #[test]
    fn shared_work_counts_and_stops() {
        for cores in [1, 3] {
            crate::parallel::with_cores(cores, || {
                let watch = Arc::new(Watch::default());
                watched(&watch, || {
                    stage("sharing", 0.0, 1.0);
                    expect(100);
                    let out = each(100, 2, |i| {
                        assert!(current().is_some(), "its parts are watched too");
                        i
                    });
                    assert_eq!(out, Some((0..100).collect()));
                    assert_eq!(watch.share(), 1.0);
                    let started = std::sync::atomic::AtomicUsize::new(0);
                    let out = each(1_000_000, 2, |i| {
                        started.fetch_add(1, Relaxed);
                        if i == 10 {
                            watch.stop();
                        }
                    });
                    assert_eq!(out, None);
                    assert!(started.load(Relaxed) < 1_000_000, "it stopped early");
                    assert!(stopped());
                });
            });
        }
    }
}
