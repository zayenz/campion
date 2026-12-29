//! The text form of a [`Portfolio`]; see [Portfolios](crate::exact#portfolios).
//!
//! An exact worker prints as its [configuration](super::super::text) does,
//! with its smallest thread count added to the settings unless it is 1. A
//! primal worker is named by its solver id, with its generator seed unless
//! it is 0.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::NonZeroUsize;
use std::str::FromStr;

use super::{Portfolio, PortfolioError, Worker, WorkerKind};
use crate::exact::text::{Reader, SyntaxError, write_with_settings};
use crate::exact::{Config, ParseConfigError};
use crate::local_search::Method;
use crate::{fusion, lns, local_search};

/// Why a text is not a [`Portfolio`]. A worker's `index` is its position in
/// the list, from 0; messages count from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsePortfolioError {
    /// The text breaks the grammar at byte `offset`, where it needs
    /// `expected`.
    Syntax { offset: usize, expected: &'static str },
    /// The worker's id names no exact configuration and no primal solver.
    UnknownId { index: usize, id: String },
    /// The worker sets a key that is not a setting.
    UnknownKey { index: usize, key: String },
    /// The worker sets `key` to a value it does not take.
    InvalidValue {
        index: usize,
        key: &'static str,
        value: String,
    },
    /// The worker sets `key` twice.
    RepeatedKey { index: usize, key: String },
    /// The portfolio's `share` setting is neither `on` nor `off`.
    InvalidShare { value: String },
    /// The workers do not make a portfolio.
    Portfolio(PortfolioError),
}

impl Display for ParsePortfolioError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { offset, expected } => write!(formatter, "expected {expected} at byte {offset}"),
            Self::UnknownId { index, id } => {
                write!(
                    formatter,
                    "worker {}: '{id}' is not a named exact configuration or primal solver",
                    index + 1
                )
            }
            Self::UnknownKey { index, key } => write!(formatter, "worker {}: '{key}' is not a setting", index + 1),
            Self::InvalidValue { index, key, value } => {
                write!(formatter, "worker {}: '{value}' is not a value of {key}", index + 1)
            }
            Self::RepeatedKey { index, key } => write!(formatter, "worker {}: {key} is set twice", index + 1),
            Self::InvalidShare { value } => write!(formatter, "'{value}' is not a value of {SHARE}"),
            Self::Portfolio(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ParsePortfolioError {}

impl From<SyntaxError> for ParsePortfolioError {
    fn from(SyntaxError { offset, expected }: SyntaxError) -> Self {
        Self::Syntax { offset, expected }
    }
}

impl FromStr for Portfolio {
    type Err = ParsePortfolioError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut reader = Reader::new(text);
        let shares_regions = read_share(&mut reader)?;
        let mut workers = vec![read_worker(&mut reader, 0)?];
        while reader.eat(',') {
            workers.push(read_worker(&mut reader, workers.len())?);
        }
        reader.finish("',' or the end")?;
        let portfolio = Self::new(workers).map_err(ParsePortfolioError::Portfolio)?;
        Ok(portfolio.with_shared_regions(shares_regions))
    }
}

impl Display for Portfolio {
    /// Writes the portfolio, prefixed by `share=on; ` only if it shares
    /// regions, so that a list alone keeps its meaning.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.shares_regions {
            write!(formatter, "{SHARE}=on; ")?;
        }
        for (index, worker) in self.workers.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }
            write_worker(formatter, worker)?;
        }
        Ok(())
    }
}

/// Writes `worker`: an exact worker as its configuration, a primal worker as
/// its id and its seed unless it is 0, and either with its smallest thread
/// count unless it is 1.
fn write_worker(formatter: &mut Formatter<'_>, worker: &Worker) -> fmt::Result {
    let (id, mut settings) = match worker.kind {
        WorkerKind::Exact(config) => config.id_and_settings(),
        primal => {
            let (id, seed) = primal_id(primal).expect("a worker that is not exact is primal");
            let settings = if seed == 0 {
                Vec::new()
            } else {
                vec![format!("{SEED}={seed}")]
            };
            (id, settings)
        }
    };
    if worker.threads > NonZeroUsize::MIN {
        settings.push(format!("{THREADS}={}", worker.threads));
    }
    write_with_settings(formatter, id, &settings)
}

/// Reads the portfolio's `share` setting if it comes next, and returns
/// whether it is on: off if left out.
fn read_share(reader: &mut Reader<'_>) -> Result<bool, ParsePortfolioError> {
    if !reader.eat_word(SHARE) {
        return Ok(false);
    }
    reader.expect('=', "'='")?;
    let value = reader.word("a value")?;
    let shares_regions = match value {
        "on" => true,
        "off" => false,
        _ => {
            return Err(ParsePortfolioError::InvalidShare {
                value: value.to_owned(),
            });
        }
    };
    reader.expect(';', "';'")?;
    Ok(shares_regions)
}

/// Reads the worker at position `index`: a named exact configuration or a
/// primal solver with its settings, among them `threads`.
fn read_worker(reader: &mut Reader<'_>, index: usize) -> Result<Worker, ParsePortfolioError> {
    let in_worker = |error| ParsePortfolioError::in_worker(index, error);
    let invalid = |key, value: &str| ParsePortfolioError::InvalidValue {
        index,
        key,
        value: value.to_owned(),
    };
    let id = reader.word("a configuration id")?;
    let kind = kind_from_id(id).ok_or_else(|| ParsePortfolioError::UnknownId {
        index,
        id: id.to_owned(),
    })?;
    let mut worker = Worker::new(kind);
    for (key, value) in reader.settings().map_err(in_worker)? {
        if key == THREADS {
            worker.threads = value.parse().map_err(|_| invalid(THREADS, value))?;
            continue;
        }
        worker.kind = match worker.kind {
            WorkerKind::Exact(config) => WorkerKind::Exact(config.with_setting(key, value).map_err(in_worker)?),
            primal if key == SEED => with_primal_seed(primal, value.parse().map_err(|_| invalid(SEED, value))?),
            _ => {
                return Err(ParsePortfolioError::UnknownKey {
                    index,
                    key: key.to_owned(),
                });
            }
        };
    }
    Ok(worker)
}

impl ParsePortfolioError {
    /// Returns `error`, met in the worker at position `index`, as a
    /// portfolio's error.
    fn in_worker(index: usize, error: ParseConfigError) -> Self {
        match error {
            ParseConfigError::Syntax { offset, expected } => Self::Syntax { offset, expected },
            ParseConfigError::UnknownId { id } => Self::UnknownId { index, id },
            ParseConfigError::UnknownKey { key } => Self::UnknownKey { index, key },
            ParseConfigError::InvalidValue { key, value } => Self::InvalidValue { index, key, value },
            ParseConfigError::RepeatedKey { key } => Self::RepeatedKey { index, key },
            ParseConfigError::SeveralWorkers => unreachable!("a portfolio reads its workers one at a time"),
        }
    }
}

/// The key of the portfolio's setting for sharing closed root regions.
const SHARE: &str = "share";

/// The key of a worker's smallest thread count.
const THREADS: &str = "threads";

/// The key of a primal worker's generator seed.
const SEED: &str = "seed";

/// The primal workers' ids, each with its kind at seed 0.
const PRIMAL: [(&str, WorkerKind); 4] = [
    (
        Method::Descent.id(),
        WorkerKind::LocalSearch(local_search::Config {
            method: Method::Descent,
            seed: 0,
        }),
    ),
    (
        Method::Tabu.id(),
        WorkerKind::LocalSearch(local_search::Config {
            method: Method::Tabu,
            seed: 0,
        }),
    ),
    (lns::ID, WorkerKind::Lns(lns::Config { seed: 0 })),
    (fusion::ID, WorkerKind::Fusion(fusion::Config { seed: 0 })),
];

/// Returns the worker kind that `id` names: an exact configuration, or a
/// primal solver at seed 0.
fn kind_from_id(id: &str) -> Option<WorkerKind> {
    Config::from_id(id).map(WorkerKind::Exact).or_else(|| {
        PRIMAL
            .into_iter()
            .find(|&(primal, _)| primal == id)
            .map(|(_, kind)| kind)
    })
}

/// Returns the id and the generator seed of a primal worker, or `None` for
/// an exact one.
fn primal_id(kind: WorkerKind) -> Option<(&'static str, u64)> {
    match kind {
        WorkerKind::Exact(_) => None,
        WorkerKind::LocalSearch(config) => Some((config.method.id(), config.seed)),
        WorkerKind::Lns(config) => Some((lns::ID, config.seed)),
        WorkerKind::Fusion(config) => Some((fusion::ID, config.seed)),
    }
}

/// Returns the primal worker `kind` with generator seed `seed`.
fn with_primal_seed(kind: WorkerKind, seed: u64) -> WorkerKind {
    match kind {
        WorkerKind::Exact(_) => kind,
        WorkerKind::LocalSearch(config) => WorkerKind::LocalSearch(local_search::Config { seed, ..config }),
        WorkerKind::Lns(_) => WorkerKind::Lns(lns::Config { seed }),
        WorkerKind::Fusion(_) => WorkerKind::Fusion(fusion::Config { seed }),
    }
}
