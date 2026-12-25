//! Work spread over the machine's threads, its results kept in order.
//!
//! The threads are rayon's, started once and kept: a frame's or a pen sample's work wakes them
//! rather than starting new ones, which costs more than the work itself when the work is small.
//! Rayon also takes calls from several threads at once and calls from inside the work.

use rayon::prelude::*;

/// `f` of each of `items`, in their order, worked out on several threads at once when there are
/// two items or more. Each result comes from its item alone, so the results are the same however
/// many threads work on them. Work that falls over does so on the caller's thread, once the other
/// threads have left it.
pub fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if items.len() < 2 || rayon::current_num_threads() < 2 {
        return items.iter().map(&f).collect();
    }
    items.par_iter().map(&f).collect()
}

/// `f` on each of `items` in place, on several threads at once when there is `much` to do.
pub fn each_mut<T: Send>(items: &mut [T], much: bool, f: impl Fn(&mut T) + Sync) {
    if !much || items.len() < 2 || rayon::current_num_threads() < 2 {
        items.iter_mut().for_each(f);
    } else {
        items.par_iter_mut().for_each(&f);
    }
}

/// The old way, which starts its own threads for each call: what `map` is checked and timed
/// against.
#[cfg(test)]
fn map_spawned<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).min(items.len());
    if threads < 2 {
        return items.iter().map(&f).collect();
    }
    let next = AtomicUsize::new(0);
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
    use std::time::Instant;

    #[test]
    fn results_come_back_in_their_items_order() {
        let items: Vec<u64> = (0..1000).collect();
        let want: Vec<u64> = items.iter().map(|&i| i * i + 1).collect();
        assert_eq!(map(&items, |&i| i * i + 1), want);
        assert_eq!(map_spawned(&items, |&i| i * i + 1), want);
        assert!(map(&[] as &[u8], |&b| b).is_empty());
        assert_eq!(map(&[7u8], |&b| b + 1), vec![8]);
        // results that own memory, each left in its own item's place
        let names: Vec<String> = (0..257).map(|i| format!("item {i}")).collect();
        assert_eq!(map(&items[..257], |i| format!("item {i}")), names);
    }

    #[test]
    fn items_are_changed_in_place_however_many_threads_work() {
        for much in [false, true] {
            let mut items: Vec<u64> = (0..1000).collect();
            each_mut(&mut items, much, |i| *i = *i * 3 + 1);
            assert!(items.iter().enumerate().all(|(k, i)| *i == k as u64 * 3 + 1), "{much}");
        }
        each_mut(&mut [] as &mut [u8], true, |b| *b += 1);
    }

    #[test]
    fn the_kept_threads_give_what_new_ones_gave() {
        // borrowed things, work of uneven length, calls from inside the work and from several
        // threads at once
        let base: Vec<u64> = (0..300).map(|i| i * 7919 % 1013).collect();
        let f = |&i: &u64| (0..i * 50).fold(i, |a, b| a.wrapping_mul(31).wrapping_add(b ^ base[(b % 300) as usize]));
        let want = map_spawned(&base, f);
        for _ in 0..20 {
            assert_eq!(map(&base, f), want);
        }
        let inner = map(&[1u64, 2, 3, 4], |&k| map(&base, |&i| f(&(i + k))));
        let inner_want: Vec<_> = [1u64, 2, 3, 4].iter().map(|&k| map_spawned(&base, |&i| f(&(i + k)))).collect();
        assert_eq!(inner, inner_want);
        std::thread::scope(|s| {
            let calls: Vec<_> = (0..4).map(|_| s.spawn(|| map(&base, f))).collect();
            for c in calls {
                assert_eq!(c.join().ok(), Some(want.clone()));
            }
        });
        // calls from several threads at once, each with calls from inside its work
        let base = &base;
        std::thread::scope(|s| {
            let calls: Vec<_> =
                (0..4u64).map(|k| s.spawn(move || map(&[k, k + 1], |&j| map(base, |&i| f(&(i + j)))))).collect();
            for (k, c) in (0..4u64).zip(calls) {
                let want: Vec<_> = [k, k + 1].iter().map(|&j| map_spawned(base, |&i| f(&(i + j)))).collect();
                assert_eq!(c.join().ok(), Some(want));
            }
        });
    }

    #[test]
    fn work_that_falls_over_leaves_the_threads_working() {
        let items: Vec<u32> = (0..64).collect();
        for fall_at in [0, 40, 63] {
            let fell = std::panic::catch_unwind(|| {
                map(&items, |&i| {
                    assert!(i != fall_at, "item {fall_at} falls over");
                    i
                })
            });
            // (it falls over on the caller's thread)
            assert!(fell.is_err());
            assert_eq!(map(&items, |&i| i + 1), items.iter().map(|&i| i + 1).collect::<Vec<_>>());
        }
    }

    /// The kept threads against new ones for each call, timed turn about in one run over 64 items
    /// of no work (the start-up alone, the kept threads gone to sleep between calls): measured 77 to
    /// 83 us against 890 to 1004, 11 to 12 times as fast. Run with `--release --ignored --nocapture`.
    #[test]
    #[ignore = "timed: run in release"]
    fn kept_threads_timed() {
        let items: Vec<u32> = (0..64).collect();
        let (mut kept, mut spawned) = (0.0f64, 0.0f64);
        for _ in 0..300 {
            let t = Instant::now();
            std::hint::black_box(map(&items, |&i| i));
            kept += t.elapsed().as_secs_f64();
            let t = Instant::now();
            std::hint::black_box(map_spawned(&items, |&i| i));
            spawned += t.elapsed().as_secs_f64();
        }
        let (kept, spawned) = (kept / 300.0 * 1e6, spawned / 300.0 * 1e6);
        eprintln!(
            "par map of 64 empty items: kept threads {kept:.1} us, new threads {spawned:.1} us, {:.1} times as fast",
            spawned / kept
        );
        assert!(spawned / kept >= 4.0, "too slow: kept threads {kept:.1} us against {spawned:.1} us for new ones");
        assert!(kept < 200.0, "too slow: kept threads {kept:.1} us");
    }
}
