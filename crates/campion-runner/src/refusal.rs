//! The record of a run that the runner or the adapter refused.

use std::path::Path;

use campion_core::{Direction, Limits};
use serde::{Serialize, Serializer};

use crate::record::{serialize_direction, serialize_limits};
use crate::{Adapter, CostRole, CostScale, RunError, SCHEMA_VERSION, SolverInfo, instance_format};

/// A run that [`run`](crate::run) refused, in the schema of a
/// [`RunRecord`](crate::RunRecord), so that a reader of run records reads it
/// too. This one comes from a PBQP heuristic that takes no node limit:
///
/// ```json
/// {
///   "schema_version": 5,
///   "instance": { "path": "tiny.pbqp", "format": "pbqp", "sha256": null },
///   "solver": { "id": "pbqp.rn_llvm", "configuration": {}, "seed": null },
///   "limits": { "time_seconds": null, "nodes": 10 },
///   "costs": null,
///   "direction": "minimise",
///   "cost_role": "objective",
///   "status": null,
///   "solution": null,
///   "bound": null,
///   "witness": null,
///   "evidence": null,
///   "statistics": null,
///   "trace": null,
///   "stop": {
///     "reason": "refused",
///     "kind": "unsupported_option",
///     "message": "cannot solve tiny.pbqp: pbqp.rn_llvm runs to completion, so it takes no node limit"
///   }
/// }
/// ```
///
/// # Fields
///
/// The keys are those of a run record, and `schema_version`, `solver`,
/// `limits`, `direction` and `cost_role` mean the same. The others differ:
///
/// - `instance` has the `path` as given and the `format` that the path names,
///   or `null` if it names none. Its `sha256` is `null` unless the instance
///   was read, which only a `solve` refusal implies.
/// - `costs` is `null` unless the instance was read, since the cost scale
///   comes from the instance.
/// - `status`, `solution`, `bound`, `witness`, `evidence`, `statistics` and
///   `trace` are always `null`: nothing was solved.
/// - `stop` has the `reason` `refused`, the `kind` of refusal and the
///   `message` that explains it. The kind is `unsupported_option` when the
///   solver cannot honour a limit or another option of the run, `open`,
///   `decompress` or `unknown_format` when the file cannot be opened, `read`
///   when the adapter cannot read it, and `solve` when the adapter refused to
///   solve the instance it read.
///
/// A command line that a program refuses before it runs anything, such as
/// one with an unknown option, is not a run, so it has no record.
#[derive(Debug, Clone, PartialEq)]
pub struct RefusalRecord {
    /// The version of this schema.
    pub schema_version: u32,
    /// What is known of the instance.
    pub instance: RefusedInstance,
    /// The solver that refused the run.
    pub solver: SolverInfo,
    /// The limits the run was given.
    pub limits: Limits,
    /// How to read the instance's costs, if it was read.
    pub costs: Option<CostScale>,
    /// The way the problem's objective runs.
    pub direction: Direction,
    /// Whether the solver's cost is an objective or a summary.
    pub cost_role: CostRole,
    /// The kind of refusal, as [`RunError::kind`] names it.
    pub kind: &'static str,
    /// The message that explains the refusal.
    pub message: String,
}

/// What a [`RefusalRecord`] knows of its instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefusedInstance {
    /// The path as given.
    pub path: String,
    /// The format that the path names, if any.
    pub format: Option<String>,
    /// The lower-case hex SHA-256 of the decompressed bytes, if the instance
    /// was read.
    pub sha256: Option<String>,
}

impl RefusalRecord {
    /// Returns the record of `adapter`'s run on the instance at `path` under
    /// `limits` that `run` refused with `error`.
    pub fn new<A: Adapter>(adapter: &A, path: &Path, limits: Limits, error: &RunError) -> Self {
        let (instance, costs) = match error {
            RunError::Solve { instance, costs, .. } => (
                RefusedInstance {
                    path: instance.path.clone(),
                    format: Some(instance.format.clone()),
                    sha256: Some(instance.sha256.clone()),
                },
                Some(*costs),
            ),
            _ => (
                RefusedInstance {
                    path: path.to_string_lossy().into_owned(),
                    format: instance_format(path),
                    sha256: None,
                },
                None,
            ),
        };
        Self {
            schema_version: SCHEMA_VERSION,
            instance,
            solver: adapter.solver(),
            limits,
            costs,
            direction: adapter.direction(),
            cost_role: adapter.cost_role(),
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl Serialize for RefusalRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The keys of a run record, with `null` for what was never solved.
        #[derive(Serialize)]
        struct Recorded<'r> {
            schema_version: u32,
            instance: &'r RefusedInstance,
            solver: &'r SolverInfo,
            #[serde(serialize_with = "serialize_limits")]
            limits: Limits,
            costs: Option<CostScale>,
            #[serde(serialize_with = "serialize_direction")]
            direction: Direction,
            cost_role: CostRole,
            status: Option<()>,
            solution: Option<()>,
            bound: Option<()>,
            witness: Option<()>,
            evidence: Option<()>,
            statistics: Option<()>,
            trace: Option<()>,
            stop: Refused<'r>,
        }
        #[derive(Serialize)]
        struct Refused<'r> {
            reason: &'static str,
            kind: &'static str,
            message: &'r str,
        }
        Recorded {
            schema_version: self.schema_version,
            instance: &self.instance,
            solver: &self.solver,
            limits: self.limits,
            costs: self.costs,
            direction: self.direction,
            cost_role: self.cost_role,
            status: None,
            solution: None,
            bound: None,
            witness: None,
            evidence: None,
            statistics: None,
            trace: None,
            stop: Refused {
                reason: "refused",
                kind: self.kind,
                message: &self.message,
            },
        }
        .serialize(serializer)
    }
}
