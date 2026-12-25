//! The text form of a [`Portfolio`]; see [Portfolios](crate::exact#portfolios).
//!
//! The printed form names each exact worker by the named configuration that
//! differs from it in the fewest settings, the first in registry order on
//! ties, and lists only the settings that differ, in a fixed order, so that
//! parsing what was printed gives the same portfolio. A primal worker is
//! named by its solver id, with its generator seed unless it is 0.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};
use std::str::FromStr;

use super::{Portfolio, PortfolioError, Worker, WorkerKind};
use crate::exact::{Branching, Config, Consistency, Dee, LocalSearchSeed, Order, Rii, RootDac, Strategy, Vac};
use crate::heuristic::{self, Selection};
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
    RepeatedKey { index: usize, key: &'static str },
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

impl FromStr for Portfolio {
    type Err = ParsePortfolioError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parser = Parser { text, offset: 0 };
        let shares_regions = parser.share()?;
        let mut workers = vec![parser.worker(0)?];
        while parser.eat(',') {
            workers.push(parser.worker(workers.len())?);
        }
        parser.finish()?;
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

/// Writes `worker`: an exact worker as its nearest named configuration and
/// the settings that differ from it, a primal worker as its id and its seed
/// unless it is 0.
fn write_worker(formatter: &mut Formatter<'_>, worker: &Worker) -> fmt::Result {
    let (id, mut settings) = match worker.kind {
        WorkerKind::Exact(config) => {
            let (base, id) = nearest_named(config);
            let settings: Vec<String> = Setting::ALL
                .into_iter()
                .filter(|setting| setting.value(config) != setting.value(base))
                .map(|setting| format!("{}={}", setting.name(), setting.value(config)))
                .collect();
            (id, settings)
        }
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
    formatter.write_str(id)?;
    if !settings.is_empty() {
        write!(formatter, "({})", settings.join(","))?;
    }
    Ok(())
}

/// Returns the named configuration that differs from `config` in the fewest
/// settings, the first in registry order on ties, and its id.
fn nearest_named(config: Config) -> (Config, &'static str) {
    let differences = |named: Config| {
        Setting::ALL
            .into_iter()
            .filter(|setting| setting.value(config) != setting.value(named))
            .count()
    };
    Config::NAMED
        .into_iter()
        .min_by_key(|&(named, _)| differences(named))
        .expect("the registry has configurations")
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

/// A field of [`Config`] that the text form can set, in printing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Seed,
    Strategy,
    Order,
    Consistency,
    Branching,
    Rii,
    Rm,
    Dee,
    Vac,
    Lap,
    Subst,
    BucketElimination,
    Dds,
    LocalSearch,
}

impl Setting {
    const ALL: [Self; 14] = [
        Self::Seed,
        Self::Strategy,
        Self::Order,
        Self::Consistency,
        Self::Branching,
        Self::Rii,
        Self::Rm,
        Self::Dee,
        Self::Vac,
        Self::Lap,
        Self::Subst,
        Self::BucketElimination,
        Self::Dds,
        Self::LocalSearch,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::Strategy => "strategy",
            Self::Order => "order",
            Self::Consistency => "consistency",
            Self::Branching => "branching",
            Self::Rii => "rii",
            Self::Rm => "rm",
            Self::Dee => "dee",
            Self::Vac => "vac",
            Self::Lap => "lap",
            Self::Subst => "subst",
            Self::BucketElimination => "be",
            Self::Dds => "dds",
            Self::LocalSearch => "ls",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.name() == name)
    }

    /// Returns the setting's value in `config`, as the text form writes it.
    fn value(self, config: Config) -> String {
        let switch = |is_on: bool| if is_on { "on" } else { "off" };
        match self {
            Self::Seed => config
                .seed
                .map_or("none", |seed| {
                    seed.id().expect("a portfolio's seeds are named configurations")
                })
                .to_owned(),
            Self::Strategy => match config.strategy {
                Strategy::Dfs => "dfs".to_owned(),
                Strategy::LubyDfs { unit } => format!("luby:{unit}"),
                Strategy::Hbfs => "hbfs".to_owned(),
                Strategy::ParallelHbfs => "phbfs".to_owned(),
                Strategy::DeterministicHbfs { tasks } => format!("dhbfs:{tasks}"),
            },
            Self::Order => match config.order {
                Order::Rule(Selection::Llvm) => "llvm",
                Order::Rule(Selection::Ratio) => "ratio",
                Order::Rule(Selection::MaxDegree) => "max_degree",
                Order::WeightedDegree => "wdeg",
            }
            .to_owned(),
            Self::Consistency => match config.consistency {
                Consistency::AcStar => "ac".to_owned(),
                Consistency::Fdac { root: RootDac::Once } => "fdac".to_owned(),
                Consistency::Fdac {
                    root: RootDac::Alternating,
                } => "fdac_alt".to_owned(),
                Consistency::Edac {
                    budget,
                    root: RootDac::Once,
                } => format!("edac:{budget}"),
                Consistency::Edac {
                    budget,
                    root: RootDac::Alternating,
                } => format!("edac_alt:{budget}"),
            },
            Self::Branching => match config.branching {
                Branching::Binary => "binary",
                Branching::DWay => "dway",
            }
            .to_owned(),
            Self::Rii => match config.rii {
                Rii::Off => "off",
                Rii::Root => "root",
                Rii::Search => "on",
            }
            .to_owned(),
            Self::Rm => switch(config.rm).to_owned(),
            Self::Dee => match config.dee {
                Dee::Off => "off",
                Dee::Restricted => "restricted",
                Dee::RootSubstitutability => "sns",
            }
            .to_owned(),
            Self::Vac => match config.vac {
                None => "off".to_owned(),
                Some(Vac { scale, depth: 0 }) => format!("root:{scale}"),
                Some(Vac { scale, depth }) => format!("depth:{depth}:{scale}"),
            },
            Self::Lap => switch(config.lap).to_owned(),
            Self::Subst => switch(config.subst).to_owned(),
            Self::BucketElimination => switch(config.bucket_elimination).to_owned(),
            Self::Dds => switch(config.dds).to_owned(),
            Self::LocalSearch => match config.local_search {
                None => "none".to_owned(),
                Some(LocalSearchSeed {
                    method: Method::Descent,
                    moves,
                }) => format!("descent:{moves}"),
                Some(LocalSearchSeed {
                    method: Method::Tabu,
                    moves,
                }) => format!("tabu:{moves}"),
            },
        }
    }

    /// Returns `config` with the setting changed to `value`, or `None` if
    /// the setting does not take `value`.
    fn with(self, config: Config, value: &str) -> Option<Config> {
        let switch = |value| match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        Some(match self {
            Self::Seed => Config {
                seed: match value {
                    "none" => None,
                    id => Some(heuristic::Config::from_id(id)?),
                },
                ..config
            },
            Self::Strategy => Config {
                strategy: match value.split_once(':') {
                    None if value == "dfs" => Strategy::Dfs,
                    None if value == "hbfs" => Strategy::Hbfs,
                    None if value == "phbfs" => Strategy::ParallelHbfs,
                    Some(("luby", unit)) => Strategy::LubyDfs {
                        unit: unit.parse::<NonZeroU64>().ok()?,
                    },
                    Some(("dhbfs", tasks)) => Strategy::DeterministicHbfs {
                        tasks: tasks.parse::<NonZeroUsize>().ok()?,
                    },
                    _ => return None,
                },
                ..config
            },
            Self::Order => Config {
                order: match value {
                    "llvm" => Order::Rule(Selection::Llvm),
                    "ratio" => Order::Rule(Selection::Ratio),
                    "max_degree" => Order::Rule(Selection::MaxDegree),
                    "wdeg" => Order::WeightedDegree,
                    _ => return None,
                },
                ..config
            },
            Self::Consistency => Config {
                consistency: match value.split_once(':') {
                    None if value == "ac" => Consistency::AcStar,
                    None if value == "fdac" => Consistency::Fdac { root: RootDac::Once },
                    None if value == "fdac_alt" => Consistency::Fdac {
                        root: RootDac::Alternating,
                    },
                    Some(("edac", budget)) => Consistency::Edac {
                        budget: budget.parse().ok()?,
                        root: RootDac::Once,
                    },
                    Some(("edac_alt", budget)) => Consistency::Edac {
                        budget: budget.parse().ok()?,
                        root: RootDac::Alternating,
                    },
                    _ => return None,
                },
                ..config
            },
            Self::Branching => Config {
                branching: match value {
                    "binary" => Branching::Binary,
                    "dway" => Branching::DWay,
                    _ => return None,
                },
                ..config
            },
            Self::Rii => Config {
                rii: match value {
                    "off" => Rii::Off,
                    "root" => Rii::Root,
                    "on" => Rii::Search,
                    _ => return None,
                },
                ..config
            },
            Self::Rm => Config {
                rm: switch(value)?,
                ..config
            },
            Self::Dee => Config {
                dee: match value {
                    "off" => Dee::Off,
                    "restricted" => Dee::Restricted,
                    "sns" => Dee::RootSubstitutability,
                    _ => return None,
                },
                ..config
            },
            Self::Vac => Config {
                vac: match value.split_once(':') {
                    None if value == "off" => None,
                    Some(("root", scale)) => Some(Vac {
                        scale: scale.parse::<NonZeroU32>().ok()?,
                        depth: 0,
                    }),
                    Some(("depth", depth_and_scale)) => {
                        let (depth, scale) = depth_and_scale.split_once(':')?;
                        Some(Vac {
                            scale: scale.parse::<NonZeroU32>().ok()?,
                            // Depth 0 is written `root:K`, so each setting has one text.
                            depth: depth.parse::<NonZeroU32>().ok()?.get(),
                        })
                    }
                    _ => return None,
                },
                ..config
            },
            Self::Lap => Config {
                lap: switch(value)?,
                ..config
            },
            Self::Subst => Config {
                subst: switch(value)?,
                ..config
            },
            Self::BucketElimination => Config {
                bucket_elimination: switch(value)?,
                ..config
            },
            Self::Dds => Config {
                dds: switch(value)?,
                ..config
            },
            Self::LocalSearch => Config {
                local_search: match value.split_once(':') {
                    None if value == "none" => None,
                    Some((method, moves)) => Some(LocalSearchSeed {
                        method: match method {
                            "descent" => Method::Descent,
                            "tabu" => Method::Tabu,
                            _ => return None,
                        },
                        moves: moves.parse::<NonZeroU64>().ok()?,
                    }),
                    None => return None,
                },
                ..config
            },
        })
    }
}

/// A reader of the grammar
///
/// ```text
/// portfolio := ['share' '=' ('on' | 'off') ';'] worker (',' worker)*
/// worker    := ID ['(' setting (',' setting)* ')']
/// setting   := KEY '=' VALUE
/// ```
///
/// with whitespace around tokens ignored. IDs, keys and values are words of
/// ASCII letters, digits, `_`, `.` and `:`.
struct Parser<'t> {
    text: &'t str,
    offset: usize,
}

impl<'t> Parser<'t> {
    /// Reads the portfolio's `share` setting if it comes next, and returns
    /// whether it is on: off if left out.
    fn share(&mut self) -> Result<bool, ParsePortfolioError> {
        let start = self.offset;
        if self.word("a configuration id") != Ok(SHARE) {
            self.offset = start;
            return Ok(false);
        }
        self.expect('=', "'='")?;
        let value = self.word("a value")?;
        let shares_regions = match value {
            "on" => true,
            "off" => false,
            _ => {
                return Err(ParsePortfolioError::InvalidShare {
                    value: value.to_owned(),
                });
            }
        };
        self.expect(';', "';'")?;
        Ok(shares_regions)
    }

    /// Reads the worker at position `index`.
    fn worker(&mut self, index: usize) -> Result<Worker, ParsePortfolioError> {
        let id = self.word("a configuration id")?;
        let kind = Config::from_id(id)
            .map(WorkerKind::Exact)
            .or_else(|| {
                PRIMAL
                    .into_iter()
                    .find(|&(primal, _)| primal == id)
                    .map(|(_, kind)| kind)
            })
            .ok_or_else(|| ParsePortfolioError::UnknownId {
                index,
                id: id.to_owned(),
            })?;
        let is_exact = matches!(kind, WorkerKind::Exact(_));
        let mut worker = Worker::new(kind);
        if !self.eat('(') {
            return Ok(worker);
        }
        let mut seen: Vec<&'static str> = Vec::new();
        loop {
            let key = self.word("a setting")?;
            let setting = Setting::from_name(key).filter(|_| is_exact);
            let name = match setting {
                Some(setting) => setting.name(),
                None if key == THREADS => THREADS,
                None if key == SEED && !is_exact => SEED,
                None => {
                    return Err(ParsePortfolioError::UnknownKey {
                        index,
                        key: key.to_owned(),
                    });
                }
            };
            if seen.contains(&name) {
                return Err(ParsePortfolioError::RepeatedKey { index, key: name });
            }
            seen.push(name);
            self.expect('=', "'='")?;
            let value = self.word("a value")?;
            let invalid = || ParsePortfolioError::InvalidValue {
                index,
                key: name,
                value: value.to_owned(),
            };
            match (setting, worker.kind) {
                (Some(setting), WorkerKind::Exact(config)) => {
                    worker.kind = WorkerKind::Exact(setting.with(config, value).ok_or_else(invalid)?);
                }
                _ if name == THREADS => worker.threads = value.parse().map_err(|_| invalid())?,
                (_, kind) => worker.kind = with_primal_seed(kind, value.parse().map_err(|_| invalid())?),
            }
            if !self.eat(',') {
                break;
            }
        }
        self.expect(')', "',' or ')'")?;
        Ok(worker)
    }

    /// Reads a word, or fails with `expected` if none starts here.
    fn word(&mut self, expected: &'static str) -> Result<&'t str, ParsePortfolioError> {
        self.skip_whitespace();
        let rest = &self.text[self.offset..];
        let length = rest
            .find(|character: char| !(character.is_ascii_alphanumeric() || "_.:".contains(character)))
            .unwrap_or(rest.len());
        if length == 0 {
            return Err(self.syntax(expected));
        }
        self.offset += length;
        Ok(&rest[..length])
    }

    /// Takes `symbol` if it comes next, and returns whether it did.
    fn eat(&mut self, symbol: char) -> bool {
        self.skip_whitespace();
        let is_next = self.text[self.offset..].starts_with(symbol);
        if is_next {
            self.offset += symbol.len_utf8();
        }
        is_next
    }

    /// Takes `symbol`, or fails with `expected`.
    fn expect(&mut self, symbol: char, expected: &'static str) -> Result<(), ParsePortfolioError> {
        if self.eat(symbol) {
            Ok(())
        } else {
            Err(self.syntax(expected))
        }
    }

    /// Checks that only whitespace is left.
    fn finish(&mut self) -> Result<(), ParsePortfolioError> {
        self.skip_whitespace();
        if self.offset == self.text.len() {
            Ok(())
        } else {
            Err(self.syntax("',' or the end"))
        }
    }

    fn skip_whitespace(&mut self) {
        let rest = &self.text[self.offset..];
        self.offset += rest.len() - rest.trim_start().len();
    }

    fn syntax(&self, expected: &'static str) -> ParsePortfolioError {
        ParsePortfolioError::Syntax {
            offset: self.offset,
            expected,
        }
    }
}
