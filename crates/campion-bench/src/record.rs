//! The JSON line of one benchmark run.

use campion_runner::RunRecord;
use serde::Serialize;

use crate::environment::{Commit, Hardware};
use crate::families::clustering::Agreement;
use crate::known::{Disagreement, Known};
use crate::manifest::Entry;
use crate::options::Options;

/// The schema version that every [`BenchRecord`] carries. It changes whenever
/// the JSON changes in a way that a reader of the old schema would
/// misunderstand, independently of the schema of the nested run record.
const SCHEMA_VERSION: u32 = 2;

/// A run of one manifest entry, and the schema of its JSON line.
///
/// A record serializes to one JSON object on one line. It is shown here over
/// several lines:
///
/// ```json
/// {
///   "schema_version": 2,
///   "name": "uniform-12-1.pbqp",
///   "commit": { "id": "81963c7c1bc73157fbbcc51c6dac2f09b68ce342", "dirty": false },
///   "hardware": {
///     "os": "macos",
///     "arch": "aarch64",
///     "cpu": "Apple M3",
///     "logical_cores": 8,
///     "memory_bytes": 17179869184
///   },
///   "known": { "optimum": "-267" },
///   "options": {},
///   "contradiction": null,
///   "changed_regression": null,
///   "run": { "schema_version": 5, "instance": { "...": "..." } }
/// }
/// ```
///
/// # Fields
///
/// - `schema_version` is the version of this wrapper.
/// - `name` is the entry's name in the manifest.
/// - `commit` has the `id` of the commit that the working directory has checked
///   out, and `dirty`, which says whether tracked files have uncommitted
///   changes.
/// - `hardware` describes the machine: `os` and `arch` as Rust names them, then
///   the `cpu` model, the `logical_cores` and the `memory_bytes`.
/// - `known` is the entry's known value, as a string with the manifest's real
///   cost, under its kind: `optimum`, a proven optimum; `best_known`, the best
///   known feasible cost, which a manifest may still write as `best_bound`; or
///   `regression`, a cost that the same solver produced earlier, or any known
///   value of a summary cost. A run whose `run.cost_role` is `summary` only
///   ever has a `regression` value. It is `null` when the entry has a
///   `regression` value but `--solver` ran another solver than the
///   manifest's, so that the value says nothing about the run.
/// - `options` is the entry's `options` table as the manifest writes it, and
///   `{}` for an entry without one, so copying it into a manifest repeats the
///   run. The settings the adapter actually used, including its defaults, are
///   in `run.solver.configuration` and `run.solver.seed`, as each adapter
///   documents.
/// - `contradiction` says how the run contradicts an `optimum` or a
///   `best_known` value.
/// - `changed_regression` says how the run's cost differs from a `regression`
///   value. That is a change in the solver's result, not a contradiction.
/// - `run` is the [`RunRecord`], with its own schema version. It stays nested
///   because the two versions would otherwise clash. Its `solver.id` is the
///   effective solver and canonical configuration: the solver that ran,
///   whether the manifest or `--solver` gave it, with an exact PBQP
///   configuration in its canonical
///   [text](campion_pbqp::exact#configuration-text), which is the id of a
///   named one.
/// - `agreement` belongs to the clustering family alone. A k-means run of an
///   entry with ground truth that found a solution has it, as
///   `{ "ari": 0.98, "nmi": 0.97 }`: the adjusted Rand index and the normalised
///   mutual information of the solution's labels and the true ones, which
///   [`campion_clustering::agreement`] defines. It is reporting only, and
///   changes no cost or check.
///
/// Apart from `agreement`, which every other record leaves out, so that the
/// records of other families keep their schema, a missing value is always JSON
/// `null`, and no key is ever left out. That covers `commit` outside a Git
/// checkout, `cpu`, `logical_cores` and `memory_bytes` on a system that does
/// not report them, and `known`, `contradiction` and `changed_regression`.
#[derive(Debug, Serialize)]
pub struct BenchRecord<'a, A, W> {
    schema_version: u32,
    name: &'a str,
    commit: Option<&'a Commit>,
    hardware: &'a Hardware,
    known: Option<&'a Known>,
    options: &'a Options,
    contradiction: Option<&'a str>,
    changed_regression: Option<&'a str>,
    run: &'a RunRecord<A, W>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agreement: Option<&'a Agreement>,
}

impl<'a, A, W> BenchRecord<'a, A, W> {
    pub fn new(
        entry: &'a Entry,
        commit: Option<&'a Commit>,
        hardware: &'a Hardware,
        disagreement: Option<&'a Disagreement>,
        run: &'a RunRecord<A, W>,
        agreement: Option<&'a Agreement>,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: &entry.name,
            commit,
            hardware,
            known: entry.known.as_ref(),
            options: &entry.options,
            contradiction: match disagreement {
                Some(Disagreement::Contradiction(message)) => Some(message),
                _ => None,
            },
            changed_regression: match disagreement {
                Some(Disagreement::ChangedRegression(message)) => Some(message),
                _ => None,
            },
            run,
            agreement,
        }
    }
}
