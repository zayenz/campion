//! The shared incumbent: the best known cost and its assignment.
//!
//! Every solve shares one [`Incumbent`] between its workers, even when there
//! is only one. Solutions arrive through [`offer`](Incumbent::offer), which
//! compares each with the stored cost, and a worker checks
//! [`epoch`](Incumbent::epoch) at its safe points to see whether the
//! incumbent changed. The epoch read takes no lock for any cost type; the cost
//! comparison takes none for i64 and f64 (see **Cost cell**). [`best`](Incumbent::best)
//! returns the accepted [`Solution`] itself, shared rather than copied, for
//! solution-guided value ordering and as the source of LNS.
//!
//! **Pruning contract.** Search prunes only with bounds read from the
//! incumbent, and offers each solution it finds before it uses that cost as a
//! bound. The incumbent then never costs more than any bound in use, so an
//! exhausted search proves it optimal. A private bound that was never offered
//! must not prune. This type trusts the cost an offer
//! carries: the PBQP caller evaluates the assignment against the original
//! instance first, which keeps this type free of PBQP types.
//!
//! **Versions.** Each accepted offer, including an equal-cost replacement,
//! makes a new immutable [`Solution`] numbered by the next epoch, from 1; a
//! rejected offer changes nothing. A reader holds one `Arc` to one solution,
//! so its cost, assignment and epoch always come from the same offer.
//!
//! **Resets.** A private incumbent, which no other thread reads or offers
//! to, can be [`reset`](Incumbent::reset) to a given solution, or to none,
//! whatever its cost, under the next epoch. Deterministic parallel search
//! resets the incumbent of a worker to the round's at the start of each
//! task, so that the task never sees what the worker found before. A reset
//! may raise the cost, so it is no `fetch_min`, and the cost and epoch
//! below hold for an incumbent that is never reset.
//!
//! **Consistency.** The solution is swapped under one lock, and the atomic
//! cost and epoch are copies of the locked solution's that only a writer
//! holding the lock stores, after the swap. A lock-free read therefore never
//! runs ahead of the stored solution: a later [`best`](Incumbent::best)
//! returns that solution or a newer one. The locked cost never rises, so the
//! atomic cost never rises either (monotonic `fetch_min` semantics). A stale
//! read sees an earlier, higher cost, which prunes less but never wrongly. A
//! `fetch_min` before taking the lock would publish a cost whose assignment
//! is not stored yet.
//!
//! **Ties.** An offer at the stored cost replaces the assignment exactly when
//! its assignment is lexicographically smaller, and keeps the stored cost.
//! The kept assignment is then the least among the cheapest offers, whatever
//! order they arrive in, which deterministic mode needs. The rule is
//! always on: an equal-cost offer takes the lock, but a strategy rarely makes
//! one, because it prunes against the incumbent.
//!
//! **Cost cell.** i64 and f64 costs sit in an atomic word. Rust has no stable
//! 128-bit atomic, so an i128 cost sits in a `Mutex<i128>` instead, and a
//! [`Lex`] cost likewise in a mutex. Search never reads the cost while
//! pruning: it checks the epoch, which stays atomic, and adopts a changed
//! incumbent through [`best`](Incumbent::best), which locks anyway. Only an
//! offer's early rejection reads the cost, in place under the cell's lock, so
//! the lock is short, taken once per offer, and copies no cost out of the
//! cell. A seqlock would save that lock at the price of a hand-proved
//! ordering argument, and a torn read could reject a valid offer. The cell
//! keeps the copy rules below: it is stored only by a writer holding `best`,
//! after the swap, and readers lock only the cell, so the locks cannot
//! deadlock.
//!
//! Costs are compared exactly; the f64 pruning tolerance applies to bounds,
//! not here.

use std::fmt::Debug;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use campion_core::{Cost, HeapLex, Lex};

// Parallel workers share one incumbent.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Incumbent<i64, usize>>();
    assert_send_sync::<Incumbent<f64, usize>>();
    assert_send_sync::<Incumbent<i128, usize>>();
    assert_send_sync::<Incumbent<Lex<8>, usize>>();
    assert_send_sync::<Incumbent<HeapLex, usize>>();
};

/// The best known solution of a solve, shared between its workers.
#[derive(Debug)]
pub(crate) struct Incumbent<C: SharedCost, V> {
    /// A copy of the stored solution's cost, or ∞ without one.
    cost: C::Cell,
    /// The stored solution's epoch, or without one that of the last reset,
    /// 0 if none.
    epoch: AtomicU64,
    best: Mutex<Option<Arc<Solution<C, V>>>>,
}

/// An accepted assignment, its cost and the epoch that numbers it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Solution<C, V> {
    pub(crate) cost: C,
    pub(crate) assignment: Vec<V>,
    pub(crate) epoch: u64,
}

/// A cost that threads can share through a cell, the incumbent's copy of its
/// stored cost (see **Cost cell**).
pub(crate) trait SharedCost: Cost {
    type Cell: Debug + Send + Sync;

    fn cell(cost: Self) -> Self::Cell;
    fn load(cell: &Self::Cell) -> Self;
    /// Stores `cost` in `cell`, reusing the cell's storage.
    fn store(cell: &Self::Cell, cost: &Self);

    /// Returns whether this cost lies above the cost in `cell`. A cell behind
    /// a lock compares in place rather than copying its cost out.
    fn is_above(&self, cell: &Self::Cell) -> bool {
        *self > Self::load(cell)
    }
}

// Relaxed suffices for the atomic cells: they guard no data. A writer stores
// them under the incumbent's lock, so a lock taken after a load follows that
// writer's, and `best` then returns its solution or a newer one.

impl SharedCost for i64 {
    type Cell = AtomicU64;

    fn cell(cost: Self) -> AtomicU64 {
        AtomicU64::new(cost.cast_unsigned())
    }

    fn load(cell: &AtomicU64) -> Self {
        cell.load(Ordering::Relaxed).cast_signed()
    }

    fn store(cell: &AtomicU64, cost: &Self) {
        cell.store(cost.cast_unsigned(), Ordering::Relaxed);
    }
}

impl SharedCost for f64 {
    type Cell = AtomicU64;

    fn cell(cost: Self) -> AtomicU64 {
        AtomicU64::new(cost.to_bits())
    }

    fn load(cell: &AtomicU64) -> Self {
        f64::from_bits(cell.load(Ordering::Relaxed))
    }

    fn store(cell: &AtomicU64, cost: &Self) {
        cell.store(cost.to_bits(), Ordering::Relaxed);
    }
}

impl SharedCost for i128 {
    type Cell = Mutex<i128>;

    fn cell(cost: Self) -> Mutex<i128> {
        Mutex::new(cost)
    }

    fn load(cell: &Mutex<i128>) -> Self {
        load_locked(cell)
    }

    fn store(cell: &Mutex<i128>, cost: &Self) {
        store_locked(cell, cost);
    }

    fn is_above(&self, cell: &Mutex<i128>) -> bool {
        is_above_locked(self, cell)
    }
}

impl<const K: usize> SharedCost for Lex<K> {
    type Cell = Mutex<Lex<K>>;

    fn cell(cost: Self) -> Mutex<Lex<K>> {
        Mutex::new(cost)
    }

    fn load(cell: &Mutex<Lex<K>>) -> Self {
        load_locked(cell)
    }

    fn store(cell: &Mutex<Lex<K>>, cost: &Self) {
        store_locked(cell, cost);
    }

    fn is_above(&self, cell: &Mutex<Lex<K>>) -> bool {
        is_above_locked(self, cell)
    }
}

impl SharedCost for HeapLex {
    type Cell = Mutex<HeapLex>;

    fn cell(cost: Self) -> Mutex<HeapLex> {
        Mutex::new(cost)
    }

    fn load(cell: &Mutex<HeapLex>) -> Self {
        load_locked(cell)
    }

    fn store(cell: &Mutex<HeapLex>, cost: &Self) {
        store_locked(cell, cost);
    }

    fn is_above(&self, cell: &Mutex<HeapLex>) -> bool {
        is_above_locked(self, cell)
    }
}

// A plain value carries no invariant that a panic could break, so a poisoned
// cell is still read and written.

fn load_locked<C: Clone>(cell: &Mutex<C>) -> C {
    cell.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn store_locked<C: Clone>(cell: &Mutex<C>, cost: &C) {
    cell.lock().unwrap_or_else(PoisonError::into_inner).clone_from(cost);
}

fn is_above_locked<C: PartialOrd>(cost: &C, cell: &Mutex<C>) -> bool {
    *cost > *cell.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<C: SharedCost, V: Ord + Clone> Incumbent<C, V> {
    /// An incumbent without a solution, whose cost is ∞ and epoch 0.
    pub(crate) fn new() -> Self {
        Self {
            cost: C::cell(C::INFINITY),
            epoch: AtomicU64::new(0),
            best: Mutex::new(None),
        }
    }

    /// The cost of the best solution, or ∞ without one. It takes no lock for
    /// i64 and f64, and may briefly lag behind a concurrent offer.
    #[cfg(test)]
    pub(crate) fn cost(&self) -> C {
        C::load(&self.cost)
    }

    /// The epoch of the best solution, or 0 without one. It takes no lock, and
    /// may briefly lag behind a concurrent offer.
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Relaxed)
    }

    /// The best solution, if there is one, shared with the incumbent.
    pub(crate) fn best(&self) -> Option<Arc<Solution<C, V>>> {
        self.lock().clone()
    }

    /// Offers an assignment with its cost, and returns whether it became the
    /// best solution: it costs less than the stored one, or the same with a
    /// lexicographically smaller assignment. An offer at ∞ is not a solution
    /// and is never accepted. The caller has checked that `cost` is the cost
    /// of `assignment`.
    ///
    /// # Panics
    ///
    /// Panics if `cost` is NaN or negative infinity, which no solution costs.
    pub(crate) fn offer(&self, cost: C, assignment: &[V]) -> bool {
        assert!(cost.is_valid(), "an offered cost must be valid: {cost:?}");
        // The atomic cost is never below the locked one, so this rejects
        // without the lock only offers that the locked check would reject.
        if cost.is_infinite() || cost.is_above(&self.cost) {
            return false;
        }
        let mut best = self.lock();
        let (kept_cost, epoch) = match best.as_deref() {
            // An incumbent never reset stores epoch 0 here.
            None => (cost, self.epoch.load(Ordering::Relaxed) + 1),
            Some(stored) if cost < stored.cost => (cost, stored.epoch + 1),
            // Keeps the stored cost, whose bits can differ, as those of -0.0
            // and 0.0 do.
            Some(stored) if cost == stored.cost && assignment < stored.assignment.as_slice() => {
                (stored.cost.clone(), stored.epoch + 1)
            }
            Some(_) => return false,
        };
        let stored = best.insert(Arc::new(Solution {
            cost: kept_cost,
            assignment: assignment.to_vec(),
            epoch,
        }));
        C::store(&self.cost, &stored.cost);
        self.epoch.store(epoch, Ordering::Relaxed);
        true
    }

    /// Replaces the best solution with `best`, a cost and its assignment, or
    /// with none, whatever the stored cost, under the next epoch, so that a
    /// reader that checks the epoch sees the change.
    ///
    /// Only a private incumbent may be reset: a bound read before the reset
    /// can be below the new cost, which the pruning contract forbids for a
    /// shared one. A search that resets its incumbent must therefore not
    /// rely on bounds it read before; deterministic search resets only
    /// between tasks, and each task replays its path afresh.
    pub(crate) fn reset(&self, best: Option<(C, &[V])>) {
        let mut stored = self.lock();
        let epoch = self.epoch.load(Ordering::Relaxed) + 1;
        *stored = best.map(|(cost, assignment)| {
            assert!(
                cost.is_valid() && !cost.is_infinite(),
                "a stored cost must be finite: {cost:?}"
            );
            Arc::new(Solution {
                cost,
                assignment: assignment.to_vec(),
                epoch,
            })
        });
        match stored.as_deref() {
            Some(solution) => C::store(&self.cost, &solution.cost),
            None => C::store(&self.cost, &C::INFINITY),
        }
        self.epoch.store(epoch, Ordering::Relaxed);
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<Solution<C, V>>>> {
        self.best.lock().expect("no thread panics while holding the incumbent")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::AtomicBool;
    use std::thread;

    use super::*;

    fn solution<C>(cost: C, assignment: &[usize], epoch: u64) -> Solution<C, usize> {
        Solution {
            cost,
            assignment: assignment.to_vec(),
            epoch,
        }
    }

    /// Offers `first` and then `second`, both of cost `cost`, and checks that
    /// the smaller assignment is kept and that each acceptance moves the epoch.
    fn assert_tie_keeps_smaller<C: SharedCost + Copy + PartialEq>(cost: C, first: &[usize], second: &[usize]) {
        let incumbent = Incumbent::new();
        assert!(incumbent.offer(cost, first));
        let replaced = second < first;
        assert_eq!(incumbent.offer(cost, second), replaced);
        let epoch = if replaced { 2 } else { 1 };
        assert_eq!(
            incumbent.best().as_deref(),
            Some(&solution(cost, first.min(second), epoch))
        );
        assert_eq!(incumbent.cost(), cost);
        assert_eq!(incumbent.epoch(), epoch);
    }

    fn assert_sequential_rules<C: SharedCost + Copy + PartialEq>(cost: impl Fn(i64) -> C) {
        let incumbent = Incumbent::new();
        assert_eq!(incumbent.cost(), C::INFINITY);
        assert_eq!(incumbent.epoch(), 0);
        assert_eq!(incumbent.best(), None);

        assert!(incumbent.offer(cost(5), &[1, 2]));
        assert_eq!(incumbent.best().as_deref(), Some(&solution(cost(5), &[1, 2], 1)));
        assert_eq!(incumbent.cost(), cost(5));
        assert_eq!(incumbent.epoch(), 1);

        assert!(!incumbent.offer(cost(6), &[0, 0]));
        assert!(!incumbent.offer(cost(5), &[1, 2]));
        assert!(!incumbent.offer(cost(5), &[1, 3]));
        assert!(!incumbent.offer(C::INFINITY, &[0, 0]));
        assert_eq!(incumbent.best().as_deref(), Some(&solution(cost(5), &[1, 2], 1)));
        assert_eq!(incumbent.epoch(), 1);

        assert!(incumbent.offer(cost(4), &[2, 2]));
        assert_eq!(incumbent.best().as_deref(), Some(&solution(cost(4), &[2, 2], 2)));
        assert_eq!(incumbent.cost(), cost(4));
        assert_eq!(incumbent.epoch(), 2);

        assert_tie_keeps_smaller(cost(3), &[0, 2], &[0, 1]);
        assert_tie_keeps_smaller(cost(3), &[0, 1], &[0, 2]);
    }

    /// Runs `offers(thread)` on several threads at once, and returns how many
    /// of their offers were accepted.
    fn offer_concurrently<C, O>(
        incumbent: &Incumbent<C, usize>,
        threads: usize,
        offers: impl Fn(usize) -> O + Sync,
    ) -> u64
    where
        C: SharedCost + Copy + Send + Sync,
        O: IntoIterator<Item = (C, Vec<usize>)>,
    {
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads)
                .map(|thread| {
                    let offers = &offers;
                    scope.spawn(move || {
                        offers(thread)
                            .into_iter()
                            .map(|(cost, assignment)| u64::from(incumbent.offer(cost, &assignment)))
                            .sum::<u64>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("an offering thread finishes"))
                .sum()
        })
    }

    /// Offers many solutions from several threads, with many ties at the
    /// cheapest cost, and checks that the least (cost, assignment) is kept and
    /// that the epoch counts the accepted offers.
    fn assert_concurrent_offers_keep_least<C: SharedCost + Copy + PartialEq + Send + Sync>(
        cost: impl Fn(i64) -> C + Sync,
    ) {
        const THREADS: usize = 8;
        const OFFERS: usize = 2_000;
        // A deterministic spread of costs in 0..40 and assignments over 0..4.
        let offer = |thread: usize, index: usize| {
            let mix = ((thread * OFFERS + index) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let assignment = vec![
                (mix >> 20_i64) as usize % 4,
                (mix >> 30) as usize % 4,
                (mix >> 40) as usize % 4,
            ];
            ((mix >> 50) as i64 % 40, assignment)
        };
        let least = (0..THREADS)
            .flat_map(|thread| (0..OFFERS).map(move |index| offer(thread, index)))
            .min()
            .expect("there are offers");

        let incumbent = Incumbent::new();
        let accepted = offer_concurrently(&incumbent, THREADS, |thread| {
            let (cost, offer) = (&cost, &offer);
            (0..OFFERS).map(move |index| {
                let (offered, assignment) = offer(thread, index);
                (cost(offered), assignment)
            })
        });

        assert_eq!(
            incumbent.best().as_deref(),
            Some(&solution(cost(least.0), &least.1, accepted))
        );
        assert_eq!(incumbent.cost(), cost(least.0));
        assert_eq!(incumbent.epoch(), accepted);
    }

    /// Offers the same equal-cost assignments from several threads, half in
    /// each order, and checks that the smallest is kept and that the epoch
    /// counts the accepted offers, replacements included.
    fn assert_concurrent_ties_keep_smallest<C: SharedCost + Copy + PartialEq + Send + Sync>(cost: C) {
        let assignments: Vec<Vec<usize>> = (0..200).map(|i| vec![i / 10, i % 10]).collect();

        let incumbent = Incumbent::new();
        let accepted = offer_concurrently(&incumbent, 8, |thread| {
            let mut order: Vec<(C, Vec<usize>)> = assignments
                .iter()
                .map(|assignment| (cost, assignment.clone()))
                .collect();
            if thread.is_multiple_of(2) {
                order.reverse();
            }
            order
        });

        // The ascending threads offer [0, 0] first, so at least one offer was
        // accepted, and every later acceptance was a tie replacement.
        assert!(accepted >= 1);
        assert_eq!(incumbent.best().as_deref(), Some(&solution(cost, &[0, 0], accepted)));
        assert_eq!(incumbent.cost(), cost);
        assert_eq!(incumbent.epoch(), accepted);
    }

    /// Readers poll the incumbent while several threads offer, and check that
    /// every solution they see is one accepted offer: its assignment is the
    /// one offered with its cost, each epoch names a single solution, and later
    /// epochs hold strictly smaller (cost, assignment) pairs. The lock-free
    /// cost and epoch never run ahead of the solution read after them.
    fn assert_readers_see_whole_solutions<C: SharedCost + Copy + PartialEq + Send + Sync>(
        cost: impl Fn(i64) -> C + Sync,
    ) {
        const OFFERERS: usize = 4;
        const READERS: usize = 4;
        const STEPS: i64 = 20_000;
        // The assignment of an offer starts with its unscaled cost; the second
        // value makes ties, offered in both orders.
        let offers = |thread: usize| {
            let cost = &cost;
            (0..STEPS).rev().flat_map(move |step| {
                let ties = if thread.is_multiple_of(2) { [1, 0] } else { [0, 1] };
                ties.map(|tie| (cost(step), vec![step as usize, tie]))
            })
        };

        let incumbent = Incumbent::new();
        let done = AtomicBool::new(false);
        // Offers start once every reader is polling.
        let started = Barrier::new(READERS + 1);
        let (accepted, seen) = thread::scope(|scope| {
            let readers: Vec<_> = (0..READERS)
                .map(|_| {
                    let (incumbent, done, started, cost) = (&incumbent, &done, &started, &cost);
                    scope.spawn(move || {
                        let mut seen = Vec::new();
                        started.wait();
                        while !done.load(Ordering::Relaxed) {
                            let (bound, epoch) = (incumbent.cost(), incumbent.epoch());
                            let Some(best) = incumbent.best() else { continue };
                            assert!(best.epoch >= epoch, "the epoch ran ahead of its solution");
                            assert!(best.cost <= bound, "the cost ran ahead of its solution");
                            assert!(
                                best.cost == cost(best.assignment[0] as i64),
                                "a solution mixes two offers"
                            );
                            seen.push(best);
                        }
                        seen
                    })
                })
                .collect();
            started.wait();
            let accepted = offer_concurrently(&incumbent, OFFERERS, offers);
            done.store(true, Ordering::Relaxed);
            let seen: Vec<Arc<Solution<C, usize>>> = readers
                .into_iter()
                .flat_map(|reader| reader.join().expect("a reading thread finishes"))
                .collect();
            (accepted, seen)
        });

        let mut seen: Vec<(u64, Vec<usize>)> = seen.iter().map(|best| (best.epoch, best.assignment.clone())).collect();
        seen.sort();
        seen.dedup();
        for pair in seen.windows(2) {
            let [(earlier_epoch, earlier), (later_epoch, later)] = pair else {
                unreachable!()
            };
            assert_ne!(earlier_epoch, later_epoch, "one epoch names two solutions");
            assert!(later < earlier, "a later epoch holds a solution that is not better");
        }
        assert_eq!(incumbent.epoch(), accepted);
        assert_eq!(incumbent.best().as_deref(), Some(&solution(cost(0), &[0, 0], accepted)));
    }

    #[test]
    fn i64_offers_follow_the_rules() {
        assert_sequential_rules(|cost| cost);
    }

    #[test]
    fn f64_offers_follow_the_rules() {
        assert_sequential_rules(|cost| cost as f64 * 0.5);
    }

    #[test]
    fn f64_tie_keeps_the_stored_cost() {
        let incumbent = Incumbent::new();
        assert!(incumbent.offer(0.0, &[1]));
        assert!(incumbent.offer(-0.0, &[0]));
        assert!(incumbent.cost().is_sign_positive());
        let best = incumbent.best().expect("an offer was accepted");
        assert!(best.cost.is_sign_positive());
        assert_eq!(best.assignment, [0_i64]);
    }

    #[test]
    fn a_reset_replaces_the_solution_under_a_new_epoch() {
        let incumbent = Incumbent::new();
        assert!(incumbent.offer(3, &[1]));
        incumbent.reset(Some((5, &[2])));
        assert_eq!(incumbent.cost(), 5, "a reset may raise the cost");
        assert_eq!(incumbent.epoch(), 2);
        incumbent.reset(None);
        assert_eq!((incumbent.cost(), incumbent.epoch()), (i64::MAX, 3));
        assert!(incumbent.best().is_none());
        assert!(incumbent.offer(7, &[0]));
        assert_eq!(incumbent.epoch(), 4, "epochs keep rising after a reset to none");
    }

    #[test]
    #[should_panic(expected = "an offered cost must be valid")]
    fn f64_refuses_a_nan_offer() {
        Incumbent::new().offer(f64::NAN, &[0]);
    }

    #[test]
    fn readers_share_the_stored_solution() {
        let incumbent = Incumbent::new();
        incumbent.offer(5_i64, &[1, 2]);
        let first = incumbent.best().expect("an offer was accepted");
        assert!(Arc::ptr_eq(&first, &incumbent.best().expect("an offer was accepted")));
        incumbent.offer(4, &[1, 2]);
        assert!(!Arc::ptr_eq(&first, &incumbent.best().expect("an offer was accepted")));
        assert_eq!(*first, solution(5, &[1, 2], 1));
    }

    #[test]
    fn i64_concurrent_offers_keep_the_least() {
        assert_concurrent_offers_keep_least(|cost| cost);
    }

    #[test]
    fn f64_concurrent_offers_keep_the_least() {
        assert_concurrent_offers_keep_least(|cost| cost as f64 * 0.5);
    }

    #[test]
    fn i64_concurrent_ties_keep_the_smallest() {
        assert_concurrent_ties_keep_smallest(7_i64);
    }

    #[test]
    fn f64_concurrent_ties_keep_the_smallest() {
        assert_concurrent_ties_keep_smallest(3.5_f64);
    }

    #[test]
    fn i64_readers_see_whole_solutions() {
        assert_readers_see_whole_solutions(|cost| cost);
    }

    /// An i128 cost whose high and low 64-bit halves both change with
    /// `cost`, so that a torn read would show.
    fn wide(cost: i64) -> i128 {
        (i128::from(cost) << 64) + i128::from(cost)
    }

    #[test]
    fn i128_offers_follow_the_rules() {
        assert_sequential_rules(wide);
    }

    #[test]
    fn i128_concurrent_offers_keep_the_least() {
        assert_concurrent_offers_keep_least(wide);
    }

    #[test]
    fn i128_concurrent_ties_keep_the_smallest() {
        assert_concurrent_ties_keep_smallest(wide(7));
    }

    #[test]
    fn i128_readers_see_whole_solutions() {
        assert_readers_see_whole_solutions(wide);
    }

    #[test]
    fn f64_readers_see_whole_solutions() {
        assert_readers_see_whole_solutions(|cost| cost as f64 * 0.5);
    }

    /// Once the incumbent holds a heap cost, offers store into its storage,
    /// so they allocate as often as the same offers of a `Copy` cost.
    #[test]
    fn heap_cost_offers_reuse_the_stored_cost() {
        fn allocations<C: SharedCost>(cost: impl Fn(i64, i64) -> C) -> usize {
            let incumbent = Incumbent::<C, usize>::new();
            assert!(incumbent.offer(cost(5, 1), &[0]));
            let (better, worse) = (cost(3, 2), cost(9, 0));
            campion_testkit::allocations_in(|| {
                assert!(incumbent.offer(better, &[1]));
                assert!(!incumbent.offer(worse, &[0]));
            })
        }
        let heap = allocations(|first, second| HeapLex::new(vec![first, second]));
        let lex = allocations(|first, second| Lex::new([first, second]));
        assert_eq!(heap, lex);
    }
}
