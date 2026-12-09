//! The solution pool of fusion and its pair draws, as the
//! [module documentation](super) describes them.

use std::collections::BTreeSet;

use campion_core::Solution;
use campion_random::SplitMix64;

use crate::exact::ExactCost;
use crate::lns::repair::precedes;
use crate::model::Assignment;

/// The most solutions the pool holds.
const CAPACITY: usize = 8;

/// A solution of the pool, with the serial number that names it in fused
/// pairs.
#[derive(Debug, Clone)]
pub(super) struct Member<C> {
    pub(super) solution: Solution<C, Assignment>,
    pub(super) serial: u64,
}

/// Where an offered solution comes from, which decides whether it enters.
pub(super) enum Entry {
    /// A start source or a refill: it always enters.
    Source,
    /// The fusion of the members with serials `inputs`: it enters when there
    /// is room or it precedes the last member. If the fusion was
    /// `exhausted`, the result counts as fused with both inputs.
    Fusion { inputs: [u64; 2], exhausted: bool },
}

/// Distinct solutions in canonical incumbent order (cost, then lexicographic
/// assignment), and the pairs of them
/// that were fused.
#[derive(Debug)]
pub(super) struct Pool<C> {
    /// Best first.
    members: Vec<Member<C>>,
    /// The serials of each fused pair, smaller first.
    fused: BTreeSet<[u64; 2]>,
    next_serial: u64,
}

impl<C> Default for Pool<C> {
    fn default() -> Self {
        Self {
            members: Vec::new(),
            fused: BTreeSet::new(),
            next_serial: 0,
        }
    }
}

impl<C: ExactCost> Pool<C> {
    /// Returns the incumbent, the first member, if any.
    pub(super) fn best(&self) -> Option<&Solution<C, Assignment>> {
        self.members.first().map(|member| &member.solution)
    }

    /// Returns the incumbent, if any, consuming the pool.
    pub(super) fn into_best(self) -> Option<Solution<C, Assignment>> {
        self.members.into_iter().next().map(|member| member.solution)
    }

    /// Adds `solution` under the rule of `entry`, unless its assignment is in
    /// the pool already.
    pub(super) fn offer(&mut self, solution: Solution<C, Assignment>, entry: Entry) {
        if self
            .members
            .iter()
            .any(|member| member.solution.assignment() == solution.assignment())
        {
            return;
        }
        let enters = match entry {
            Entry::Source => true,
            Entry::Fusion { .. } => self
                .members
                .last()
                .is_none_or(|last| self.members.len() < CAPACITY || precedes(&solution, &last.solution)),
        };
        if !enters {
            return;
        }
        if self.members.len() == CAPACITY {
            self.members.pop();
        }
        let serial = self.next_serial;
        self.next_serial += 1;
        if let Entry::Fusion {
            inputs,
            exhausted: true,
        } = entry
        {
            for input in inputs {
                self.fused.insert([input, serial]);
            }
        }
        let position = self
            .members
            .partition_point(|member| precedes(&member.solution, &solution));
        self.members.insert(position, Member { solution, serial });
    }

    /// Draws a pair of members not fused yet, uniformly, and records it as
    /// fused; returns `None` if every pair was fused.
    pub(super) fn draw_pair(&mut self, random: &mut SplitMix64) -> Option<[Member<C>; 2]> {
        let mut pairs = Vec::new();
        for (index, first) in self.members.iter().enumerate() {
            for second in &self.members[index + 1..] {
                if !self.fused.contains(&serials(first, second)) {
                    pairs.push([first, second]);
                }
            }
        }
        if pairs.is_empty() {
            return None;
        }
        let count = u64::try_from(pairs.len()).expect("a pool has few pairs");
        let index = usize::try_from(random.below(count)).expect("the index is below the pair count");
        let [first, second] = pairs[index];
        self.fused.insert(serials(first, second));
        Some([first.clone(), second.clone()])
    }
}

/// Returns the serials of `first` and `second`, smaller first.
fn serials<C>(first: &Member<C>, second: &Member<C>) -> [u64; 2] {
    let mut serials = [first.serial, second.serial];
    serials.sort_unstable();
    serials
}
