//! A cap on the calls to GitHub that run at once (#572).
//!
//! The list is read with calls in parallel (`read`), and each call is a process of `gh`. Six is enough for
//! the most the read asks at once (the three full pages of a tracker of 300 issues, and the rest of the few
//! issues whose sub-issues or blockers the list cuts), and few enough to stay far from what GitHub
//! tolerates of simultaneous requests from one user (its secondary limit is 100) and to start no crowd of
//! processes on a small machine. A call that finds the six taken waits for one to end; it is never refused, unless
//! it has a deadline and the deadline comes first (#912).

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Instant;

/// How many calls run at once.
pub(crate) const MAX_CALLS: usize = 6;

pub(crate) struct Calls {
    running: Mutex<usize>,
    ended: Condvar,
    max: usize,
}

/// A place among the running calls, given back when it is dropped.
pub(crate) struct Place<'a>(&'a Calls);

impl Calls {
    pub(crate) fn new(max: usize) -> Self {
        Self {
            running: Mutex::new(0),
            ended: Condvar::new(),
            max,
        }
    }

    /// Waits until fewer than the maximum are running, and takes a place.
    pub(crate) fn start(&self) -> Place<'_> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= self.max {
            running = self
                .ended
                .wait(running)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *running += 1;
        Place(self)
    }

    /// [`start`](Self::start), waiting only until `deadline`: `None` when it came before a place (#912).
    pub(crate) fn start_until(&self, deadline: Instant) -> Option<Place<'_>> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        while *running >= self.max {
            let left = deadline.checked_duration_since(Instant::now())?;
            running = self
                .ended
                .wait_timeout(running, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        *running += 1;
        Some(Place(self))
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *self
            .0
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner) -= 1;
        self.0.ended.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, mpsc};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;

    /// What the twenty calls of [`no_more_than_the_maximum_run_at_once`] share.
    #[derive(Default)]
    struct Count {
        asked: AtomicUsize,
        running: AtomicUsize,
        highest: AtomicUsize,
        done: AtomicUsize,
    }

    /// Twenty calls ask at once for three places: never more than three run, the three are all used, and all
    /// twenty run.
    ///
    /// The first calls in keep their places until three are in and all twenty have asked, so a fourth place would
    /// be taken, and once one has left the rest do not wait. Nothing in this waits on a clock (#657): the old wait
    /// of at most two seconds ran out on a busy machine before the third call was in. A cap below three would
    /// keep the first ones waiting for ever, so the calls run on threads of their own and a watchdog fails the
    /// test instead.
    #[test]
    fn no_more_than_the_maximum_run_at_once() {
        let calls = Arc::new(Calls::new(3));
        let held: Vec<Place<'_>> = (0..3)
            .map(|_| calls.start_until(Instant::now()).expect("a free place"))
            .collect();
        assert!(
            calls.start_until(Instant::now()).is_none(),
            "a fourth place, with three held"
        );
        drop(held);
        let count = Arc::new(Count::default());
        let (ended, end) = mpsc::channel();
        for _ in 0..20 {
            let (calls, count, ended) = (Arc::clone(&calls), Arc::clone(&count), ended.clone());
            thread::spawn(move || {
                count.asked.fetch_add(1, Ordering::SeqCst);
                let place = calls.start();
                let now = count.running.fetch_add(1, Ordering::SeqCst) + 1;
                count.highest.fetch_max(now, Ordering::SeqCst);
                while count.done.load(Ordering::SeqCst) == 0
                    && (count.running.load(Ordering::SeqCst) < 3
                        || count.asked.load(Ordering::SeqCst) < 20)
                {
                    thread::yield_now();
                }
                // A moment more, for a fourth that got in to show; it can only make a defect easier to see.
                thread::sleep(Duration::from_millis(50));
                // Out of the count before the place is given back, so that the next one in never counts four.
                count.running.fetch_sub(1, Ordering::SeqCst);
                drop(place);
                count.done.fetch_add(1, Ordering::SeqCst);
                let _ = ended.send(());
            });
        }
        drop(ended);
        for call in 1..=20 {
            end.recv_timeout(Duration::from_secs(120))
                .unwrap_or_else(|_| {
                    panic!(
                        "only {} calls of 20 ended, {} of them in at once at most",
                        call - 1,
                        count.highest.load(Ordering::SeqCst)
                    )
                });
        }
        assert_eq!(count.done.load(Ordering::SeqCst), 20);
        assert_eq!(
            count.highest.load(Ordering::SeqCst),
            3,
            "the three places were all used, and never a fourth"
        );
    }

    /// With every place held, a call with a deadline gives up when it comes, and one whose place is given back in time
    /// has it (#912).
    #[test]
    fn a_call_with_a_deadline_waits_for_a_place_until_then() {
        let calls = Calls::new(1);
        let held = calls.start();
        let asked = Instant::now();
        assert!(
            calls
                .start_until(Instant::now() + Duration::from_millis(200))
                .is_none()
        );
        assert!(
            asked.elapsed() >= Duration::from_millis(200),
            "it waited until its deadline"
        );
        thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(100));
                drop(held);
            });
            assert!(
                calls
                    .start_until(Instant::now() + Duration::from_secs(30))
                    .is_some(),
                "the place given back before the deadline"
            );
        });
    }
}
