//! Campion's text format for stable matching instances.
//!
//! There is no standard format, so Campion defines this one, and
//! `formats/stable.iris` in the crate is the reader spec for its layout. One
//! format holds both kinds of instance:
//!
//! ```
//! use campion_stable_matching::AgentId;
//! use campion_stable_matching::formats::{self, Instance};
//!
//! let file = b"# Two residents and one hospital with two places.
//! hospitals 2 1
//! proposer 1 1 0
//! proposer 2 1 0
//! receiver 1 2 2 1 0
//! ";
//! let Instance::TwoSided(read) = formats::read(file)? else {
//!     panic!("the header says hospitals");
//! };
//! assert_eq!(read.capacity(AgentId::new(0)), 2);
//! assert_eq!(read.receiver_list(AgentId::new(0)), [AgentId::new(1), AgentId::new(0)]);
//!
//! let mut written = Vec::new();
//! formats::write_two_sided(&read, &mut written)?;
//! assert_eq!(formats::read(&written)?, Instance::TwoSided(read));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Layout
//!
//! A file is text with one record per line. Blank lines may appear anywhere, and
//! a line whose first character after any indent is `#` is a comment. Tokens are
//! separated by spaces or tabs.
//!
//! The first record names the kind of instance:
//!
//! | Header | Instance |
//! |---|---|
//! | `marriage PROPOSERS RECEIVERS` | Two-sided, every receiver with capacity one |
//! | `hospitals PROPOSERS RECEIVERS` | Two-sided, with a capacity per receiver |
//! | `roommates AGENTS` | One-sided |
//!
//! Each count is at most 2^28. One record per agent follows, in id order:
//!
//! ```text
//! proposer <id> <receiver>* 0
//! receiver <id> <proposer>* 0              (marriage)
//! receiver <id> <capacity> <proposer>* 0   (hospitals)
//! agent <id> <agent>* 0                    (roommates)
//! ```
//!
//! Ids count from 1 in the file and from 0 in the model. A list ranks the agents
//! that the record's agent accepts, best first, and ends with 0, so an empty list
//! is a lone 0. All proposers come before all receivers. A capacity is at least
//! one. Acceptability must be mutual, as the model requires.
//!
//! # Weights
//!
//! `weight <first> <second> <weight>` lines may follow the records, giving an
//! acceptable pair an integer weight. In a two-sided file, `first` is a proposer
//! and `second` a receiver. In a roommates file the pair is unordered and
//! appears once. A file has no weight lines, or one for every acceptable pair.
//!
//! # Errors
//!
//! A [`ReadError`] has the line of the record or weight line at fault. A record
//! that breaks the layout is reported by Iris. An instance that the model refuses
//! is reported at the record of the agent that the [`ModelError`] names.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use gecode_iris::{Data, Failure, Params, iris};

use crate::{Agent, AgentId, ModelError, Roommates, TwoSided};

/// The name Iris gives the input in its messages.
const ORIGIN: &str = "campion-stable";

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// An instance of either kind, from [`read`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instance {
    /// A `marriage` or `hospitals` file.
    TwoSided(TwoSided),
    /// A `roommates` file.
    Roommates(Roommates),
}

/// Reads an instance, as the [module documentation](self) describes.
///
/// `input` holds the file's bytes, already decompressed.
pub fn read(input: &[u8]) -> Result<Instance, ReadError> {
    let spec = iris!(file = "formats/stable.iris");
    let data = spec.read(input, ORIGIN, &Params::new()).map_err(layout_error)?;
    let file = File { input, data: &data };
    match word(&data, "kind") {
        "roommates" => file.read_roommates().map(Instance::Roommates),
        _ => file.read_two_sided().map(Instance::TwoSided),
    }
}

/// Writes `instance` as a `marriage` file if every capacity is one, and as a
/// `hospitals` file otherwise.
pub fn write_two_sided(instance: &TwoSided, out: &mut impl io::Write) -> io::Result<()> {
    let receivers = (0..instance.receiver_count()).map(AgentId::new);
    let is_marriage = receivers.clone().all(|receiver| instance.capacity(receiver) == 1);
    let header = if is_marriage { "marriage" } else { "hospitals" };
    writeln!(
        out,
        "{header} {} {}",
        instance.proposer_count(),
        instance.receiver_count()
    )?;
    for proposer in (0..instance.proposer_count()).map(AgentId::new) {
        write_record(out, "proposer", proposer, None, instance.proposer_list(proposer))?;
    }
    for receiver in receivers {
        let capacity = (!is_marriage).then(|| instance.capacity(receiver));
        write_record(out, "receiver", receiver, capacity, instance.receiver_list(receiver))?;
    }
    for proposer in (0..instance.proposer_count()).map(AgentId::new) {
        let Some(weights) = instance.proposer_weights(proposer) else {
            break;
        };
        for (&receiver, weight) in instance.proposer_list(proposer).iter().zip(weights) {
            write_weight(out, proposer, receiver, *weight)?;
        }
    }
    Ok(())
}

/// Writes `instance` as a `roommates` file, with each pair's weight once.
pub fn write_roommates(instance: &Roommates, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "roommates {}", instance.agent_count())?;
    let agents = (0..instance.agent_count()).map(AgentId::new);
    for agent in agents.clone() {
        write_record(out, "agent", agent, None, instance.list(agent))?;
    }
    for agent in agents {
        let Some(weights) = instance.weights(agent) else {
            break;
        };
        for (&other, weight) in instance.list(agent).iter().zip(weights) {
            if agent < other {
                write_weight(out, agent, other, *weight)?;
            }
        }
    }
    Ok(())
}

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the file as a whole.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// The model refused the file's lists.
    Model(ModelError),
    /// A weight line names a pair that is not acceptable.
    UnlistedWeight { first: Agent, second: Agent },
    /// A weight line names a pair that an earlier line gave a weight.
    RepeatedWeight { first: Agent, second: Agent },
    /// The file has weights, but none for this acceptable pair.
    MissingWeight { first: Agent, second: Agent },
}

impl Display for ReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        write!(formatter, "{}", self.kind)
    }
}

impl Display for ReadErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout { message } => write!(formatter, "{message}"),
            Self::Model(error) => write!(formatter, "{error}"),
            Self::UnlistedWeight { first, second } => {
                write!(
                    formatter,
                    "{first} and {second} have a weight but do not list each other"
                )
            }
            Self::RepeatedWeight { first, second } => write!(formatter, "{first} and {second} have two weights"),
            Self::MissingWeight { first, second } => write!(formatter, "{first} and {second} have no weight"),
        }
    }
}

impl Error for ReadError {}

/// A file that Iris has accepted, with its data.
struct File<'a> {
    input: &'a [u8],
    data: &'a Data,
}

/// The agent counts of an instance, by kind.
#[derive(Clone, Copy)]
enum Pairing {
    TwoSided { proposers: u32, receivers: u32 },
    Roommates { agents: u32 },
}

impl Pairing {
    /// Returns the sides of the first and the second agent of a weight line.
    fn sides(self) -> [fn(AgentId) -> Agent; 2] {
        match self {
            Self::TwoSided { .. } => [Agent::Proposer, Agent::Receiver],
            Self::Roommates { .. } => [Agent::Roommate; 2],
        }
    }

    /// Returns the agent counts of the sides of the first and the second agent
    /// of a weight line.
    fn counts(self) -> [u32; 2] {
        match self {
            Self::TwoSided { proposers, receivers } => [proposers, receivers],
            Self::Roommates { agents } => [agents; 2],
        }
    }

    /// Groups the weight lines by the agents whose lists hold their weights, as
    /// pairs of the other agent and the index of the line. A roommates pair is
    /// unordered, so its weight goes in the lists of both agents.
    fn group(self, weight_lines: &[WeightLine]) -> Vec<Vec<(AgentId, usize)>> {
        let [first_count, _] = self.counts();
        let mut pairs_of = vec![Vec::new(); first_count as usize];
        for (index, line) in weight_lines.iter().enumerate() {
            pairs_of[line.first.index()].push((line.second, index));
            let is_unordered = matches!(self, Self::Roommates { .. });
            if is_unordered && line.first != line.second {
                pairs_of[line.second.index()].push((line.first, index));
            }
        }
        pairs_of
    }
}

/// A weight line, as zero-based ids.
struct WeightLine {
    first: AgentId,
    second: AgentId,
    weight: i64,
}

impl File<'_> {
    fn read_two_sided(&self) -> Result<TwoSided, ReadError> {
        let proposer_lists = self.lists("proposer_list", "proposer_count");
        let receiver_lists = self.lists("receiver_list", "receiver_count");
        let capacities = column(self.data, "capacity").iter().map(|&capacity| capacity as u32);
        let instance = TwoSided::new(proposer_lists, receiver_lists, capacities.collect())
            .map_err(|error| self.model_error(error))?;
        let pairing = Pairing::TwoSided {
            proposers: instance.proposer_count(),
            receivers: instance.receiver_count(),
        };
        let lists = |proposer| instance.proposer_list(proposer);
        match self.aligned_weights(pairing, lists)? {
            Some(weights) => instance.with_weights(weights).map_err(|error| self.model_error(error)),
            None => Ok(instance),
        }
    }

    fn read_roommates(&self) -> Result<Roommates, ReadError> {
        let lists = self.lists("agent_list", "agent_count");
        let instance = Roommates::new(lists).map_err(|error| self.model_error(error))?;
        let pairing = Pairing::Roommates {
            agents: instance.agent_count(),
        };
        let lists = |agent| instance.list(agent);
        match self.aligned_weights(pairing, lists)? {
            Some(weights) => instance.with_weights(weights).map_err(|error| self.model_error(error)),
            None => Ok(instance),
        }
    }

    /// Returns the lists of the `list` column, one per agent of `count`.
    fn lists(&self, list: &str, count: &str) -> Vec<Vec<AgentId>> {
        (0..int(self.data, count) as usize)
            .map(|agent| agent_ids(ints_at(self.data, list, agent)))
            .collect()
    }

    /// Returns the weight lines as rows aligned with `lists`, the lists of the
    /// agents that come first in a weight line, or `None` for a file without
    /// weights.
    fn aligned_weights<'l>(
        &self,
        pairing: Pairing,
        lists: impl Fn(AgentId) -> &'l [AgentId],
    ) -> Result<Option<Vec<Vec<i64>>>, ReadError> {
        let weight_lines = self.weight_lines();
        if weight_lines.is_empty() {
            return Ok(None);
        }
        let [first_side, second_side] = pairing.sides();
        let [first_count, second_count] = pairing.counts();
        let pairs_of = pairing.group(&weight_lines);

        // Scratch: the position of each agent in the current agent's list.
        let mut positions = vec![0_usize; second_count as usize];
        let mut rows = Vec::with_capacity(first_count as usize);
        for (agent, pairs) in pairs_of.iter().enumerate() {
            let agent = AgentId::new(agent as u32);
            let list = lists(agent);
            for (position, &other) in list.iter().enumerate() {
                positions[other.index()] = position;
            }
            let mut row = vec![None; list.len()];
            for &(other, index) in pairs {
                let line = &weight_lines[index];
                let at_line = |kind| ReadError {
                    line: self.record_line("weight", index),
                    kind,
                };
                let (first, second) = (first_side(line.first), second_side(line.second));
                let position = positions[other.index()];
                if list.get(position) != Some(&other) {
                    return Err(at_line(ReadErrorKind::UnlistedWeight { first, second }));
                }
                if row[position].replace(line.weight).is_some() {
                    return Err(at_line(ReadErrorKind::RepeatedWeight { first, second }));
                }
            }
            if let Some(gap) = row.iter().position(Option::is_none) {
                return Err(ReadError {
                    line: self.agent_line(first_side(agent)),
                    kind: ReadErrorKind::MissingWeight {
                        first: first_side(agent),
                        second: second_side(list[gap]),
                    },
                });
            }
            rows.push(
                row.into_iter()
                    .map(|weight| weight.expect("every gap was refused"))
                    .collect(),
            );
        }
        Ok(Some(rows))
    }

    fn weight_lines(&self) -> Vec<WeightLine> {
        let columns = ["first", "second", "weight"].map(|name| column(self.data, name));
        let [firsts, seconds, weights] = columns;
        (0..weights.len())
            .map(|index| WeightLine {
                first: agent_id(firsts[index]),
                second: agent_id(seconds[index]),
                weight: weights[index],
            })
            .collect()
    }

    /// Places a model error at the record of the agent that it names.
    fn model_error(&self, error: ModelError) -> ReadError {
        let agent = match error {
            ModelError::UnknownAgent { lister, .. }
            | ModelError::RepeatedAgent { lister, .. }
            | ModelError::Asymmetric { lister, .. } => Some(lister),
            ModelError::SelfListed { agent } => Some(Agent::Roommate(agent)),
            ModelError::ZeroCapacity { receiver } => Some(Agent::Receiver(receiver)),
            ModelError::AsymmetricWeight { first, .. } => Some(Agent::Roommate(first)),
            ModelError::WeightCount { agent, .. } => Some(agent),
            ModelError::CapacityCount { .. } | ModelError::WeightRowCount { .. } => None,
        };
        ReadError {
            line: agent.and_then(|agent| self.agent_line(agent)),
            kind: ReadErrorKind::Model(error),
        }
    }

    fn agent_line(&self, agent: Agent) -> Option<usize> {
        match agent {
            Agent::Proposer(id) => self.record_line("proposer", id.index()),
            Agent::Receiver(id) => self.record_line("receiver", id.index()),
            Agent::Roommate(id) => self.record_line("agent", id.index()),
        }
    }

    /// Returns the line, counted from one, that starts the record at `index`
    /// among those that start with `keyword`. Iris data has no positions, so
    /// this finds the line in a file that Iris has accepted.
    fn record_line(&self, keyword: &str, index: usize) -> Option<usize> {
        let text = str::from_utf8(self.input).expect("Iris accepted the input, so it is UTF-8");
        let numbered = text.split('\n').enumerate();
        let starts = numbered.filter(|(_, line)| {
            let first_token = line.split(SEPARATORS).find(|token| !token.is_empty());
            first_token == Some(keyword)
        });
        starts.map(|(line, _)| line + 1).nth(index)
    }
}

/// Maps an Iris failure to an error. Only language errors have a position.
fn layout_error(failure: Failure) -> ReadError {
    let (line, message) = match &failure {
        Failure::Language(error) => (
            error.input_location().and_then(|location| location.line),
            error.message().to_owned(),
        ),
        other => (None, other.to_string()),
    };
    ReadError {
        line,
        kind: ReadErrorKind::Layout { message },
    }
}

/// Writes one agent's record, with ids counted from one.
fn write_record(
    out: &mut impl io::Write,
    keyword: &str,
    agent: AgentId,
    capacity: Option<u32>,
    list: &[AgentId],
) -> io::Result<()> {
    write!(out, "{keyword} {}", agent.index() + 1)?;
    if let Some(capacity) = capacity {
        write!(out, " {capacity}")?;
    }
    for listed in list {
        write!(out, " {}", listed.index() + 1)?;
    }
    writeln!(out, " 0")
}

fn write_weight(out: &mut impl io::Write, first: AgentId, second: AgentId, weight: i64) -> io::Result<()> {
    writeln!(out, "weight {} {} {weight}", first.index() + 1, second.index() + 1)
}

fn int(data: &Data, name: &str) -> i64 {
    data.int(name).expect("the spec defines this integer")
}

fn word<'a>(data: &'a Data, name: &str) -> &'a str {
    data.value(name, &[])
        .and_then(|value| value.as_str())
        .expect("the spec defines this word")
}

fn column<'a>(data: &'a Data, name: &str) -> &'a [i64] {
    data.ints(name, &[])
        .expect("the spec defines this integer for every record")
}

fn ints_at<'a>(data: &'a Data, name: &str, index: usize) -> &'a [i64] {
    data.ints(name, &[index])
        .expect("the spec defines this list for every record")
}

/// Converts a file id, which the spec has checked, to a zero-based id.
fn agent_id(id: i64) -> AgentId {
    AgentId::new((id - 1) as u32)
}

fn agent_ids(ids: &[i64]) -> Vec<AgentId> {
    ids.iter().map(|&id| agent_id(id)).collect()
}
