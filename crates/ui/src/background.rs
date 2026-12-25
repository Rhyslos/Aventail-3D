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
pub(crate) struct Task<T> {
    watch: Arc<Watch>,
    from: Receiver<Result<T, String>>,
    started: Instant,
}

impl<T: Send + 'static> Task<T> {
    /// Starts `work`. It may use [`mesh::watch`] to say how far it is and
    /// to ask whether to stop.
    pub(crate) fn start(work: impl FnOnce() -> T + Send + 'static) -> Self {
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
    pub(crate) fn finished(&self, patience: Duration) -> Option<Result<T, String>> {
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
    pub(crate) fn watch(&self) -> &Watch {
        &self.watch
    }

    /// How long ago it was started.
    pub(crate) fn age(&self) -> Duration {
        self.started.elapsed()
    }
}

impl<T> Drop for Task<T> {
    /// Nobody waits for it any more: it stops as soon as it can.
    fn drop(&mut self) {
        self.watch.stop();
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
