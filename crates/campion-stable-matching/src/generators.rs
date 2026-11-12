//! Seeded instance generators, shared by tests and benchmarks, behind the
//! `generators` feature.
//!
//! The same parameters and seed give the same instance on every platform and in
//! every release, so benchmark manifests can pin it by checksum. The generators
//! carry their own small random number generator.
//!
//! Both generators draw each pair of agents as acceptable with a chance of
//! `acceptance_percent` in a hundred, so 100 gives complete lists, and then give
//! every agent a uniformly random order of the agents it accepts. Acceptability
//! is mutual by construction.
//!
//! ```
//! use campion_stable_matching::AgentId;
//! use campion_stable_matching::generators::{UniformRoommates, UniformTwoSided};
//!
//! let hospitals = UniformTwoSided { proposers: 6, receivers: 2, acceptance_percent: 100, max_capacity: 3 };
//! let instance = hospitals.generate(42)?;
//! assert_eq!(instance.proposer_list(AgentId::new(0)).len(), 2);
//! assert_eq!(instance, hospitals.generate(42)?);
//!
//! let roommates = UniformRoommates { agents: 4, acceptance_percent: 50 };
//! assert_eq!(roommates.generate(7)?, roommates.generate(7)?);
//! # Ok::<(), campion_stable_matching::generators::GeneratorError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{AgentId, Roommates, TwoSided};

/// The parameters of a uniformly random two-sided instance. A `max_capacity` of
/// one gives stable marriage, and a larger one hospitals/residents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UniformTwoSided {
    pub proposers: u32,
    pub receivers: u32,
    /// The chance in a hundred that a proposer and a receiver accept each other.
    pub acceptance_percent: u32,
    /// The largest capacity of a receiver. Each receiver has a capacity from one
    /// to this, uniformly at random.
    pub max_capacity: u32,
}

impl UniformTwoSided {
    /// Generates an instance with these parameters, as [the module](self)
    /// describes.
    ///
    /// Returns [`GeneratorError::AcceptancePercent`] for a chance above 100 and
    /// [`GeneratorError::ZeroCapacity`] for a largest capacity of zero.
    pub fn generate(&self, seed: u64) -> Result<TwoSided, GeneratorError> {
        confirm_percent(self.acceptance_percent)?;
        if self.max_capacity == 0 {
            return Err(GeneratorError::ZeroCapacity);
        }
        let mut random = SplitMix64 { state: seed };
        let mut proposer_lists = vec![Vec::new(); self.proposers as usize];
        let mut receiver_lists = vec![Vec::new(); self.receivers as usize];
        for (proposer, proposer_list) in proposer_lists.iter_mut().enumerate() {
            for (receiver, receiver_list) in receiver_lists.iter_mut().enumerate() {
                if random.is_chosen(self.acceptance_percent, 100) {
                    proposer_list.push(AgentId::new(receiver as u32));
                    receiver_list.push(AgentId::new(proposer as u32));
                }
            }
        }
        for list in proposer_lists.iter_mut().chain(&mut receiver_lists) {
            random.shuffle(list);
        }
        let capacities = (0..self.receivers)
            .map(|_| 1 + random.below(u64::from(self.max_capacity)) as u32)
            .collect();
        Ok(TwoSided::new(proposer_lists, receiver_lists, capacities).expect("acceptability is mutual"))
    }
}

/// The parameters of a uniformly random roommates instance.
///
/// Many small instances have no stable matching. Among those of four agents with
/// complete lists, about one in thirty has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UniformRoommates {
    pub agents: u32,
    /// The chance in a hundred that two agents accept each other.
    pub acceptance_percent: u32,
}

impl UniformRoommates {
    /// Generates an instance with these parameters, as [the module](self)
    /// describes.
    ///
    /// Returns [`GeneratorError::AcceptancePercent`] for a chance above 100.
    pub fn generate(&self, seed: u64) -> Result<Roommates, GeneratorError> {
        confirm_percent(self.acceptance_percent)?;
        let mut random = SplitMix64 { state: seed };
        let mut lists = vec![Vec::new(); self.agents as usize];
        for first in 0..self.agents {
            for second in first + 1..self.agents {
                if random.is_chosen(self.acceptance_percent, 100) {
                    lists[first as usize].push(AgentId::new(second));
                    lists[second as usize].push(AgentId::new(first));
                }
            }
        }
        for list in &mut lists {
            random.shuffle(list);
        }
        Ok(Roommates::new(lists).expect("acceptability is mutual and no agent lists itself"))
    }
}

fn confirm_percent(percent: u32) -> Result<(), GeneratorError> {
    if percent > 100 {
        return Err(GeneratorError::AcceptancePercent { percent });
    }
    Ok(())
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// The chance of acceptance is above 100 in a hundred.
    AcceptancePercent { percent: u32 },
    /// The largest capacity is zero.
    ZeroCapacity,
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AcceptancePercent { percent } => {
                write!(formatter, "an acceptance of {percent} percent is above 100")
            }
            Self::ZeroCapacity => write!(formatter, "the largest capacity is zero"),
        }
    }
}

impl Error for GeneratorError {}

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014), as in the
/// other families' generators.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Returns a value below `bound`, which must not be zero, without bias, by
    /// throwing away the draws under `2^64 % bound`.
    fn below(&mut self, bound: u64) -> u64 {
        let first_accepted = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next();
            if draw >= first_accepted {
                return draw % bound;
            }
        }
    }

    /// Returns true with a chance of `numerator` in `denominator`. It draws
    /// nothing when the outcome is certain, so complete lists cost no draws.
    fn is_chosen(&mut self, numerator: u32, denominator: u32) -> bool {
        if numerator >= denominator {
            return true;
        }
        self.below(u64::from(denominator)) < u64::from(numerator)
    }

    /// Puts `items` in a uniformly random order, by Fisher and Yates's method.
    fn shuffle(&mut self, items: &mut [AgentId]) {
        for last in (1..items.len()).rev() {
            let chosen = self.below(last as u64 + 1) as usize;
            items.swap(last, chosen);
        }
    }
}
