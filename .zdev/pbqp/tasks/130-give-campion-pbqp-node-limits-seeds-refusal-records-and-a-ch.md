+++
schema_version = 1
id = "pbqp-130"
key = "cli-bounded-runs"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
blocked_by = ["pbqp-071", "structure-023"]
+++
# Give `campion pbqp` node limits, seeds, refusal records and a check command

## Outcome

`campion pbqp solve` takes a node limit and a seed. A new `campion pbqp check` verifies an assignment against an instance and reports its exact cost. Under `--json`, every solve prints one versioned run record with a machine-readable stop or refusal reason, including recognised refusals such as range, format and unsupported-option errors.

## Context

The Loom report (summarised in the layout-generator task) asked for stable bounded runs:

- time and node limits;
- one versioned JSON record for normal completion, limits and recognised refusals;
- a public check command;
- a deterministic node-limit test that tells apart a stop with no incumbent, a stop with a checked incumbent and a finished search;
- a refusal followed by a solvable case giving two usable records.

The solve command already has `--algorithm`, `--time-limit`, `--json`, `--opb` and `--proof` (crates/campion-cli/src/pbqp.rs and main.rs, including `solve_with_limits` and `EXIT_CODES`). `campion_core::Limits` already has a node limit. Today's `RunRecord` (crates/campion-runner/src/record.rs) represents successful runs only and has no stop reason, and the search's `Control` (search/control.rs) keeps only a stop flag, not why it stopped. Build on structure-023's redesigned record: bound, direction and witness.

The RII and RM orderings are deterministic. `exact::Config.seed` selects an RN initial-solution heuristic and is not a random seed. The user decided on 2026-11-22 that `--seed` applies to pbqp-071's `pbqp.ls_descent`, and every other algorithm refuses it. The checker is `SolutionChecker::recompute_cost` (crates/campion-pbqp/src/check.rs). It distinguishes wrong length, out-of-domain options, forbidden unary choices and forbidden pairs.

## Boundaries

- Existing success statuses and exit codes keep their meaning. Change the record schema only under record.rs's versioning rule.
- No new randomisation in existing algorithms.
- Other families' commands are unchanged except through shared helpers.

## Done when

- [ ] The help documents `--node-limit` and `--seed`, and the seed is recorded in the run record. Each algorithm either enforces a requested limit or refuses it with a documented unsupported-option refusal; no accepted limit is silently ignored (the RN adapters ignore `Limits` today). The docs state how descent's work budget relates to the node limit. `--seed` with any algorithm other than `pbqp.ls_descent` is a documented refusal.
- [ ] The record gives a machine-readable reason: completed, time limit, node limit, or a refusal with its kind and message. The actual termination reason is carried from the solver through the runner, not inferred from final statistics, with a documented precedence when limits coincide. The docs state which metadata a refusal record carries when the instance was never parsed (for example, no cost scale or checksum) and whether command-line syntax errors produce a record.
- [ ] `campion pbqp check INSTANCE ASSIGNMENT` takes a documented assignment form: a file or inline zero-based option positions in node order, accepting the solver's own output unchanged. It prints the exact cost, or reports wrong length, out-of-domain options, forbidden unary choices and forbidden pairs, with documented exit codes.
- [ ] CLI tests cover node-limit stops with no incumbent and with an incumbent, a finished search, explicit time-limit and node-limit reasons, RN's refusal of a node limit, a completed run whose final statistics reach a limit, a refusal record followed by a solvable run, `check` accepting the solver's output, and each `check` failure kind.

## Validation

- Run `just check`.
