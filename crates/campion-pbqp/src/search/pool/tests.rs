//! The pool against a model of its regions, under random interleavings of
//! simulated workers that take, return and hand back leases while the
//! incumbent's bound falls.

use campion_testkit::property_config;
use proptest::prelude::*;

use super::*;

/// The deepest region that a simulated worker leaves branches open below.
const MAX_DEPTH: usize = 5;

/// One step of an interleaving.
#[derive(Debug, Clone)]
enum Step {
    /// A worker asks for work.
    Take,
    /// The lease at this index of the outstanding ones returns a probe drawn
    /// from the seed.
    Merge { index: usize, seed: u64 },
    /// The lease at this index returns untouched.
    Requeue { index: usize },
    /// A worker improves the incumbent to this cost, if it is lower.
    Improve { cost: i64 },
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        3 => Just(Step::Take),
        3 => (any::<usize>(), any::<u64>()).prop_map(|(index, seed)| Step::Merge { index, seed }),
        1 => any::<usize>().prop_map(|index| Step::Requeue { index }),
        1 => (0..40_i64).prop_map(|cost| Step::Improve { cost }),
    ];
    proptest::collection::vec(step, 0..60)
}

/// A region the model knows of: its path and bound.
#[derive(Debug, Clone, PartialEq)]
struct Region {
    path: Vec<u8>,
    bound: i64,
}

/// What the pool should hold, kept by brute force.
#[derive(Debug, Default)]
struct Model {
    queued: Vec<Region>,
    leased: Vec<(Lease<u8, i64>, Region)>,
    /// Every cutoff recorded and every abandoned bound.
    caps: Vec<i64>,
    /// The regions ever queued, and those closed by a probe or by pruning.
    created: usize,
    closed: usize,
}

/// The pool, its model and the incumbent's bound.
struct Run {
    pool: Pool<u8, i64>,
    model: Model,
    upper_bound: i64,
}

impl Run {
    fn new() -> Self {
        let mut model = Model::default();
        model.queued.push(Region {
            path: Vec::new(),
            bound: 0,
        });
        model.created = 1;
        Self {
            pool: Pool::new(),
            model,
            upper_bound: i64::MAX,
        }
    }

    fn step(&mut self, step: &Step) -> Result<(), TestCaseError> {
        match *step {
            Step::Take => {
                self.take()?;
            }
            Step::Merge { index, seed } => {
                if !self.model.leased.is_empty() {
                    self.merge(index % self.model.leased.len(), seed);
                }
            }
            Step::Requeue { index } => {
                if !self.model.leased.is_empty() {
                    let (lease, region) = self.model.leased.swap_remove(index % self.model.leased.len());
                    self.pool.requeue(lease.id);
                    self.model.queued.push(region);
                }
            }
            Step::Improve { cost } => self.upper_bound = self.upper_bound.min(cost),
        }
        self.check_bound()
    }

    /// Takes work and checks the answer against the model.
    fn take(&mut self) -> Result<Take<u8, i64>, TestCaseError> {
        let has_root = self.model.queued.iter().any(|region| region.path.is_empty());
        if !has_root
            && let Some(least) = self.model.queued.iter().map(|region| region.bound).min()
            && least >= self.upper_bound
        {
            self.model.closed += self.model.queued.len();
            self.model.queued.clear();
            self.model.caps.push(self.upper_bound);
        }
        let take = self.pool.take(self.upper_bound, self.upper_bound);
        match &take {
            Take::Lease(lease) => {
                let least = self.model.queued.iter().map(|region| region.bound).min();
                let position = self
                    .model
                    .queued
                    .iter()
                    .position(|region| region.path == lease.path)
                    .expect("a leased region is queued");
                let region = self.model.queued.swap_remove(position);
                prop_assert_eq!(region.bound, lease.bound);
                if !region.path.is_empty() {
                    prop_assert_eq!(Some(region.bound), least, "the least bound is leased first");
                }
                self.model.leased.push((lease.clone(), region));
            }
            Take::Wait => {
                prop_assert!(self.model.queued.is_empty());
                prop_assert!(!self.model.leased.is_empty(), "a lease is outstanding");
            }
            Take::Done => {
                prop_assert!(self.model.queued.is_empty() && self.model.leased.is_empty());
            }
        }
        prop_assert_eq!(
            self.pool.is_exhausted(),
            self.model.queued.is_empty() && self.model.leased.is_empty()
        );
        Ok(take)
    }

    /// Returns a probe of the lease at `index`, drawn from `seed`: open
    /// branches at the leased depth and the one below, unless the region is
    /// deep enough to exhaust, an abandoned bound now and then, and the
    /// current bound as its cutoff.
    fn merge(&mut self, index: usize, seed: u64) {
        let (lease, region) = self.model.leased.swap_remove(index);
        let mut draw = Draw(seed);
        let depth = region.path.len();
        let mut probe = Probe {
            lease: lease.id,
            below: Vec::new(),
            open: Vec::new(),
            abandoned: i64::MAX,
            cutoff: self.upper_bound,
        };
        if depth < MAX_DEPTH {
            let levels = 1 + draw.below(2) as usize;
            for level in 0..levels {
                if level > 0 {
                    probe.below.push(draw.below(4) as u8);
                }
                for sibling in 0..draw.below(3) {
                    // Distinct from each other and from the decisions below.
                    let decision = 4 + sibling as u8;
                    let bound = region.bound + draw.below(5) as i64;
                    probe.open.push(Opened {
                        depth: depth + level,
                        decision,
                        bound,
                    });
                    let mut path = region.path.clone();
                    path.extend(&probe.below[..level]);
                    path.push(decision);
                    self.model.queued.push(Region { path, bound });
                    self.model.created += 1;
                }
            }
        }
        if draw.below(8) == 0 {
            probe.abandoned = region.bound + draw.below(3) as i64;
            self.model.caps.push(probe.abandoned);
        }
        self.model.caps.push(probe.cutoff);
        self.model.closed += 1;
        self.pool.merge(probe);
    }

    /// Checks that the pool's bound is the least of every cap and of the
    /// bound of every region not yet closed.
    fn check_bound(&self) -> Result<(), TestCaseError> {
        let regions = self
            .model
            .queued
            .iter()
            .chain(self.model.leased.iter().map(|(_, region)| region));
        let expected = regions
            .map(|region| region.bound)
            .chain(self.model.caps.iter().copied())
            .min()
            .unwrap_or(i64::MAX);
        prop_assert_eq!(self.pool.bound(), expected);
        Ok(())
    }

    /// Returns every outstanding lease exhausted and takes until done.
    fn drain(&mut self) -> Result<(), TestCaseError> {
        loop {
            while !self.model.leased.is_empty() {
                self.merge(0, 0);
                self.check_bound()?;
            }
            if self.take()? == Take::Done {
                return Ok(());
            }
        }
    }
}

/// A small deterministic generator of draws.
struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_pool_closes_every_region_and_bounds_those_still_open(steps in steps()) {
        let mut run = Run::new();
        for step in &steps {
            run.step(step)?;
        }
        run.drain()?;
        prop_assert_eq!(run.model.closed, run.model.created);
        prop_assert!(run.pool.is_root_explored());
    }
}

#[test]
fn a_probe_returns_its_open_branches_below_the_lease() {
    let mut pool = Pool::<u8, i64>::new();
    let Take::Lease(root) = pool.take(i64::MAX, i64::MAX) else {
        panic!("the root is queued");
    };
    assert!(root.path.is_empty());
    assert_eq!(pool.take(i64::MAX, i64::MAX), Take::Wait);
    pool.merge(Probe {
        lease: root.id,
        below: vec![1],
        open: vec![
            Opened {
                depth: 1,
                decision: 2,
                bound: 4,
            },
            Opened {
                depth: 0,
                decision: 3,
                bound: 5,
            },
        ],
        abandoned: i64::MAX,
        cutoff: 9,
    });
    assert!(pool.is_root_explored());
    assert_eq!(pool.bound(), 4);
    let Take::Lease(first) = pool.take(9, 9) else {
        panic!("two regions are queued");
    };
    assert_eq!((first.path, first.bound), (vec![1, 2], 4));
    assert_eq!(pool.bound(), 4, "a leased region counts at its bound");
    pool.requeue(first.id);
    let Take::Lease(again) = pool.take(9, 9) else {
        panic!("the region is queued again");
    };
    assert_eq!(again.path, vec![1, 2]);
    // The incumbent falls to 5, which prunes the region of bound 5 while
    // the region of bound 4 is out.
    assert_eq!(pool.take(5, 5), Take::Wait);
    assert_eq!(pool.bound(), 4);
    pool.merge(Probe {
        lease: again.id,
        below: Vec::new(),
        open: Vec::new(),
        abandoned: i64::MAX,
        cutoff: 5,
    });
    assert_eq!(pool.take(5, 5), Take::Done);
    assert_eq!(pool.bound(), 5, "closing the queue records its cutoff");
}
