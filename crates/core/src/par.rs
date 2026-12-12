//! Work spread over the machine's threads, its results kept in order.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many threads may work at once: the machine's, asked once.
fn threads_most() -> usize {
    static MOST: OnceLock<usize> = OnceLock::new();
    *MOST.get_or_init(|| std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get))
}

/// `f` of each of `items`, in their order, worked out on several threads at once when there are
/// two items or more. Each result comes from its item alone, so the results are the same however
/// many threads work on them.
pub(crate) fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads_most().min(items.len());
    if threads < 2 {
        return items.iter().map(&f).collect();
    }
    let next = AtomicUsize::new(0);
    // each thread takes the next item nobody has yet, until none are left
    let work = || {
        let mut mine = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else { break };
            mine.push((i, f(item)));
        }
        mine
    };
    let finished = std::thread::scope(|s| {
        let others: Vec<_> =
            (1..threads).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, work).ok()).collect();
        let mut finished = vec![work()];
        finished.extend(others.into_iter().filter_map(|t| t.join().ok()));
        finished
    });
    let mut out: Vec<Option<R>> = items.iter().map(|_| None).collect();
    for (i, r) in finished.into_iter().flatten() {
        if let Some(slot) = out.get_mut(i) {
            *slot = Some(r);
        }
    }
    // (a thread that fell over leaves its items to be worked out here)
    out.into_iter().zip(items).map(|(r, item)| r.unwrap_or_else(|| f(item))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_come_back_in_their_items_order() {
        let items: Vec<u64> = (0..1000).collect();
        let out = map(&items, |&i| i * i + 1);
        assert_eq!(out, items.iter().map(|&i| i * i + 1).collect::<Vec<_>>());
        assert!(map(&[] as &[u8], |&b| b).is_empty());
        assert_eq!(map(&[7u8], |&b| b + 1), vec![8]);
    }
}
