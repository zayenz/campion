//! Seeded instance generators, shared by tests and benchmarks, behind the
//! `generators` feature.
//!
//! The same parameters and seed give the same instance on every platform and in
//! every release, so benchmark manifests can pin it by checksum. The generators
//! draw from `campion-random`'s seeded generator.
//!
//! [`UniformTwoSided`] and [`UniformRoommates`] draw each pair of agents as
//! acceptable with a chance of `acceptance_percent` in a hundred, so 100 gives
//! complete lists, and then give every agent a uniformly random order of the
//! agents it accepts. Acceptability is mutual by construction. With complete
//! lists they give the impartial culture.
//!
//! [`CultureTwoSided`] and [`CultureRoommates`] give complete lists from the
//! other statistical [cultures](Culture) of Boehmer, Heeger and Szufa, and
//! [`IrvingLeather`] gives the stable marriage instances of Irving and Leather,
//! with exponentially many stable matchings, perturbed as Siala and O'Sullivan
//! perturb them.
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

use campion_random::SplitMix64;

use crate::{AgentId, Roommates, TwoSided};

mod culture;

pub use culture::{Culture, CultureRoommates, CultureTwoSided};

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
        let mut random = SplitMix64::new(seed);
        let mut proposer_lists = vec![Vec::new(); self.proposers as usize];
        let mut receiver_lists = vec![Vec::new(); self.receivers as usize];
        for (proposer, proposer_list) in proposer_lists.iter_mut().enumerate() {
            for (receiver, receiver_list) in receiver_lists.iter_mut().enumerate() {
                if is_chosen(&mut random, self.acceptance_percent, 100) {
                    proposer_list.push(AgentId::new(receiver as u32));
                    receiver_list.push(AgentId::new(proposer as u32));
                }
            }
        }
        for list in proposer_lists.iter_mut().chain(&mut receiver_lists) {
            shuffle(&mut random, list);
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
        let mut random = SplitMix64::new(seed);
        let mut lists = vec![Vec::new(); self.agents as usize];
        for first in 0..self.agents {
            for second in first + 1..self.agents {
                if is_chosen(&mut random, self.acceptance_percent, 100) {
                    lists[first as usize].push(AgentId::new(second));
                    lists[second as usize].push(AgentId::new(first));
                }
            }
        }
        for list in &mut lists {
            shuffle(&mut random, list);
        }
        Ok(Roommates::new(lists).expect("acceptability is mutual and no agent lists itself"))
    }
}

/// The parameters of an instance of Irving and Leather's family, with `size`
/// proposers and receivers, whose lists are then perturbed.
///
/// Irving and Leather build the instance of size 2n from two copies of the one of
/// size n, which gives it at least 2g(n)² stable matchings when the smaller one has
/// g(n). Unrolled, proposer i ranks receiver i XOR j at position j, and receiver i
/// ranks proposer i XOR (n − 1 − j) there, counting from zero. Siala and
/// O'Sullivan then swap "α% of n random pairs" of entries in the lists. Here each
/// list gets ⌊`swap_percent` · n / 100⌋ swaps of two positions drawn uniformly,
/// which may coincide, the proposers' lists first.
///
/// # Sources
///
/// - R. W. Irving and P. Leather, The complexity of counting stable marriages,
///   SIAM Journal on Computing 15(3), 1986.
/// - M. Siala and B. O'Sullivan, Rotation-based formulation for stable matching,
///   CP 2017.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IrvingLeather {
    /// The number of proposers and of receivers, a power of two.
    pub size: u32,
    /// The swaps per list, in a hundred of `size`.
    pub swap_percent: u32,
}

impl IrvingLeather {
    /// Generates an instance with these parameters, as [`IrvingLeather`]
    /// describes.
    ///
    /// Returns [`GeneratorError::NotPowerOfTwo`] for a size that is not a power of
    /// two and [`GeneratorError::SwapPercent`] for a share of swaps above 100.
    pub fn generate(&self, seed: u64) -> Result<TwoSided, GeneratorError> {
        let size = self.size;
        if !size.is_power_of_two() {
            return Err(GeneratorError::NotPowerOfTwo { size });
        }
        if self.swap_percent > 100 {
            return Err(GeneratorError::SwapPercent {
                percent: self.swap_percent,
            });
        }
        let mut proposer_lists: Vec<Vec<AgentId>> = (0..size)
            .map(|proposer| (0..size).map(|rank| AgentId::new(proposer ^ rank)).collect())
            .collect();
        let mut receiver_lists: Vec<Vec<AgentId>> = (0..size)
            .map(|receiver| {
                (0..size)
                    .map(|rank| AgentId::new(receiver ^ (size - 1 - rank)))
                    .collect()
            })
            .collect();

        let mut random = SplitMix64::new(seed);
        let swaps = u64::from(self.swap_percent) * u64::from(size) / 100;
        for list in proposer_lists.iter_mut().chain(&mut receiver_lists) {
            for _ in 0..swaps {
                let first = random.below(u64::from(size)) as usize;
                let second = random.below(u64::from(size)) as usize;
                list.swap(first, second);
            }
        }
        let capacities = vec![1; size as usize];
        Ok(TwoSided::new(proposer_lists, receiver_lists, capacities).expect("every list is complete"))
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
    /// The normalised dispersion of [`Culture::Mallows`] is above 1000 in a
    /// thousand.
    Dispersion { per_mille: u32 },
    /// [`Culture::Attributes`] has no dimensions.
    ZeroDimensions,
    /// The size of an [`IrvingLeather`] instance is not a power of two.
    NotPowerOfTwo { size: u32 },
    /// The share of swaps of an [`IrvingLeather`] instance is above 100 in a
    /// hundred.
    SwapPercent { percent: u32 },
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AcceptancePercent { percent } => {
                write!(formatter, "an acceptance of {percent} percent is above 100")
            }
            Self::ZeroCapacity => write!(formatter, "the largest capacity is zero"),
            Self::Dispersion { per_mille } => {
                write!(formatter, "a dispersion of {per_mille} in a thousand is above 1000")
            }
            Self::ZeroDimensions => write!(formatter, "the attributes have no dimensions"),
            Self::NotPowerOfTwo { size } => write!(formatter, "the size {size} is not a power of two"),
            Self::SwapPercent { percent } => write!(formatter, "swaps of {percent} percent are above 100"),
        }
    }
}

impl Error for GeneratorError {}

/// Returns true with a chance of `numerator` in `denominator`. It draws
/// nothing when the outcome is certain, so complete lists cost no draws.
fn is_chosen(random: &mut SplitMix64, numerator: u32, denominator: u32) -> bool {
    if numerator >= denominator {
        return true;
    }
    random.below(u64::from(denominator)) < u64::from(numerator)
}

/// Puts `items` in a uniformly random order, by Fisher and Yates's method.
fn shuffle(random: &mut SplitMix64, items: &mut [AgentId]) {
    for last in (1..items.len()).rev() {
        let chosen = random.below(last as u64 + 1) as usize;
        items.swap(last, chosen);
    }
}
