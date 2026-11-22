//! The run record and its JSON schema.

use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::marker::PhantomData;
use std::path::Path;
use std::time::Instant;

use campion_core::{Cost, Limits, Report, Statistics, Status};
use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};

/// The schema version that every [`RunRecord`] carries. It changes whenever the
/// JSON changes in a way that a reader of the old schema would misunderstand.
pub const SCHEMA_VERSION: u32 = 1;

/// How a run went, and the schema of its JSON form.
///
/// A record serializes to one JSON object. This one comes from a brute-force
/// PBQP solve:
///
/// ```json
/// {
///   "schema_version": 1,
///   "instance": {
///     "path": "tests/fixtures/tiny.pbqp.gz",
///     "format": "pbqp",
///     "sha256": "d4db90423efc2f0a358cf84bcf7e2076229b01b319aa13448f811642ed6969b4"
///   },
///   "solver": { "id": "pbqp.brute_force", "configuration": {}, "seed": null },
///   "limits": { "time_seconds": null, "nodes": null },
///   "costs": { "type": "i64", "digits": 6 },
///   "status": "optimal",
///   "solution": { "cost": 1750000, "certificate": [1, 1] },
///   "lower_bound": 1750000,
///   "statistics": { "nodes": 4, "elapsed_seconds": 0.00001 },
///   "trace": null
/// }
/// ```
///
/// # Fields
///
/// - `schema_version` is [`SCHEMA_VERSION`].
/// - `instance` identifies the instance. `path` is the path as given and
///   `format` is the file's extension without any compression suffix. `sha256`
///   is the lower-case hex digest of the decompressed bytes, so compressed
///   copies of a file share their identity.
/// - `solver` has the solver's `id`, its `configuration` as a map from strings
///   to strings, and its `seed`. A `null` seed means the solver uses none.
/// - `limits` are the limits the run was given, in seconds and search nodes.
/// - `costs` says how to read every cost in the record. `type` is `i64` or
///   `f64`, and a real cost is the recorded cost divided by 10 to the power of
///   `digits`. An `f64` run always has zero digits.
/// - `status` is `optimal`, `feasible`, `infeasible` or `unknown`.
/// - `solution` has the `cost`, which is the problem's objective value in either
///   direction, and the `certificate`, which is the family's assignment. A run
///   without a solution has neither.
/// - `lower_bound` is the best proven lower bound on the optimal cost. A proven
///   optimum is its own bound, whichever way the problem runs.
/// - `statistics` has the search `nodes` visited and `elapsed_seconds`, the
///   wall-clock time of the solve alone.
/// - `trace` is the anytime progress of the solve, or `null` when the adapter
///   does not observe its solver's progress. It has two lists, `solutions` and
///   `lower_bounds`, of points `{ "elapsed_seconds": 0.25, "cost": 1750000 }`,
///   each in the order the solve reported them. `solutions` holds the cost of
///   each improving solution, so its costs strictly fall, and `lower_bounds`
///   holds each rise of the proven lower bound. `elapsed_seconds` is the
///   wall-clock time since the adapter began the solve, so it can exceed
///   `statistics.elapsed_seconds` by the adapter's own overhead. The final
///   `solution` and `lower_bound` stay the result of the run, and a trace can
///   end with a point that is less than final, for example when the solver
///   proves its bound without reporting it. Records written before the trace
///   existed have no `trace` key, which reads as `null`.
///
/// # Missing and infinite values
///
/// A missing value is always JSON `null`, and no key is ever left out. That
/// covers `seed`, each limit, `solution`, `lower_bound` and `trace`.
///
/// An infinite cost is the string `"inf"`, as in the `.pbqp` format, because
/// `serde_json` writes a float infinity as `null`, which would mean missing.
/// Only a lower bound can be infinite, because a solution has a finite cost.
/// Finite costs are JSON numbers, and an `i64` cost is written exactly.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunRecord<A> {
    /// The version of this schema.
    pub schema_version: u32,
    /// The instance the run solved.
    pub instance: InstanceIdentity,
    /// The solver that ran.
    pub solver: SolverInfo,
    /// The limits the run was given.
    #[serde(serialize_with = "serialize_limits")]
    pub limits: Limits,
    /// How to read the costs of this record.
    pub costs: CostScale,
    /// The kind of result the solve reached.
    #[serde(serialize_with = "serialize_status")]
    pub status: Status,
    /// The solution, if the solver found one.
    pub solution: Option<RecordedSolution<A>>,
    /// The best proven lower bound on the optimal cost, if the solver has one.
    pub lower_bound: Option<CostValue>,
    /// The effort the solve spent.
    #[serde(serialize_with = "serialize_statistics")]
    pub statistics: Statistics,
    /// The progress of the solve, if the adapter observed it.
    pub trace: Option<Trace>,
}

impl<A: Clone> RunRecord<A> {
    pub(crate) fn new<C: RecordedCost>(
        instance: InstanceIdentity,
        solver: SolverInfo,
        limits: Limits,
        digits: u32,
        report: Report<C, A>,
        trace: Option<Trace>,
    ) -> Self {
        let Report { outcome, statistics } = report;
        Self {
            schema_version: SCHEMA_VERSION,
            instance,
            solver,
            limits,
            costs: CostScale {
                cost_type: C::TYPE,
                digits,
            },
            status: outcome.status(),
            solution: outcome.solution().map(|solution| RecordedSolution {
                cost: solution.cost().to_value(),
                certificate: solution.assignment().clone(),
            }),
            lower_bound: outcome.lower_bound().map(RecordedCost::to_value),
            statistics,
            trace,
        }
    }
}

/// The anytime progress of a solve, as a [`Tracer`] recorded it: each
/// improving solution and each rise of the lower bound, with its time.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Trace {
    /// The cost of each improving solution, in the order found.
    pub solutions: Vec<TracePoint>,
    /// Each rise of the proven lower bound, in the order proved.
    pub lower_bounds: Vec<TracePoint>,
}

/// One point of a [`Trace`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TracePoint {
    /// The wall-clock seconds since the solve began.
    pub elapsed_seconds: f64,
    /// The recorded cost of the solution or bound.
    pub cost: CostValue,
}

/// Records a [`Trace`] while a solve runs, timing each point from the moment
/// the tracer was created.
///
/// An adapter whose solver reports its progress creates one just before the
/// solve and passes on each report:
///
/// ```
/// use campion_runner::Tracer;
///
/// let mut tracer = Tracer::<i64>::start();
/// tracer.solution(12);
/// tracer.lower_bound(7);
/// tracer.solution(9);
/// let trace = tracer.finish();
/// assert_eq!(trace.solutions.len(), 2);
/// assert_eq!(trace.lower_bounds.len(), 1);
/// ```
#[derive(Debug, Clone)]
pub struct Tracer<C> {
    start: Instant,
    trace: Trace,
    cost: PhantomData<C>,
}

impl<C: RecordedCost> Tracer<C> {
    /// Starts an empty trace whose times count from now.
    pub fn start() -> Self {
        Self {
            start: Instant::now(),
            trace: Trace::default(),
            cost: PhantomData,
        }
    }

    /// Records that the solve has just found a solution of cost `cost`, lower
    /// than every one recorded before.
    pub fn solution(&mut self, cost: C) {
        let point = self.point(cost);
        self.trace.solutions.push(point);
    }

    /// Records that the solve has just proved the lower bound `bound`, higher
    /// than every one recorded before.
    pub fn lower_bound(&mut self, bound: C) {
        let point = self.point(bound);
        self.trace.lower_bounds.push(point);
    }

    /// Returns the recorded trace.
    pub fn finish(self) -> Trace {
        self.trace
    }

    fn point(&self, cost: C) -> TracePoint {
        TracePoint {
            elapsed_seconds: self.start.elapsed().as_secs_f64(),
            cost: cost.to_value(),
        }
    }
}

/// What identifies the instance of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstanceIdentity {
    /// The path as given. Bytes that are not UTF-8 show as replacement
    /// characters.
    pub path: String,
    /// The file's extension, without any compression suffix.
    pub format: String,
    /// The lower-case hex SHA-256 of the decompressed bytes.
    pub sha256: String,
}

impl InstanceIdentity {
    pub(crate) fn new(path: &Path, format: String, bytes: &[u8]) -> Self {
        Self {
            path: path.to_string_lossy().into_owned(),
            format,
            sha256: sha256_hex(bytes),
        }
    }
}

/// Returns the lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The solver of a run, as its adapter describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SolverInfo {
    /// The solver's name, such as `pbqp.brute_force`.
    pub id: String,
    /// The settings that shape the solver's behaviour.
    pub configuration: BTreeMap<String, String>,
    /// The random seed, or `None` if the solver uses no randomness.
    pub seed: Option<u64>,
}

/// How to read the costs of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CostScale {
    /// `i64` or `f64`.
    #[serde(rename = "type")]
    pub cost_type: &'static str,
    /// A real cost is the recorded cost divided by 10 to this power.
    pub digits: u32,
}

/// A solution in a record. It always has both parts, so that a cost cannot
/// appear without the certificate that backs it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecordedSolution<A> {
    /// The recorded cost of the certificate.
    pub cost: CostValue,
    /// The family's assignment.
    pub certificate: A,
}

/// A cost in a record, which serializes as the record's schema says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CostValue {
    /// A finite `i64` cost.
    Integer(i64),
    /// A finite `f64` cost.
    Float(f64),
    /// The infinite cost of either type.
    Infinite,
}

/// Writes the cost as the record's JSON does, with `inf` for infinity.
///
/// ```
/// use campion_runner::CostValue;
///
/// assert_eq!(CostValue::Integer(-3).to_string(), "-3");
/// assert_eq!(CostValue::Float(0.5).to_string(), "0.5");
/// assert_eq!(CostValue::Infinite.to_string(), "inf");
/// ```
impl Display for CostValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(cost) => cost.fmt(formatter),
            Self::Float(cost) => cost.fmt(formatter),
            Self::Infinite => formatter.write_str("inf"),
        }
    }
}

impl Serialize for CostValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Integer(cost) => serializer.serialize_i64(cost),
            Self::Float(cost) => serializer.serialize_f64(cost),
            Self::Infinite => serializer.serialize_str("inf"),
        }
    }
}

/// A cost type that a record can hold.
pub trait RecordedCost: Cost {
    /// The name of this type in a record.
    const TYPE: &'static str;

    /// Converts this cost to its recorded value.
    ///
    /// # Panics
    ///
    /// Panics if the cost is not [valid](Cost::is_valid), because a solver must
    /// never report such a cost.
    fn to_value(self) -> CostValue;
}

impl RecordedCost for i64 {
    const TYPE: &'static str = "i64";

    fn to_value(self) -> CostValue {
        if Cost::is_infinite(self) {
            CostValue::Infinite
        } else {
            CostValue::Integer(self)
        }
    }
}

impl RecordedCost for f64 {
    const TYPE: &'static str = "f64";

    fn to_value(self) -> CostValue {
        assert!(self.is_valid(), "solver bug: {self} is not a valid cost");
        if Cost::is_infinite(self) {
            CostValue::Infinite
        } else {
            CostValue::Float(self)
        }
    }
}

// `campion-core` carries no serialisation, so the record serializes its core
// types here.

fn serialize_limits<S: Serializer>(limits: &Limits, serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct RecordedLimits {
        time_seconds: Option<f64>,
        nodes: Option<u64>,
    }
    RecordedLimits {
        time_seconds: limits.time.map(|time| time.as_secs_f64()),
        nodes: limits.nodes,
    }
    .serialize(serializer)
}

fn serialize_status<S: Serializer>(status: &Status, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(match status {
        Status::Optimal => "optimal",
        Status::Feasible => "feasible",
        Status::Infeasible => "infeasible",
        Status::Unknown => "unknown",
    })
}

fn serialize_statistics<S: Serializer>(statistics: &Statistics, serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct RecordedStatistics {
        nodes: u64,
        elapsed_seconds: f64,
    }
    RecordedStatistics {
        nodes: statistics.nodes,
        elapsed_seconds: statistics.elapsed.as_secs_f64(),
    }
    .serialize(serializer)
}
