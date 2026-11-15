//! The `campion::stable_matching` part of the bridge.
//!
//! An instance is an opaque `TwoSided` or `Roommates`, built from preference lists by its
//! builder or read from a file in Campion's stable matching format. Agent ids cross as
//! `uint32_t` values counting from zero, and a matching crosses back as one partner per
//! agent, an `int64_t` id with -1 for none, as Python gives it. Every result is the one
//! Rust computes.

use campion_stable_matching::check::Pair;
use campion_stable_matching::formats::{self, Instance, ReadErrorKind};
use campion_stable_matching::optimal::OptimalError;
use campion_stable_matching::roommates::RoommatesOutcome;
use campion_stable_matching::{AgentId, ModelError};

impl From<ModelError> for ffi::ModelError {
    fn from(error: ModelError) -> Self {
        match error {
            ModelError::UnknownAgent { .. } => Self::UnknownAgent,
            ModelError::RepeatedAgent { .. } => Self::RepeatedAgent,
            ModelError::SelfListed { .. } => Self::SelfListed,
            ModelError::Asymmetric { .. } => Self::Asymmetric,
            ModelError::CapacityCount { .. } => unreachable!("a builder gives each receiver a capacity"),
            ModelError::ZeroCapacity { .. } => Self::ZeroCapacity,
            ModelError::WeightRowCount { .. } => unreachable!("a builder gives each list a row of weights"),
            ModelError::WeightCount { .. } => Self::WeightCount,
            ModelError::AsymmetricWeight { .. } => Self::AsymmetricWeight,
        }
    }
}

impl From<formats::ReadError> for ffi::ReadError {
    fn from(error: formats::ReadError) -> Self {
        match error.kind {
            ReadErrorKind::Layout { .. } => Self::Layout,
            ReadErrorKind::Model(_) => Self::Model,
            ReadErrorKind::UnlistedWeight { .. } => Self::UnlistedWeight,
            ReadErrorKind::RepeatedWeight { .. } => Self::RepeatedWeight,
            ReadErrorKind::MissingWeight { .. } => Self::MissingWeight,
        }
    }
}

impl From<OptimalError> for ffi::SolveError {
    fn from(error: OptimalError) -> Self {
        match error {
            OptimalError::CapacityAboveOne(_) => Self::CapacityAboveOne,
            OptimalError::NoWeights => Self::NoWeights,
            OptimalError::Overflow => Self::Overflow,
        }
    }
}

/// The partner of an unmatched agent.
const UNMATCHED: i64 = -1;

fn agent_ids(list: &[u32]) -> Vec<AgentId> {
    list.iter().copied().map(AgentId::new).collect()
}

/// Returns each proposer's receiver, or -1 for an unmatched proposer.
fn receivers_of(proposer_count: u32, matching: &[Pair]) -> Vec<i64> {
    let mut receivers = vec![UNMATCHED; proposer_count as usize];
    for pair in matching {
        receivers[pair.proposer.index()] = pair.receiver.index() as i64;
    }
    receivers
}

/// Returns each agent's roommate, or -1 for an unmatched agent.
fn roommates_of(agent_count: u32, pairs: &[[AgentId; 2]]) -> Vec<i64> {
    let mut roommates = vec![UNMATCHED; agent_count as usize];
    for &[first, second] in pairs {
        roommates[first.index()] = second.index() as i64;
        roommates[second.index()] = first.index() as i64;
    }
    roommates
}

/// The preference lists that a builder has collected, with a row of weights per list.
/// The instance has weights once one list was added with them.
#[derive(Default)]
struct WeightedLists {
    lists: Vec<Vec<AgentId>>,
    weights: Vec<Vec<i64>>,
    has_weights: bool,
}

impl WeightedLists {
    /// Adds `list` without weights, and returns the id of its agent.
    fn add(&mut self, list: &[u32]) -> u32 {
        self.push(list, Vec::new())
    }

    /// Adds `list` with `weights`, and returns the id of its agent.
    fn add_weighted(&mut self, list: &[u32], weights: &[i64]) -> u32 {
        self.has_weights = true;
        self.push(list, weights.to_vec())
    }

    fn push(&mut self, list: &[u32], weights: Vec<i64>) -> u32 {
        self.lists.push(agent_ids(list));
        self.weights.push(weights);
        (self.lists.len() - 1) as u32
    }

    /// Returns the lists, and their weights if the instance has them.
    fn into_parts(self) -> (Vec<Vec<AgentId>>, Option<Vec<Vec<i64>>>) {
        (self.lists, self.has_weights.then_some(self.weights))
    }
}

/// The outcome of Irving's algorithm, flattened into arrays. After `Stable`, `roommates`
/// holds each agent's roommate. After `Infeasible`, party `i` holds the agents
/// `party_agents[party_offsets[i]..party_offsets[i + 1]]`.
struct FlatRoommatesOutcome {
    status: ffi::RoommatesStatus,
    roommates: Vec<i64>,
    party_agents: Vec<u32>,
    party_offsets: Vec<usize>,
}

impl FlatRoommatesOutcome {
    fn new(agent_count: u32, outcome: RoommatesOutcome) -> Self {
        match outcome {
            RoommatesOutcome::Stable(pairs) => Self {
                status: ffi::RoommatesStatus::Stable,
                roommates: roommates_of(agent_count, &pairs),
                party_agents: Vec::new(),
                party_offsets: Vec::new(),
            },
            RoommatesOutcome::Infeasible { parties } => {
                let mut flat = Self {
                    status: ffi::RoommatesStatus::Infeasible,
                    roommates: Vec::new(),
                    party_agents: Vec::new(),
                    party_offsets: vec![0],
                };
                for party in parties {
                    flat.party_agents.extend(party.iter().map(|agent| agent.index() as u32));
                    flat.party_offsets.push(flat.party_agents.len());
                }
                flat
            }
        }
    }
}

/// Returns the two-sided instance of a file, refusing a roommates file.
fn read_two_sided(input: &[u8]) -> Result<campion_stable_matching::TwoSided, ffi::ReadError> {
    match formats::read(input)? {
        Instance::TwoSided(instance) => Ok(instance),
        Instance::Roommates(_) => Err(ffi::ReadError::OtherKind),
    }
}

/// Returns the roommates instance of a file, refusing a two-sided file.
fn read_roommates(input: &[u8]) -> Result<campion_stable_matching::Roommates, ffi::ReadError> {
    match formats::read(input)? {
        Instance::Roommates(instance) => Ok(instance),
        Instance::TwoSided(_) => Err(ffi::ReadError::OtherKind),
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_stable_matching_{0}"]
#[diplomat::attr(auto, namespace = "stable_matching")]
pub mod ffi {
    use std::mem;

    use campion_stable_matching::AgentId;

    use super::{FlatRoommatesOutcome, WeightedLists, agent_ids, read_roommates, read_two_sided, receivers_of};
    use crate::guarded;

    /// Why `build` refused the lists. The builder is empty afterwards.
    pub enum ModelError {
        /// A list names an agent beyond those of the side it ranks.
        UnknownAgent,
        /// A list names an agent more than once.
        RepeatedAgent,
        /// A roommates agent lists itself.
        SelfListed,
        /// An agent lists another that does not list it back.
        Asymmetric,
        /// A receiver has capacity zero.
        ZeroCapacity,
        /// Some list has weights, and the weights of a list do not pair up with it.
        WeightCount,
        /// Two roommates give their pair different weights.
        AsymmetricWeight,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `read` refused a file.
    pub enum ReadError {
        /// The file does not have the layout of the format.
        Layout,
        /// The file's lists are refused, for a reason that `ModelError` names.
        Model,
        /// A weight line names a pair that is not acceptable.
        UnlistedWeight,
        /// A weight line names a pair that an earlier line gave a weight.
        RepeatedWeight,
        /// The file has weights, but none for some acceptable pair.
        MissingWeight,
        /// The file holds the other kind of instance: a roommates file read as a
        /// two-sided instance, or a marriage or hospitals file read as roommates.
        OtherKind,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why a solve returned no result. Only `optimal` refuses an instance; every
    /// two-sided instance has a stable matching, and a roommates instance without one
    /// gives an `Infeasible` outcome rather than an error.
    pub enum SolveError {
        /// A receiver has a capacity above one, so the instance is not stable marriage.
        CapacityAboveOne,
        /// `Objective::Weight` needs an instance with weights.
        NoWeights,
        /// The pair costs are past the range on the page of `optimal`.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// What `optimal` minimises.
    #[diplomat::enum_convert(campion_stable_matching::optimal::Objective)]
    pub enum Objective {
        /// The sum of every matched agent's rank of its partner, counting from one.
        Egalitarian,
        /// The total weight of the pairs.
        Weight,
    }

    /// How Irving's algorithm ended.
    pub enum RoommatesStatus {
        /// The outcome holds a stable matching.
        Stable,
        /// No stable matching exists, and the outcome holds a stable partition that
        /// proves it.
        Infeasible,
    }

    /// Collects the lists of a two-sided instance: each proposer's list of receivers
    /// and each receiver's list of proposers, best first, and a capacity per receiver.
    /// An instance has weights, one per acceptable pair, when some proposer was added
    /// with them, and then every proposer needs them.
    #[diplomat::opaque_mut]
    pub struct TwoSidedBuilder {
        proposers: WeightedLists,
        receiver_lists: Vec<Vec<AgentId>>,
        capacities: Vec<u32>,
    }

    impl TwoSidedBuilder {
        pub fn create() -> Box<TwoSidedBuilder> {
            Box::new(TwoSidedBuilder {
                proposers: WeightedLists::default(),
                receiver_lists: Vec::new(),
                capacities: Vec::new(),
            })
        }

        /// Adds a proposer that accepts `receivers`, and returns its id.
        pub fn add_proposer(&mut self, receivers: &[u32]) -> u32 {
            self.proposers.add(receivers)
        }

        /// Adds a proposer that accepts `receivers`, with a weight per receiver, and
        /// returns its id.
        pub fn add_weighted_proposer(&mut self, receivers: &[u32], weights: &[i64]) -> u32 {
            self.proposers.add_weighted(receivers, weights)
        }

        /// Adds a receiver that accepts `proposers` and takes up to `capacity` of them,
        /// and returns its id.
        pub fn add_receiver(&mut self, proposers: &[u32], capacity: u32) -> u32 {
            self.receiver_lists.push(agent_ids(proposers));
            self.capacities.push(capacity);
            (self.receiver_lists.len() - 1) as u32
        }

        /// Returns the instance and leaves this builder empty, even on failure.
        pub fn build(&mut self) -> Result<Box<TwoSided>, ModelError> {
            guarded(ModelError::Panic, || {
                let (proposer_lists, weights) = mem::take(&mut self.proposers).into_parts();
                let receiver_lists = mem::take(&mut self.receiver_lists);
                let capacities = mem::take(&mut self.capacities);
                let mut instance = campion_stable_matching::TwoSided::new(proposer_lists, receiver_lists, capacities)?;
                if let Some(weights) = weights {
                    instance = instance.with_weights(weights)?;
                }
                Ok(Box::new(TwoSided(instance)))
            })
        }
    }

    /// A two-sided instance: stable marriage, or hospitals/residents when some receiver
    /// has a capacity above one. It never changes once it is built.
    #[diplomat::opaque]
    pub struct TwoSided(campion_stable_matching::TwoSided);

    impl TwoSided {
        /// Reads a `marriage` or `hospitals` file from its bytes.
        pub fn read(input: &[u8]) -> Result<Box<TwoSided>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(TwoSided(read_two_sided(input)?))))
        }

        pub fn proposer_count(&self) -> u32 {
            self.0.proposer_count()
        }

        pub fn receiver_count(&self) -> u32 {
            self.0.receiver_count()
        }
    }

    /// Collects the lists of a roommates instance, each agent's list of other agents,
    /// best first. An instance has weights, one per acceptable pair, when some agent was
    /// added with them, and then every agent needs them.
    #[diplomat::opaque_mut]
    pub struct RoommatesBuilder(WeightedLists);

    impl RoommatesBuilder {
        pub fn create() -> Box<RoommatesBuilder> {
            Box::new(RoommatesBuilder(WeightedLists::default()))
        }

        /// Adds an agent that accepts `agents`, and returns its id.
        pub fn add_agent(&mut self, agents: &[u32]) -> u32 {
            self.0.add(agents)
        }

        /// Adds an agent that accepts `agents`, with a weight per agent, and returns its
        /// id. Both agents of a pair must give it the same weight.
        pub fn add_weighted_agent(&mut self, agents: &[u32], weights: &[i64]) -> u32 {
            self.0.add_weighted(agents, weights)
        }

        /// Returns the instance and leaves this builder empty, even on failure.
        pub fn build(&mut self) -> Result<Box<Roommates>, ModelError> {
            guarded(ModelError::Panic, || {
                let (lists, weights) = mem::take(&mut self.0).into_parts();
                let mut instance = campion_stable_matching::Roommates::new(lists)?;
                if let Some(weights) = weights {
                    instance = instance.with_weights(weights)?;
                }
                Ok(Box::new(Roommates(instance)))
            })
        }
    }

    /// A stable roommates instance, where one set of agents rank each other. It never
    /// changes once it is built.
    #[diplomat::opaque]
    pub struct Roommates(campion_stable_matching::Roommates);

    impl Roommates {
        /// Reads a `roommates` file from its bytes.
        pub fn read(input: &[u8]) -> Result<Box<Roommates>, ReadError> {
            guarded(ReadError::Panic, || Ok(Box::new(Roommates(read_roommates(input)?))))
        }

        pub fn agent_count(&self) -> u32 {
            self.0.agent_count()
        }
    }

    /// A stable matching of a two-sided instance.
    #[diplomat::opaque]
    pub struct TwoSidedMatching(Vec<i64>);

    impl TwoSidedMatching {
        /// Each proposer's receiver, or -1 for an unmatched proposer.
        pub fn receivers<'a>(&'a self) -> &'a [i64] {
            &self.0
        }
    }

    /// A stable marriage of least cost under its objective.
    #[diplomat::opaque]
    pub struct OptimalMatching {
        receivers: Vec<i64>,
        cost: i64,
    }

    impl OptimalMatching {
        /// Each proposer's receiver, or -1 for an unmatched proposer.
        pub fn receivers<'a>(&'a self) -> &'a [i64] {
            &self.receivers
        }

        /// The matching's cost under the objective.
        pub fn cost(&self) -> i64 {
            self.cost
        }
    }

    /// A stable roommates matching, or a stable partition that proves that none exists.
    /// After `Stable`, only `roommates` has meaning, and after `Infeasible`, only the
    /// parties. Party `i` holds the agents `party_agents()[party_offsets()[i]]` up to,
    /// but not including, `party_agents()[party_offsets()[i + 1]]`, in cyclic order. At
    /// least one party is odd, and agents in no party are alone.
    #[diplomat::opaque]
    pub struct RoommatesOutcome(FlatRoommatesOutcome);

    impl RoommatesOutcome {
        pub fn status(&self) -> RoommatesStatus {
            self.0.status
        }

        /// Each agent's roommate, or -1 for an unmatched agent.
        pub fn roommates<'a>(&'a self) -> &'a [i64] {
            &self.0.roommates
        }

        pub fn party_agents<'a>(&'a self) -> &'a [u32] {
            &self.0.party_agents
        }

        /// One offset per party and one more, starting with 0.
        pub fn party_offsets<'a>(&'a self) -> &'a [usize] {
            &self.0.party_offsets
        }
    }

    /// Finds the proposer-optimal stable matching by Gale and Shapley's deferred
    /// acceptance.
    pub fn gale_shapley(instance: &TwoSided) -> Result<Box<TwoSidedMatching>, SolveError> {
        guarded(SolveError::Panic, || {
            let matching = campion_stable_matching::gale_shapley::stable_matching(&instance.0);
            let receivers = receivers_of(instance.0.proposer_count(), &matching);
            Ok(Box::new(TwoSidedMatching(receivers)))
        })
    }

    /// Finds a stable roommates matching, or a stable partition that proves that none
    /// exists, by Irving's algorithm.
    pub fn irving(instance: &Roommates) -> Result<Box<RoommatesOutcome>, SolveError> {
        guarded(SolveError::Panic, || {
            let outcome = campion_stable_matching::roommates::stable_matching(&instance.0);
            Ok(Box::new(RoommatesOutcome(FlatRoommatesOutcome::new(
                instance.0.agent_count(),
                outcome,
            ))))
        })
    }

    /// Finds an egalitarian or minimum-weight stable marriage from the rotation poset by
    /// a minimum cut.
    pub fn optimal(instance: &TwoSided, objective: Objective) -> Result<Box<OptimalMatching>, SolveError> {
        guarded(SolveError::Panic, || {
            let found = campion_stable_matching::optimal::stable_matching(&instance.0, objective.into())?;
            Ok(Box::new(OptimalMatching {
                receivers: receivers_of(instance.0.proposer_count(), &found.matching),
                cost: found.cost,
            }))
        })
    }
}
