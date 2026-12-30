//! The text form of a [`Config`]; see
//! [Configuration text](crate::exact#configuration-text). A
//! [`Portfolio`](crate::exact::Portfolio) writes and reads each exact worker
//! through the same functions.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::{NonZeroU32, NonZeroU64, NonZeroUsize};
use std::str::FromStr;

use super::{Branching, Config, Consistency, Dee, LocalSearchSeed, Order, Rii, RootDac, Strategy, Vac};
use crate::heuristic::{self, Selection, Timing};
use crate::local_search::Method;

/// Why a text is not a [`Config`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseConfigError {
    /// The text breaks the grammar at byte `offset`, where it needs
    /// `expected`.
    Syntax { offset: usize, expected: &'static str },
    /// The text starts with an id that names no exact configuration.
    UnknownId { id: String },
    /// The text sets a key that is not a setting of one configuration. A
    /// portfolio worker's `threads` is such a key.
    UnknownKey { key: String },
    /// The text sets `key` to a value it does not take.
    InvalidValue { key: &'static str, value: String },
    /// The text sets `key` twice.
    RepeatedKey { key: String },
    /// The text lists several workers, which make a
    /// [`Portfolio`](crate::exact::Portfolio).
    SeveralWorkers,
}

impl Display for ParseConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { offset, expected } => write!(formatter, "expected {expected} at byte {offset}"),
            Self::UnknownId { id } => write!(formatter, "'{id}' is not a named exact configuration"),
            Self::UnknownKey { key } => write!(formatter, "'{key}' is not a setting of one configuration"),
            Self::InvalidValue { key, value } => write!(formatter, "'{value}' is not a value of {key}"),
            Self::RepeatedKey { key } => write!(formatter, "{key} is set twice"),
            Self::SeveralWorkers => write!(
                formatter,
                "a list of several workers is a portfolio, not one configuration"
            ),
        }
    }
}

impl Error for ParseConfigError {}

impl From<SyntaxError> for ParseConfigError {
    fn from(SyntaxError { offset, expected }: SyntaxError) -> Self {
        Self::Syntax { offset, expected }
    }
}

impl FromStr for Config {
    type Err = ParseConfigError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut reader = Reader::new(text);
        let id = reader.word("a configuration id")?;
        let named = Self::from_id(id).ok_or_else(|| ParseConfigError::UnknownId { id: id.to_owned() })?;
        let config = reader
            .settings()?
            .into_iter()
            .try_fold(named, |config, (key, value)| config.with_setting(key, value))?;
        if reader.eat(',') {
            return Err(ParseConfigError::SeveralWorkers);
        }
        reader.finish("the end")?;
        Ok(config)
    }
}

impl Display for Config {
    /// Writes the id of a named configuration, and any other configuration
    /// as the nearest named one with the settings that differ from it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (id, settings) = self.id_and_settings();
        write_with_settings(formatter, id, &settings)
    }
}

impl Config {
    /// Returns the id of the named configuration that differs from this one
    /// in the fewest settings, the first in registry order on ties, and the
    /// settings that differ, each written `KEY=VALUE`, in printing order.
    pub(super) fn id_and_settings(self) -> (&'static str, Vec<String>) {
        let differing = |named: Self| {
            Setting::ALL
                .into_iter()
                .filter(move |setting| setting.value(self) != setting.value(named))
        };
        let (named, id) = Self::NAMED
            .into_iter()
            .min_by_key(|&(named, _)| differing(named).count())
            .expect("the registry has configurations");
        let settings = differing(named)
            .map(|setting| format!("{}={}", setting.name(), setting.value(self)))
            .collect();
        (id, settings)
    }

    /// Returns this configuration with the setting `key` changed to `value`.
    pub(super) fn with_setting(self, key: &str, value: &str) -> Result<Self, ParseConfigError> {
        let setting = Setting::from_name(key).ok_or_else(|| ParseConfigError::UnknownKey { key: key.to_owned() })?;
        setting.with(self, value).ok_or_else(|| ParseConfigError::InvalidValue {
            key: setting.name(),
            value: value.to_owned(),
        })
    }
}

/// Writes `id`, followed by `settings` in parentheses if there are any.
pub(super) fn write_with_settings(formatter: &mut Formatter<'_>, id: &str, settings: &[String]) -> fmt::Result {
    formatter.write_str(id)?;
    if !settings.is_empty() {
        write!(formatter, "({})", settings.join(","))?;
    }
    Ok(())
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
    Symmetry,
    LocalSearch,
}

impl Setting {
    const ALL: [Self; 15] = [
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
        Self::Symmetry,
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
            Self::Symmetry => "sym",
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
            Self::Seed => config.seed.map_or_else(|| "none".to_owned(), seed_text),
            Self::Strategy => match config.strategy {
                Strategy::Dfs => "dfs".to_owned(),
                Strategy::LubyDfs { unit } => format!("luby:{unit}"),
                Strategy::Hbfs => "hbfs".to_owned(),
                Strategy::ParallelHbfs => "phbfs".to_owned(),
                Strategy::DeterministicHbfs { tasks } => format!("dhbfs:{tasks}"),
            },
            Self::Order => match config.order {
                Order::Rule(rule) => selection_name(rule),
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
            Self::Symmetry => switch(config.symmetry).to_owned(),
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
                    seed => Some(seed_from_text(seed)?),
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
                    "wdeg" => Order::WeightedDegree,
                    rule => Order::Rule(selection_from_name(rule)?),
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
            Self::Symmetry => Config {
                symmetry: switch(value)?,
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

/// Returns the text of an RN seed: its id if it is named, and otherwise
/// `TIMING:SELECTION`.
fn seed_text(seed: heuristic::Config) -> String {
    seed.id().map_or_else(
        || {
            let timing = match seed.timing {
                Timing::Early => "early",
                Timing::Late => "late",
            };
            format!("{timing}:{}", selection_name(seed.selection))
        },
        str::to_owned,
    )
}

/// Returns the RN seed that `text` names by its id or as `TIMING:SELECTION`.
fn seed_from_text(text: &str) -> Option<heuristic::Config> {
    heuristic::Config::from_id(text).or_else(|| {
        let (timing, selection) = text.split_once(':')?;
        Some(heuristic::Config {
            timing: match timing {
                "early" => Timing::Early,
                "late" => Timing::Late,
                _ => return None,
            },
            selection: selection_from_name(selection)?,
        })
    })
}

/// Returns the name of a rule that picks a node.
fn selection_name(selection: Selection) -> &'static str {
    match selection {
        Selection::Llvm => "llvm",
        Selection::Ratio => "ratio",
        Selection::MaxDegree => "max_degree",
    }
}

/// Returns the rule named `name`, the inverse of [`selection_name`].
fn selection_from_name(name: &str) -> Option<Selection> {
    match name {
        "llvm" => Some(Selection::Llvm),
        "ratio" => Some(Selection::Ratio),
        "max_degree" => Some(Selection::MaxDegree),
        _ => None,
    }
}

/// Where a text breaks the grammar of a configuration or a portfolio: at
/// byte `offset`, where it needs `expected`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SyntaxError {
    pub(super) offset: usize,
    pub(super) expected: &'static str,
}

/// A reader of the tokens that the text forms of configurations and
/// portfolios share. Whitespace around tokens is ignored. IDs, keys and
/// values are words of ASCII letters, digits, `_`, `.` and `:`.
pub(super) struct Reader<'t> {
    text: &'t str,
    offset: usize,
}

impl<'t> Reader<'t> {
    pub(super) fn new(text: &'t str) -> Self {
        Self { text, offset: 0 }
    }

    /// Reads the settings in parentheses that follow an id, as pairs of a
    /// key and its value in the order written, or none if no parenthesis
    /// comes next. A key that comes twice is refused.
    pub(super) fn settings(&mut self) -> Result<Vec<(&'t str, &'t str)>, ParseConfigError> {
        let mut settings: Vec<(&str, &str)> = Vec::new();
        if !self.eat('(') {
            return Ok(settings);
        }
        loop {
            let key = self.word("a setting")?;
            if settings.iter().any(|&(earlier, _)| earlier == key) {
                return Err(ParseConfigError::RepeatedKey { key: key.to_owned() });
            }
            self.expect('=', "'='")?;
            settings.push((key, self.word("a value")?));
            if !self.eat(',') {
                break;
            }
        }
        self.expect(')', "',' or ')'")?;
        Ok(settings)
    }

    /// Reads a word, or fails with `expected` if none starts here.
    pub(super) fn word(&mut self, expected: &'static str) -> Result<&'t str, SyntaxError> {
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

    /// Takes the word `word` if it comes next, and returns whether it did.
    pub(super) fn eat_word(&mut self, word: &str) -> bool {
        let start = self.offset;
        let is_next = self.word("a word") == Ok(word);
        if !is_next {
            self.offset = start;
        }
        is_next
    }

    /// Takes `symbol` if it comes next, and returns whether it did.
    pub(super) fn eat(&mut self, symbol: char) -> bool {
        self.skip_whitespace();
        let is_next = self.text[self.offset..].starts_with(symbol);
        if is_next {
            self.offset += symbol.len_utf8();
        }
        is_next
    }

    /// Takes `symbol`, or fails with `expected`.
    pub(super) fn expect(&mut self, symbol: char, expected: &'static str) -> Result<(), SyntaxError> {
        if self.eat(symbol) {
            Ok(())
        } else {
            Err(self.syntax(expected))
        }
    }

    /// Checks that only whitespace is left, or fails with `expected`.
    pub(super) fn finish(&mut self, expected: &'static str) -> Result<(), SyntaxError> {
        self.skip_whitespace();
        if self.offset == self.text.len() {
            Ok(())
        } else {
            Err(self.syntax(expected))
        }
    }

    fn skip_whitespace(&mut self) {
        let rest = &self.text[self.offset..];
        self.offset += rest.len() - rest.trim_start().len();
    }

    fn syntax(&self, expected: &'static str) -> SyntaxError {
        SyntaxError {
            offset: self.offset,
            expected,
        }
    }
}
