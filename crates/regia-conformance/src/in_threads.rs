//! The cases of the longest tests, shared among a few threads (#905). Each of those tests runs every case of a
//! family on the case's own folders, and almost all of its time goes to the programs a case starts, one after the
//! other: a few cases at once end it sooner. What each case gave comes back in the cases' order, as if they had
//! run one after the other, so a failing test names every case that differs, always in the same order.

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// How many threads share a test's cases: a few, and always the same number, so that a test leaves the machine's
/// other work its cores and runs the same way everywhere.
pub const CASE_THREADS: usize = 4;

/// `each` on every item, [`CASE_THREADS`] items at a time, and what each gave, in the items' order: its value, or
/// the message of the panic it ended with. A panic ends only its own item: the others still run.
///
/// # Panics
///
/// If an item was not run exactly once, which the sharing must never allow.
pub fn in_threads<T, R>(items: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<Result<R, String>>
where
    T: Sync,
    R: Send,
{
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Result<R, String>>>> =
        items.iter().map(|_| Mutex::new(None)).collect();
    thread::scope(|scope| {
        for _ in 0..CASE_THREADS.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { break };
                    let outcome =
                        panic::catch_unwind(AssertUnwindSafe(|| each(item))).map_err(message);
                    let mut slot = slots[index]
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    assert!(slot.is_none(), "item {index} ran twice");
                    *slot = Some(outcome);
                }
            });
        }
    });
    slots
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            slot.into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .unwrap_or_else(|| panic!("item {index} never ran"))
        })
        .collect()
}

/// The text of a panic's payload: the message of `panic!` and of the assertions, or a note that it has none.
fn message(payload: Box<dyn Any + Send>) -> String {
    match payload.downcast::<String>() {
        Ok(text) => *text,
        Err(payload) => payload.downcast::<&str>().map_or_else(
            |_| "a panic with no message".to_owned(),
            |text| (*text).to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn what_each_gave_comes_back_in_the_items_order_even_when_the_first_ends_last() {
        let items: Vec<u64> = (0..12).collect();
        let out = in_threads(&items, |item| {
            thread::sleep(Duration::from_millis(10 * (12 - item)));
            item * 10
        });
        let values: Vec<u64> = out.into_iter().map(Result::unwrap).collect();
        assert_eq!(values, (0..12).map(|item| item * 10).collect::<Vec<_>>());
    }

    #[test]
    fn every_item_runs_exactly_once() {
        let items: Vec<usize> = (0..97).collect();
        let runs: Vec<AtomicUsize> = items.iter().map(|_| AtomicUsize::new(0)).collect();
        let out = in_threads(&items, |item| runs[*item].fetch_add(1, Ordering::SeqCst));
        assert_eq!(out.len(), items.len());
        assert!(runs.iter().all(|count| count.load(Ordering::SeqCst) == 1));
    }

    #[test]
    fn a_panic_ends_only_its_item_and_keeps_its_message() {
        let items = ["a", "b", "c", "d", "e", "f"];
        let out = in_threads(&items, |item| {
            assert!(*item != "b", "case {item} differs");
            if *item == "e" {
                panic!("case {item} panicked too");
            }
            item.to_uppercase()
        });
        assert_eq!(out[0], Ok("A".to_owned()));
        assert_eq!(out[1], Err("case b differs".to_owned()));
        assert_eq!(out[4], Err("case e panicked too".to_owned()));
        assert_eq!(out.iter().filter(|outcome| outcome.is_ok()).count(), 4);
    }

    #[test]
    fn no_items_need_no_thread() {
        let out = in_threads(&[] as &[u8], |_| unreachable!("no item"));
        assert!(out.is_empty());
    }

    #[test]
    fn no_more_than_the_fixed_threads_run_at_once() {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let items: Vec<usize> = (0..20).collect();
        in_threads(&items, |_| {
            let at_once = now.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(at_once, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(20));
            now.fetch_sub(1, Ordering::SeqCst);
        });
        assert!(most.load(Ordering::SeqCst) <= CASE_THREADS);
    }
}
