use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Identifies an agent. Ids are dense, from zero up to the agent count. In a
/// [`TwoSided`] instance each side counts from zero, so [`Agent`] says which
/// side an id belongs to where that is not clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentId(u32);

impl AgentId {
    /// Creates the id `id`, whether or not that agent exists.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the id as an index into per-agent arrays.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// An agent together with its side of the instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Agent {
    /// A proposer of a [`TwoSided`] instance, such as a resident.
    Proposer(AgentId),
    /// A receiver of a [`TwoSided`] instance, such as a hospital.
    Receiver(AgentId),
    /// An agent of a [`Roommates`] instance.
    Roommate(AgentId),
}

impl Display for Agent {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proposer(id) => write!(formatter, "proposer {}", id.0),
            Self::Receiver(id) => write!(formatter, "receiver {}", id.0),
            Self::Roommate(id) => write!(formatter, "agent {}", id.0),
        }
    }
}

/// A two-sided instance: stable marriage, or hospitals/residents when some
/// receiver has a capacity above one.
///
/// Each proposer ranks receivers and each receiver ranks proposers, best first.
/// Lists may be incomplete, but acceptability is mutual: a proposer lists a
/// receiver exactly when that receiver lists it. A receiver may be matched to as
/// many proposers as its capacity.
///
/// Optional weights give each acceptable pair one value, aligned with the
/// proposers' lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoSided {
    proposer_lists: Vec<Vec<AgentId>>,
    receiver_lists: Vec<Vec<AgentId>>,
    capacities: Vec<u32>,
    /// Per entry of a proposer's list, that receiver's rank of the proposer.
    receiver_ranks: Vec<Vec<u32>>,
    weights: Option<Vec<Vec<i64>>>,
}

impl TwoSided {
    /// Builds an instance from the proposers' lists of receivers, the receivers'
    /// lists of proposers and a capacity per receiver.
    pub fn new(
        proposer_lists: Vec<Vec<AgentId>>,
        receiver_lists: Vec<Vec<AgentId>>,
        capacities: Vec<u32>,
    ) -> Result<Self, ModelError> {
        if capacities.len() != receiver_lists.len() {
            return Err(ModelError::CapacityCount {
                receivers: receiver_lists.len(),
                capacities: capacities.len(),
            });
        }
        if let Some(receiver) = capacities.iter().position(|&capacity| capacity == 0) {
            return Err(ModelError::ZeroCapacity {
                receiver: agent_at(receiver),
            });
        }
        confirm_entries(&proposer_lists, receiver_lists.len(), Agent::Proposer)?;
        confirm_entries(&receiver_lists, proposer_lists.len(), Agent::Receiver)?;
        let receiver_ranks = reverse_ranks(&proposer_lists, &receiver_lists, [Agent::Proposer, Agent::Receiver])?;
        Ok(Self {
            proposer_lists,
            receiver_lists,
            capacities,
            receiver_ranks,
            weights: None,
        })
    }

    /// Gives each acceptable pair a weight. `weights` has one row per proposer,
    /// with one weight per entry of its list.
    pub fn with_weights(self, weights: Vec<Vec<i64>>) -> Result<Self, ModelError> {
        confirm_weight_shape(&self.proposer_lists, &weights, Agent::Proposer)?;
        Ok(Self {
            weights: Some(weights),
            ..self
        })
    }

    pub fn proposer_count(&self) -> u32 {
        self.proposer_lists.len() as u32
    }

    pub fn receiver_count(&self) -> u32 {
        self.receiver_lists.len() as u32
    }

    /// Returns the receivers that `proposer` accepts, best first.
    pub fn proposer_list(&self, proposer: AgentId) -> &[AgentId] {
        &self.proposer_lists[proposer.index()]
    }

    /// Returns the proposers that `receiver` accepts, best first.
    pub fn receiver_list(&self, receiver: AgentId) -> &[AgentId] {
        &self.receiver_lists[receiver.index()]
    }

    pub fn capacity(&self, receiver: AgentId) -> u32 {
        self.capacities[receiver.index()]
    }

    /// Returns the weights of `proposer`'s pairs, aligned with its list, or
    /// `None` for an instance without weights.
    pub fn proposer_weights(&self, proposer: AgentId) -> Option<&[i64]> {
        let weights = self.weights.as_ref()?;
        Some(&weights[proposer.index()])
    }

    /// Returns every proposer's weights, aligned with its list, or `None` for an
    /// instance without weights.
    pub(crate) fn weights(&self) -> Option<&[Vec<i64>]> {
        self.weights.as_deref()
    }

    /// Returns the rank that the receiver at `position` of `proposer`'s list
    /// gives `proposer`.
    pub(crate) fn receiver_rank(&self, proposer: AgentId, position: usize) -> u32 {
        self.receiver_ranks[proposer.index()][position]
    }

    /// Returns the marriage instance in which the receivers propose to the
    /// proposers, every capacity one and no weights.
    pub(crate) fn swapped(&self) -> TwoSided {
        TwoSided::new(
            self.receiver_lists.clone(),
            self.proposer_lists.clone(),
            vec![1; self.proposer_lists.len()],
        )
        .expect("an instance with its sides swapped is valid")
    }
}

/// A one-sided instance of stable roommates, where every agent ranks other
/// agents, best first.
///
/// Lists may be incomplete, but acceptability is mutual and no agent lists
/// itself. Optional weights give each acceptable pair one value, which appears in
/// the lists of both agents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roommates {
    lists: Vec<Vec<AgentId>>,
    /// Per entry of an agent's list, that agent's rank of the lister.
    reverse_ranks: Vec<Vec<u32>>,
    weights: Option<Vec<Vec<i64>>>,
}

impl Roommates {
    /// Builds an instance from each agent's list of other agents.
    pub fn new(lists: Vec<Vec<AgentId>>) -> Result<Self, ModelError> {
        confirm_entries(&lists, lists.len(), Agent::Roommate)?;
        for (agent, list) in lists.iter().enumerate() {
            let agent = agent_at(agent);
            if list.contains(&agent) {
                return Err(ModelError::SelfListed { agent });
            }
        }
        let reverse_ranks = reverse_ranks(&lists, &lists, [Agent::Roommate; 2])?;
        Ok(Self {
            lists,
            reverse_ranks,
            weights: None,
        })
    }

    /// Gives each acceptable pair a weight. `weights` has one row per agent, with
    /// one weight per entry of its list, and both agents of a pair must give it
    /// the same weight.
    pub fn with_weights(self, weights: Vec<Vec<i64>>) -> Result<Self, ModelError> {
        confirm_weight_shape(&self.lists, &weights, Agent::Roommate)?;
        for (agent, list) in self.lists.iter().enumerate() {
            for (position, &other) in list.iter().enumerate() {
                let reverse = self.reverse_ranks[agent][position] as usize;
                if weights[agent][position] != weights[other.index()][reverse] {
                    return Err(ModelError::AsymmetricWeight {
                        first: agent_at(agent),
                        second: other,
                    });
                }
            }
        }
        Ok(Self {
            weights: Some(weights),
            ..self
        })
    }

    pub fn agent_count(&self) -> u32 {
        self.lists.len() as u32
    }

    /// Returns the agents that `agent` accepts, best first.
    pub fn list(&self, agent: AgentId) -> &[AgentId] {
        &self.lists[agent.index()]
    }

    /// Returns the weights of `agent`'s pairs, aligned with its list, or `None`
    /// for an instance without weights.
    pub fn weights(&self, agent: AgentId) -> Option<&[i64]> {
        let weights = self.weights.as_ref()?;
        Some(&weights[agent.index()])
    }

    /// Returns the rank that the agent at `position` of `agent`'s list gives
    /// `agent`.
    pub(crate) fn reverse_rank(&self, agent: AgentId, position: usize) -> u32 {
        self.reverse_ranks[agent.index()][position]
    }
}

/// The reason an instance could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// `lister` lists an id beyond the agents of the side it ranks.
    UnknownAgent { lister: Agent, listed: AgentId },
    /// `lister` lists `listed` more than once.
    RepeatedAgent { lister: Agent, listed: AgentId },
    /// A roommates agent lists itself.
    SelfListed { agent: AgentId },
    /// `lister` lists `listed`, which does not list it back.
    Asymmetric { lister: Agent, listed: Agent },
    /// The capacities do not pair up with the receivers.
    CapacityCount { receivers: usize, capacities: usize },
    /// A receiver has capacity zero.
    ZeroCapacity { receiver: AgentId },
    /// The weights do not have one row per list.
    WeightRowCount { lists: usize, rows: usize },
    /// The weights of `agent` do not pair up with its list.
    WeightCount {
        agent: Agent,
        listed: usize,
        weights: usize,
    },
    /// Two roommates give their pair different weights.
    AsymmetricWeight { first: AgentId, second: AgentId },
}

impl Display for ModelError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAgent { lister, listed } => {
                write!(formatter, "{lister} lists {}, which does not exist", listed.0)
            }
            Self::RepeatedAgent { lister, listed } => write!(formatter, "{lister} lists {} twice", listed.0),
            Self::SelfListed { agent } => write!(formatter, "agent {} lists itself", agent.0),
            Self::Asymmetric { lister, listed } => {
                write!(formatter, "{lister} lists {listed}, which does not list it back")
            }
            Self::CapacityCount { receivers, capacities } => {
                write!(
                    formatter,
                    "{capacities} capacities do not pair up with {receivers} receivers"
                )
            }
            Self::ZeroCapacity { receiver } => write!(formatter, "receiver {} has capacity zero", receiver.0),
            Self::WeightRowCount { lists, rows } => {
                write!(formatter, "{rows} rows of weights do not pair up with {lists} lists")
            }
            Self::WeightCount { agent, listed, weights } => {
                write!(formatter, "{agent} has {weights} weights for a list of {listed}")
            }
            Self::AsymmetricWeight { first, second } => {
                write!(
                    formatter,
                    "agents {} and {} give their pair different weights",
                    first.0, second.0
                )
            }
        }
    }
}

impl Error for ModelError {}

/// Converts a position in a per-agent array to the agent's id. Ids are `u32`,
/// so an instance is assumed to have fewer agents than `u32::MAX`; the reader
/// caps them at 2^28.
fn agent_at(position: usize) -> AgentId {
    AgentId::new(position as u32)
}

/// Confirms that each list names only agents below `listed_count`, each at most
/// once.
fn confirm_entries(lists: &[Vec<AgentId>], listed_count: usize, side: fn(AgentId) -> Agent) -> Result<(), ModelError> {
    // The position of the lister that last listed each agent, plus one, so that
    // no reset is needed.
    let mut last_lister = vec![0_usize; listed_count];
    for (position, list) in lists.iter().enumerate() {
        let lister = side(agent_at(position));
        for &listed in list {
            let Some(mark) = last_lister.get_mut(listed.index()) else {
                return Err(ModelError::UnknownAgent { lister, listed });
            };
            if *mark == position + 1 {
                return Err(ModelError::RepeatedAgent { lister, listed });
            }
            *mark = position + 1;
        }
    }
    Ok(())
}

/// Confirms that acceptability is mutual, and returns per entry of a lister's
/// list the rank that the listed agent gives the lister. `sides` gives the
/// sides of `listers` and `listed`, which are the same lists for roommates.
///
/// The lists must hold known agents, each once. The check takes time linear in
/// the total list length.
fn reverse_ranks(
    listers: &[Vec<AgentId>],
    listed: &[Vec<AgentId>],
    sides: [fn(AgentId) -> Agent; 2],
) -> Result<Vec<Vec<u32>>, ModelError> {
    let [lister_side, listed_side] = sides;
    // For each lister, the agents whose lists hold it, with its rank there.
    let mut held_by: Vec<Vec<(AgentId, u32)>> = vec![Vec::new(); listers.len()];
    for (holder, list) in listed.iter().enumerate() {
        for (rank, &lister) in list.iter().enumerate() {
            held_by[lister.index()].push((agent_at(holder), rank as u32));
        }
    }

    // Scratch: the position of each agent in the current lister's list. Stale
    // entries from earlier listers are caught by comparing with the list.
    let mut positions = vec![0_usize; listed.len()];
    let mut ranks = Vec::with_capacity(listers.len());
    for (lister, list) in listers.iter().enumerate() {
        let lister = agent_at(lister);
        for (position, &agent) in list.iter().enumerate() {
            positions[agent.index()] = position;
        }
        let mut row = vec![None; list.len()];
        for &(holder, rank) in &held_by[lister.index()] {
            let position = positions[holder.index()];
            if list.get(position) != Some(&holder) {
                return Err(ModelError::Asymmetric {
                    lister: listed_side(holder),
                    listed: lister_side(lister),
                });
            }
            row[position] = Some(rank);
        }
        if let Some(gap) = row.iter().position(Option::is_none) {
            return Err(ModelError::Asymmetric {
                lister: lister_side(lister),
                listed: listed_side(list[gap]),
            });
        }
        ranks.push(
            row.into_iter()
                .map(|rank| rank.expect("every gap was refused"))
                .collect(),
        );
    }
    Ok(ranks)
}

fn confirm_weight_shape(
    lists: &[Vec<AgentId>],
    weights: &[Vec<i64>],
    side: fn(AgentId) -> Agent,
) -> Result<(), ModelError> {
    if weights.len() != lists.len() {
        return Err(ModelError::WeightRowCount {
            lists: lists.len(),
            rows: weights.len(),
        });
    }
    let mismatch = lists
        .iter()
        .zip(weights)
        .position(|(list, row)| list.len() != row.len());
    match mismatch {
        Some(agent) => Err(ModelError::WeightCount {
            agent: side(agent_at(agent)),
            listed: lists[agent].len(),
            weights: weights[agent].len(),
        }),
        None => Ok(()),
    }
}
