//! The run record and its JSON schema.

use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::marker::PhantomData;
use std::path::Path;
use std::time::Instant;

use campion_core::{Cost, Direction, HeapLex, Lex, Limits, Report, Statistics, Status, StopReason};
use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::Solved;

/// The schema version that every [`RunRecord`] and
/// [`RefusalRecord`](crate::RefusalRecord) carries. It changes whenever the
/// JSON changes in a way that a reader of the old schema would misunderstand.
///
/// Version 5 added `evidence`; a reader of version 4 would take an unbounded
/// flow network, whose status is `unknown`, for a run that stopped without a
/// proof. Version 4 added `cost_role`; a reader of version 3 would take a
/// summary for an objective. Version 3 added `stop` and the refusal record, whose
/// `status` is `null`, which a reader of version 2 would misread. Version 2
/// added `bound`, `direction` and `witness`.
pub const SCHEMA_VERSION: u32 = 5;

/// What a run's cost means, as its adapter declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostRole {
    /// The cost is the objective that the solver optimises or bounds.
    Objective,
    /// The cost condenses a result that has no objective, such as a count, a
    /// sum of distances or an iteration count. It orders no results and has
    /// no optimum, so a record with this role is never `optimal` and has no
    /// bound.
    Summary,
}

/// How a run went, and the schema of its JSON form.
///
/// A record serializes to one JSON object. This one comes from a brute-force
/// PBQP solve:
///
/// ```json
/// {
///   "schema_version": 5,
///   "instance": {
///     "path": "tests/fixtures/tiny.pbqp.gz",
///     "format": "pbqp",
///     "sha256": "d4db90423efc2f0a358cf84bcf7e2076229b01b319aa13448f811642ed6969b4"
///   },
///   "solver": { "id": "pbqp.brute_force", "configuration": {}, "seed": null },
///   "limits": { "time_seconds": null, "nodes": null },
///   "costs": { "type": "i64", "digits": 6 },
///   "direction": "minimise",
///   "cost_role": "objective",
///   "status": "optimal",
///   "solution": { "cost": 1750000, "certificate": [1, 1] },
///   "bound": 1750000,
///   "witness": null,
///   "evidence": null,
///   "statistics": { "nodes": 4, "elapsed_seconds": 0.00001 },
///   "trace": null,
///   "stop": { "reason": "completed" }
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
/// - `costs` says how to read every cost in the record. `type` is `i64`,
///   `i128`, `f64` or `lex`, and a real cost is the recorded cost divided by
///   10 to the power of `digits`. An `f64` or `lex` run always has zero
///   digits. An `i128` cost can exceed 2⁶³ in magnitude, so a reader that
///   holds integers in 64 bits cannot parse every `i128` record; it cannot
///   misread one either. A finite `lex` cost is an array of the solver's K
///   components, most important first, such as `[0, 3, -2]`, compared
///   lexicographically; a reader of the older types fails on it rather than
///   misreading it.
/// - `direction` is `minimise` or `maximise`, the way the problem's objective
///   runs. A summary cost orders nothing, so its direction means nothing;
///   summary adapters declare `minimise`.
/// - `cost_role` is `objective` when the cost is what the solver optimises or
///   bounds, and `summary` when it condenses a result that has no objective,
///   such as a DBSCAN noise count, a PageRank iteration count or a sum of
///   shortest distances. A summary is never compared with an optimum or ranked
///   by a primal gap. A run whose solver proved its result records the status
///   `feasible` for a summary, never `optimal`, and its `bound` and `witness`
///   are always `null`; the certificate keeps the whole result. No summary
///   adapter has a witness to lose.
/// - `status` is `optimal`, `feasible`, `infeasible` or `unknown`. A summary
///   is `feasible` both when its solver completed and when a limit cut it
///   short, so a reader tells the two apart by `stop`. Every summary adapter
///   today runs to completion and leaves `stop` `null`; an iteration limit
///   from a solver's own options shows in its certificate.
/// - `solution` has the `cost`, which is the problem's objective value in either
///   direction, and the `certificate`, which is the family's assignment. A run
///   without a solution has neither.
/// - `bound` is the proven bound on the optimal cost in the problem's
///   direction: a lower bound when it minimises and an upper bound when it
///   maximises. It is never worse than the solution's cost, and a proven
///   optimum is its own bound.
/// - `witness` is the solver's evidence for `bound`, in a form the solver
///   chooses, or `null` when the run has no bound or the solver gives no
///   evidence. A witness may instead prove a weaker bound, such as the bound
///   at the root of a search that went on to raise it, and then its form
///   states the bound it proves. The form can also carry the evidence itself,
///   such as the certificate that a PBQP exact adapter keeps beside its root
///   bound when it is asked to.
/// - `evidence` is the family's evidence for the outcome, which no other key
///   has a place for, or `null` when the family has none for this run.
///   Otherwise it is an object such as
///   `{ "kind": "unbounded_cycle", "payload": null }`. The `kind`, a string
///   that the family names and documents, says what the evidence shows. The
///   `payload` is the evidence itself, in the form the family documents for
///   that kind, or `null` when the adapter keeps it only on request and the
///   run did not ask, so that a default record stays small and still says
///   what the run proved. The flow adapters of `campion-flow` keep it on
///   request. They have the kinds `infeasible_cut`, beside the status
///   `infeasible`, and `unbounded_cycle`, beside the status `unknown`,
///   because an unbounded network has no optimum and the status has no case
///   for it. The planarity adapter of `campion-graph` always keeps it, with
///   the kind `kuratowski_subdivision` beside the status `infeasible`.
/// - `statistics` has the search `nodes` visited and `elapsed_seconds`, the
///   wall-clock time of the solve alone.
/// - `trace` is the anytime progress of the solve, or `null` when the adapter
///   does not observe its solver's progress. It has two lists, `solutions` and
///   `bounds`, of points `{ "elapsed_seconds": 0.25, "cost": 1750000 }`, each
///   in the order the solve reported them. `solutions` holds the cost of each
///   improving solution and `bounds` each tightening of the proven bound, both
///   in the record's `direction`: when it minimises, solution costs strictly
///   fall and bounds strictly rise. `elapsed_seconds` is the wall-clock time
///   since the adapter began the solve, so it can exceed
///   `statistics.elapsed_seconds` by the adapter's own overhead. The final
///   `solution` and `bound` stay the result of the run, and a trace can
///   end with a point that is less than final, for example when the solver
///   proves its bound without reporting it. Records written before the trace
///   existed have no `trace` key, which reads as `null`.
/// - `stop` says why the solve ended, as `{ "reason": "node_limit" }`, or is
///   `null` when the adapter does not know it from its solver. The `reason`
///   is `completed` when the solver reached its own end, `time_limit` or
///   `node_limit` when that limit stopped it, and `external_stop` when a
///   request from outside the solver did. The solver passes the reason on
///   from the point where it stopped; it is not inferred from the
///   statistics, so a search that proves its result on its last allowed node
///   is `completed`. A solve that proved its result is `completed` even if a
///   limit was reached at the same time; otherwise the first limit or request
///   that the solver observed wins, and the node limit when one check finds
///   both limits reached. A [`RefusalRecord`](crate::RefusalRecord) has the
///   reason `refused`.
///
/// # Missing and infinite values
///
/// A missing value is always JSON `null`, and no key is ever left out. That
/// covers `seed`, each limit, `solution`, `bound`, `witness`, `evidence`,
/// evidence's `payload`, `trace` and `stop`.
/// A solver that gives no evidence has the witness `null` even with a bound.
///
/// An infinite cost is the string `"inf"`, as in the `.pbqp` format, because
/// `serde_json` writes a float infinity as `null`, which would mean missing.
/// Only a bound can be infinite, because a solution has a finite cost. An
/// infinite upper bound of a maximising problem is trivially valid.
/// Finite scalar costs are JSON numbers, and an `i64` or `i128` cost is
/// written exactly.
///
/// # Family evidence
///
/// Some families have evidence that the other keys have no place for, such as
/// a flow network's infeasible cut, or the feasible flow and negative cycle
/// that make it unbounded. The adapter returns it beside the report in
/// [`Solved`] as an [`Evidence`] with an explicit `kind`, and the record keeps
/// it under `evidence`. `Outcome` and `Status` do not grow to carry it. A
/// family that needs a new kind documents it with its adapters; a change to
/// this key's own shape needs a new schema version.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunRecord<A, W = ()> {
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
    /// The way the problem's objective runs.
    #[serde(serialize_with = "serialize_direction")]
    pub direction: Direction,
    /// Whether the cost is an objective or a summary.
    pub cost_role: CostRole,
    /// The kind of result the solve reached.
    #[serde(serialize_with = "serialize_status")]
    pub status: Status,
    /// The solution, if the solver found one.
    pub solution: Option<RecordedSolution<A>>,
    /// The proven bound on the optimal cost in the problem's direction, if
    /// the solver has one.
    pub bound: Option<CostValue>,
    /// The solver's evidence for `bound`, if the run has a bound.
    pub witness: Option<W>,
    /// The family's evidence for the outcome, if it has any.
    pub evidence: Option<Evidence>,
    /// The effort the solve spent.
    #[serde(serialize_with = "serialize_statistics")]
    pub statistics: Statistics,
    /// The progress of the solve, if the adapter observed it.
    pub trace: Option<Trace>,
    /// Why the solve ended, if the adapter knows it from the solver.
    #[serde(serialize_with = "serialize_stop")]
    pub stop: Option<StopReason>,
}

impl<A, W> RunRecord<A, W> {
    /// Records `solved`. A summary claims no optimum and proves no bound, so
    /// an optimal summary is recorded as feasible, and a summary keeps no
    /// bound or witness.
    pub(crate) fn new<C: RecordedCost>(
        instance: InstanceIdentity,
        solver: SolverInfo,
        direction: Direction,
        cost_role: CostRole,
        limits: Limits,
        costs: CostScale,
        solved: Solved<C, A, W>,
    ) -> Self {
        let Solved {
            report,
            trace,
            stop,
            evidence,
        } = solved;
        let Report { outcome, statistics } = report;
        let status = outcome.status();
        let bound = outcome.bound().map(RecordedCost::to_value);
        let (solution, witness) = outcome.into_solution_and_witness();
        let (status, bound, witness) = match cost_role {
            CostRole::Objective => (status, bound, witness),
            CostRole::Summary if status == Status::Optimal => (Status::Feasible, None, None),
            CostRole::Summary => (status, None, None),
        };
        Self {
            schema_version: SCHEMA_VERSION,
            instance,
            solver,
            limits,
            costs,
            direction,
            cost_role,
            status,
            solution: solution.map(|solution| RecordedSolution {
                cost: solution.cost().to_value(),
                certificate: solution.into_assignment(),
            }),
            bound,
            witness,
            evidence,
            statistics,
            trace,
            stop,
        }
    }
}

/// A family's evidence for a run's outcome, which a [`RunRecord`] keeps under
/// `evidence`, as its documentation describes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    /// What the evidence shows, as the family names it, such as
    /// `unbounded_cycle`.
    pub kind: &'static str,
    /// The evidence itself, in the form the family documents for `kind`, or
    /// `None` when the run was not asked to keep it.
    pub payload: Option<serde_json::Value>,
}

/// The anytime progress of a solve, as a [`Tracer`] recorded it: each
/// improving solution and each tightening of the bound, with its time.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Trace {
    /// The cost of each improving solution, in the order found.
    pub solutions: Vec<TracePoint>,
    /// Each tightening of the proven bound, in the order proved.
    pub bounds: Vec<TracePoint>,
}

/// One point of a [`Trace`].
#[derive(Debug, Clone, PartialEq, Serialize)]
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
/// tracer.bound(7);
/// tracer.solution(9);
/// let trace = tracer.finish();
/// assert_eq!(trace.solutions.len(), 2);
/// assert_eq!(trace.bounds.len(), 1);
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

    /// Records that the solve has just found a solution of cost `cost`, better
    /// than every one recorded before in the problem's direction.
    pub fn solution(&mut self, cost: C) {
        let point = self.point(cost);
        self.trace.solutions.push(point);
    }

    /// Records that the solve has just proved the bound `bound`, tighter than
    /// every one recorded before in the problem's direction.
    pub fn bound(&mut self, bound: C) {
        let point = self.point(bound);
        self.trace.bounds.push(point);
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
    /// `i64`, `i128`, `f64` or `lex`.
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
#[derive(Debug, Clone, PartialEq)]
pub enum CostValue {
    /// A finite `i64` or `i128` cost.
    Integer(i128),
    /// A finite `f64` cost.
    Float(f64),
    /// A finite lexicographic cost, its components most important first.
    Lex(Box<[i64]>),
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
/// assert_eq!(CostValue::Lex([0, 3, -2].into()).to_string(), "0,3,-2");
/// ```
impl Display for CostValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(cost) => cost.fmt(formatter),
            Self::Float(cost) => cost.fmt(formatter),
            Self::Lex(components) => {
                for (index, component) in components.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(",")?;
                    }
                    component.fmt(formatter)?;
                }
                Ok(())
            }
            Self::Infinite => formatter.write_str("inf"),
        }
    }
}

impl Serialize for CostValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::Integer(cost) => serializer.serialize_i128(cost),
            Self::Float(cost) => serializer.serialize_f64(cost),
            Self::Lex(ref components) => components.serialize(serializer),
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
        if Cost::is_infinite(&self) {
            CostValue::Infinite
        } else {
            CostValue::Integer(self.into())
        }
    }
}

impl RecordedCost for i128 {
    const TYPE: &'static str = "i128";

    fn to_value(self) -> CostValue {
        if Cost::is_infinite(&self) {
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
        if Cost::is_infinite(&self) {
            CostValue::Infinite
        } else {
            CostValue::Float(self)
        }
    }
}

impl<const K: usize> RecordedCost for Lex<K> {
    const TYPE: &'static str = "lex";

    fn to_value(self) -> CostValue {
        if self.is_infinite() {
            CostValue::Infinite
        } else {
            CostValue::Lex(self.to_array().into())
        }
    }
}

impl RecordedCost for HeapLex {
    const TYPE: &'static str = "lex";

    /// Records a zero that has no width as one component.
    fn to_value(self) -> CostValue {
        match self.components() {
            _ if self.is_infinite() => CostValue::Infinite,
            Some(components @ [_, ..]) => CostValue::Lex(components.into()),
            _ => CostValue::Lex([0].into()),
        }
    }
}

// `campion-core` carries no serialisation, so the record serializes its core
// types here.

fn serialize_stop<S: Serializer>(stop: &Option<StopReason>, serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct RecordedStop {
        reason: &'static str,
    }
    stop.map(|stop| RecordedStop {
        reason: match stop {
            StopReason::Completed => "completed",
            StopReason::TimeLimit => "time_limit",
            StopReason::NodeLimit => "node_limit",
            StopReason::External => "external_stop",
        },
    })
    .serialize(serializer)
}

pub(crate) fn serialize_limits<S: Serializer>(limits: &Limits, serializer: S) -> Result<S::Ok, S::Error> {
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

pub(crate) fn serialize_direction<S: Serializer>(direction: &Direction, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(match direction {
        Direction::Minimise => "minimise",
        Direction::Maximise => "maximise",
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
