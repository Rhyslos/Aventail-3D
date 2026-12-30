//! Work done away from the interface thread, so the window never stands
//! still while it is ([decision 0330](../../../docs/decisions/0330-long-work-in-the-background.md)):
//! one piece of work, watched ([`mesh::watch`]), stopped when asked or
//! once nobody waits for it, and a fault in it turned into a refusal
//! ([`scene::caught`]).

use mesh::watch::{Watch, watched};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// Work under way on a thread of its own, giving a `T`.
#[derive(Debug)]
pub struct Task<T> {
    watch: Arc<Watch>,
    from: Receiver<Result<T, String>>,
    started: Instant,
}

impl<T: Send + 'static> Task<T> {
    /// Starts `work`. It may use [`mesh::watch`] to say how far it is and
    /// to ask whether to stop.
    pub fn start(work: impl FnOnce() -> T + Send + 'static) -> Self {
        let watch = Arc::new(Watch::default());
        let (to, from) = channel();
        let watching = Arc::clone(&watch);
        // As deep a stack as the interface thread has, whose work this was.
        let started = std::thread::Builder::new()
            .name(r"long work".into())
            .stack_size(8 << 20)
            .spawn(move || {
                let done = scene::caught(|| watched(&watching, work));
                // Nobody waiting any more is fine.
                let _ = to.send(done);
            });
        // Without a thread the sender is gone, which `finished` reports.
        drop(started);
        Self {
            watch,
            from,
            started: Instant::now(),
        }
    }

    /// What it gave, or why it couldn't, once it is done; waits for it for
    /// `patience` at most. Asked again after that, it has gone wrong.
    pub fn finished(&self, patience: Duration) -> Option<Result<T, String>> {
        match self.from.recv_timeout(patience) {
            Ok(done) => Some(done),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(crate::text::tr(
                "it couldn't be started: the computer may be short of memory",
            )
            .to_string())),
        }
    }
}

impl<T> Task<T> {
    /// How far it is and what it is doing.
    pub fn watch(&self) -> &Watch {
        &self.watch
    }

    /// How long ago it was started.
    pub fn age(&self) -> Duration {
        self.started.elapsed()
    }
}

impl<T> Drop for Task<T> {
    /// Nobody waits for it any more: it stops as soon as it can.
    fn drop(&mut self) {
        self.watch.stop();
    }
}

/// Something worked out from what `K` says, away from the interface thread
/// and kept until that changes: the numbers a window shows, say. Only the
/// newest question is worked out; an older one still under way is stopped
/// first, so a scene that changes every frame doesn't pile them up.
#[derive(Debug)]
pub(crate) struct Answer<K, T> {
    known: Option<(K, T)>,
    asking: Option<(K, Task<T>)>,
    /// What went wrong when it was asked: not tried again until the
    /// question changes.
    failed: Option<K>,
}

impl<K, T> Default for Answer<K, T> {
    fn default() -> Self {
        Self {
            known: None,
            asking: None,
            failed: None,
        }
    }
}

impl<K: Clone, T: Clone> Clone for Answer<K, T> {
    /// A copy has what is known, not what is still being worked out.
    fn clone(&self) -> Self {
        Self {
            known: self.known.clone(),
            asking: None,
            failed: self.failed.clone(),
        }
    }
}

/// How long the window waits for an answer.
const FOR_AN_ANSWER: Duration = Duration::from_millis(50);

#[cfg(test)]
thread_local! {
    /// How long this test waits for an answer: tests of what a window shows
    /// before one is in don't, the others for as long as it takes.
    pub(crate) static ANSWER_WAIT: std::cell::Cell<Duration> =
        const { std::cell::Cell::new(Duration::from_secs(600)) };
}

/// `usual`, or in tests what they have chosen ([`ANSWER_WAIT`]).
#[cfg_attr(test, allow(unused_variables))]
pub(crate) fn waits(usual: Duration) -> Duration {
    #[cfg(test)]
    let usual = ANSWER_WAIT.get();
    usual
}

impl<K: PartialEq + Clone, T: Send + 'static> Answer<K, T> {
    /// The answer to `key`, if it is known or quick to work out. Otherwise
    /// `work` (made only when it has to be) is under way, and the window
    /// looks again soon.
    pub(crate) fn to<W>(
        &mut self,
        ctx: &egui::Context,
        key: &K,
        work: impl FnOnce() -> W,
    ) -> Option<&T>
    where
        W: FnOnce() -> T + Send + 'static,
    {
        self.within(waits(FOR_AN_ANSWER), key, work);
        if !self.has(key) {
            if self.failed(key) {
                return None;
            }
            ctx.request_repaint_after(Duration::from_millis(50));
            return None;
        }
        self.last()
    }

    fn within<W>(&mut self, patience: Duration, key: &K, work: impl FnOnce() -> W)
    where
        W: FnOnce() -> T + Send + 'static,
    {
        if self.has(key) || self.failed(key) {
            return;
        }
        if let Some((asked, task)) = &self.asking
            && asked != key
        {
            task.watch().stop();
            if task.finished(Duration::ZERO).is_none() {
                return;
            }
            self.asking = None;
        }
        // Waited for when it is started, and only looked at after that.
        let patience = match &self.asking {
            Some(_) => Duration::ZERO,
            None => {
                self.asking = Some((key.clone(), Task::start(work())));
                patience
            }
        };
        let done = self
            .asking
            .as_ref()
            .and_then(|(_, task)| task.finished(patience));
        if let Some(done) = done {
            self.asking = None;
            match done {
                Ok(answer) => self.known = Some((key.clone(), answer)),
                Err(_) => self.failed = Some(key.clone()),
            }
        }
    }

    /// Whether the answer to `key` couldn't be worked out.
    pub(crate) fn failed(&self, key: &K) -> bool {
        self.failed.as_ref() == Some(key)
    }

    /// Whether the answer to `key` is known.
    pub(crate) fn has(&self, key: &K) -> bool {
        self.known.as_ref().is_some_and(|(k, _)| k == key)
    }

    /// The last answer, whatever it was to.
    pub(crate) fn last(&self) -> Option<&T> {
        self.known.as_ref().map(|(_, answer)| answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn work_gives_its_result_once() {
        let task = Task::start(|| 7);
        assert_eq!(task.finished(LONG), Some(Ok(7)));
        assert!(matches!(task.finished(LONG), Some(Err(_))), "only once");
    }

    #[test]
    fn a_fault_is_a_reason() {
        let task = Task::start(|| -> u32 { panic!("a fault made for a test") });
        let why = task.finished(LONG).unwrap().unwrap_err();
        assert!(why.contains("report"), "{why}");
    }

    #[test]
    fn an_answer_is_kept_and_only_the_newest_is_worked_out() {
        let mut answer: Answer<u32, u32> = Answer::default();
        let asked = std::cell::Cell::new(0);
        let ask = |answer: &mut Answer<u32, u32>, key: u32, patience| {
            answer.within(patience, &key, || {
                asked.set(asked.get() + 1);
                move || key * 2
            });
            answer.has(&key).then(|| *answer.last().unwrap())
        };
        assert_eq!(ask(&mut answer, 3, LONG), Some(6));
        assert_eq!(ask(&mut answer, 3, LONG), Some(6));
        assert_eq!(asked.get(), 1, "kept");
        // One that takes long is stopped when another is asked.
        answer.within(Duration::ZERO, &4, || {
            || {
                while !mesh::watch::stopped() {
                    std::thread::yield_now();
                }
                0
            }
        });
        assert!(!answer.has(&4));
        assert_eq!(answer.last(), Some(&6), "the last one meanwhile");
        let start = Instant::now();
        while ask(&mut answer, 5, Duration::ZERO) != Some(10) {
            assert!(start.elapsed() < LONG);
            std::thread::yield_now();
        }
        assert_eq!(asked.get(), 2);
        // A fault is no answer, and isn't tried again.
        for _ in 0..3 {
            answer.within(LONG, &9, || {
                asked.set(asked.get() + 1);
                || panic!("a fault made for a test")
            });
        }
        assert!(!answer.has(&9));
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn work_nobody_waits_for_stops() {
        let (say, heard) = channel();
        let (go, wait) = channel::<()>();
        let task = Task::start(move || {
            let _ = wait.recv();
            while !mesh::watch::stopped() {
                std::thread::yield_now();
            }
            let _ = say.send(());
        });
        assert_eq!(task.finished(Duration::ZERO), None, "still at it");
        go.send(()).unwrap();
        drop(task);
        heard.recv_timeout(LONG).expect("it stopped");
    }
}
