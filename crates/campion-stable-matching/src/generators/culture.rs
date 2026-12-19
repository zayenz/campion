//! Complete lists from the statistical cultures of Boehmer, Heeger and Szufa.

use campion_random::SplitMix64;

use super::{GeneratorError, shuffle};
use crate::{AgentId, Roommates, TwoSided};

/// A statistical culture: how each agent draws a complete preference list.
///
/// The cultures follow Boehmer, Heeger and Szufa, section 5.1 for roommates and
/// section 7 for marriage, where both sides draw from the same culture. Points
/// and weights lie on a grid of 2²⁰ steps per dimension of the unit cube, so the
/// lists come from integer arithmetic, and an agent ranks candidates that tie in
/// order of id.
///
/// # Source
///
/// N. Boehmer, K. Heeger and S. Szufa, A map of diverse synthetic stable matching
/// instances, Journal of Artificial Intelligence Research 79, 2024.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Culture {
    /// Mallows's model. One central order is drawn uniformly per side of a
    /// marriage instance, or over all agents of a roommates instance, and each
    /// agent draws its list from Mallows's distribution around the central order
    /// without itself.
    ///
    /// The dispersion is normalised as Boehmer et al. normalise it: a list of m
    /// entries lies at an expected swap distance of `dispersion_per_mille` / 1000
    /// · m(m − 1) / 4 from the central order. So 0 gives every agent the central
    /// order, and 1000 gives the impartial culture. The central orders come first
    /// from the seed, so one seed gives the same central orders at every
    /// dispersion.
    Mallows { dispersion_per_mille: u32 },
    /// Every agent gets a uniformly random point of the unit square, and ranks the
    /// others by distance, nearest first.
    Euclidean,
    /// Every agent gets a uniformly random point and weight vector in the unit
    /// cube of `dimensions` dimensions, and ranks the others by the inner product
    /// of its weights with their point, largest first.
    Attributes { dimensions: u32 },
}

impl Culture {
    fn confirm(self) -> Result<(), GeneratorError> {
        match self {
            Self::Mallows { dispersion_per_mille } if dispersion_per_mille > 1000 => Err(GeneratorError::Dispersion {
                per_mille: dispersion_per_mille,
            }),
            Self::Attributes { dimensions: 0 } => Err(GeneratorError::ZeroDimensions),
            _ => Ok(()),
        }
    }
}

/// The parameters of a stable marriage instance with complete lists from a
/// [`Culture`], with `size` proposers and `size` receivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CultureTwoSided {
    pub size: u32,
    pub culture: Culture,
}

impl CultureTwoSided {
    /// Generates an instance with these parameters, as [`Culture`] describes.
    ///
    /// Returns [`GeneratorError::Dispersion`] for a normalised dispersion above
    /// 1000 and [`GeneratorError::ZeroDimensions`] for attributes without
    /// dimensions.
    pub fn generate(&self, seed: u64) -> Result<TwoSided, GeneratorError> {
        self.culture.confirm()?;
        let mut random = SplitMix64::new(seed);
        let size = self.size as usize;
        let (proposer_lists, receiver_lists) = match self.culture {
            Culture::Mallows { dispersion_per_mille } => {
                let mallows = Mallows::new(dispersion_per_mille, size);
                let receiver_order = uniform_order(&mut random, size);
                let proposer_order = uniform_order(&mut random, size);
                let mut draw_lists = |order: &[AgentId]| -> Vec<Vec<AgentId>> {
                    (0..size).map(|_| mallows.draw(&mut random, order)).collect()
                };
                (draw_lists(&receiver_order), draw_lists(&proposer_order))
            }
            Culture::Euclidean | Culture::Attributes { .. } => {
                let proposers = draw_profiles(&mut random, self.culture, size);
                let receivers = draw_profiles(&mut random, self.culture, size);
                let lists = |viewers: &[Profile], candidates: &[Profile]| -> Vec<Vec<AgentId>> {
                    let ids = || (0..candidates.len()).map(|candidate| candidate as u32);
                    viewers.iter().map(|viewer| viewer.list(candidates, ids())).collect()
                };
                (lists(&proposers, &receivers), lists(&receivers, &proposers))
            }
        };
        let capacities = vec![1; size];
        Ok(TwoSided::new(proposer_lists, receiver_lists, capacities).expect("every list is complete"))
    }
}

/// The parameters of a roommates instance with complete lists from a
/// [`Culture`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CultureRoommates {
    pub agents: u32,
    pub culture: Culture,
}

impl CultureRoommates {
    /// Generates an instance with these parameters, as [`Culture`] describes.
    ///
    /// Returns [`GeneratorError::Dispersion`] for a normalised dispersion above
    /// 1000 and [`GeneratorError::ZeroDimensions`] for attributes without
    /// dimensions.
    pub fn generate(&self, seed: u64) -> Result<Roommates, GeneratorError> {
        self.culture.confirm()?;
        let mut random = SplitMix64::new(seed);
        let agents = self.agents as usize;
        let lists: Vec<Vec<AgentId>> = match self.culture {
            Culture::Mallows { dispersion_per_mille } => {
                let mallows = Mallows::new(dispersion_per_mille, agents.saturating_sub(1));
                let order = uniform_order(&mut random, agents);
                (0..agents)
                    .map(|agent| {
                        let central: Vec<AgentId> =
                            order.iter().copied().filter(|other| other.index() != agent).collect();
                        mallows.draw(&mut random, &central)
                    })
                    .collect()
            }
            Culture::Euclidean | Culture::Attributes { .. } => {
                let profiles = draw_profiles(&mut random, self.culture, agents);
                let others = |agent: usize| (0..self.agents).filter(move |&other| other as usize != agent);
                let lists = profiles.iter().enumerate();
                lists
                    .map(|(agent, viewer)| viewer.list(&profiles, others(agent)))
                    .collect()
            }
        };
        Ok(Roommates::new(lists).expect("every list is complete and leaves out its agent"))
    }
}

/// The number of grid steps per dimension of the unit cube.
const GRID_STEPS: u64 = 1 << 20;

/// What an agent of a geometric culture is: where it lies, and for attributes,
/// what it values.
enum Profile {
    Euclidean { point: Vec<u64> },
    Attributes { point: Vec<u64>, weights: Vec<u64> },
}

impl Profile {
    fn point(&self) -> &[u64] {
        match self {
            Self::Euclidean { point } | Self::Attributes { point, .. } => point,
        }
    }

    /// Returns this agent's list of `candidates`, which index `profiles`, best
    /// first and ties in order of id.
    fn list(&self, profiles: &[Profile], candidates: impl Iterator<Item = u32>) -> Vec<AgentId> {
        let mut list: Vec<u32> = candidates.collect();
        // The sort is stable and the candidates come in order of id.
        list.sort_by_cached_key(|&candidate| self.rank_key(&profiles[candidate as usize]));
        list.into_iter().map(AgentId::new).collect()
    }

    /// Returns the key that orders the candidates of this agent, smallest first:
    /// the squared distance for Euclidean and the negated inner product for
    /// attributes.
    fn rank_key(&self, candidate: &Profile) -> i128 {
        let others = candidate.point().iter().map(|&other| i128::from(other));
        match self {
            Self::Euclidean { point } => {
                let squares = point
                    .iter()
                    .zip(others)
                    .map(|(&own, other)| (i128::from(own) - other).pow(2));
                squares.sum()
            }
            Self::Attributes { weights, .. } => {
                let products = weights
                    .iter()
                    .zip(others)
                    .map(|(&weight, other)| i128::from(weight) * other);
                -products.sum::<i128>()
            }
        }
    }
}

/// Draws the profiles of `count` agents of a geometric culture, each agent's
/// point and then its weights.
fn draw_profiles(random: &mut SplitMix64, culture: Culture, count: usize) -> Vec<Profile> {
    let mut coordinates = |dimensions: u32| -> Vec<u64> { (0..dimensions).map(|_| random.below(GRID_STEPS)).collect() };
    (0..count)
        .map(|_| match culture {
            Culture::Euclidean => Profile::Euclidean { point: coordinates(2) },
            Culture::Attributes { dimensions } => Profile::Attributes {
                point: coordinates(dimensions),
                weights: coordinates(dimensions),
            },
            Culture::Mallows { .. } => unreachable!("Mallows's model has no profiles"),
        })
        .collect()
}

/// Returns the agents 0 to `count` − 1 in a uniformly random order.
fn uniform_order(random: &mut SplitMix64, count: usize) -> Vec<AgentId> {
    let mut order: Vec<AgentId> = (0..count as u32).map(AgentId::new).collect();
    shuffle(random, &mut order);
    order
}

/// Mallows's distribution over orders of `len` entries with dispersion φ, which
/// gives an order a chance proportional to φ to the power of its swap distance from
/// the central order.
///
/// A draw inserts the entries of the central order one by one, each before a
/// number v of the ones already placed, with a chance proportional to φ^v (the
/// repeated insertion method of Doignon, Pekeč and Regenwetter). Every step is a
/// correctly rounded `f64` operation, so a seed gives the same order everywhere.
struct Mallows {
    /// φ^t for t from 0 to `len`, or `None` for φ = 1, where every displacement is
    /// equally likely.
    powers: Option<Vec<f64>>,
}

impl Mallows {
    /// Returns the distribution whose expected swap distance is
    /// `dispersion_per_mille` / 1000 of the m(m − 1) / 4 of the impartial culture,
    /// for m = `len`. It finds φ by bisection.
    fn new(dispersion_per_mille: u32, len: usize) -> Self {
        if dispersion_per_mille >= 1000 {
            return Self { powers: None };
        }
        let impartial_swaps = (len * len.saturating_sub(1)) as f64 / 4.0;
        let target = f64::from(dispersion_per_mille) / 1000.0 * impartial_swaps;
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..64 {
            let middle = (low + high) / 2.0;
            if expected_swaps(middle, len) < target {
                low = middle;
            } else {
                high = middle;
            }
        }
        let dispersion = (low + high) / 2.0;
        let powers = std::iter::successors(Some(1.0), |power| Some(power * dispersion));
        Self {
            powers: Some(powers.take(len + 1).collect()),
        }
    }

    /// Draws an order of `central`, which must have the distribution's length.
    fn draw(&self, random: &mut SplitMix64, central: &[AgentId]) -> Vec<AgentId> {
        let mut order = Vec::with_capacity(central.len());
        for (placed, &entry) in central.iter().enumerate() {
            let displacement = self.displacement(random, placed);
            order.insert(placed - displacement, entry);
        }
        order
    }

    /// Draws how many of the `placed` entries the next one goes before: v from 0
    /// to `placed`, with a chance proportional to φ^v.
    fn displacement(&self, random: &mut SplitMix64, placed: usize) -> usize {
        let Some(powers) = &self.powers else {
            return random.below(placed as u64 + 1) as usize;
        };
        let unit = (random.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
        // The chance of a displacement of at most v is (1 − φ^(v+1)) / (1 −
        // φ^(placed+1)), so the draw is the least v with φ^(v+1) below this.
        let threshold = 1.0 - unit * (1.0 - powers[placed + 1]);
        let displacement = powers[1..=placed + 1].partition_point(|&power| power >= threshold);
        displacement.min(placed)
    }
}

/// Returns the expected swap distance from the central order of an order of `len`
/// entries drawn from Mallows's distribution with dispersion `dispersion`: the
/// sum over the insertions of the expected displacement.
fn expected_swaps(dispersion: f64, len: usize) -> f64 {
    // Σ φ^v and Σ v φ^v over the displacements v open to the next insertion.
    let (mut weight, mut weighted_displacement) = (0.0, 0.0);
    let mut power = 1.0;
    let mut total = 0.0;
    for displacement in 0..len {
        weight += power;
        weighted_displacement += displacement as f64 * power;
        total += weighted_displacement / weight;
        power *= dispersion;
    }
    total
}
