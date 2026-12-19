+++
schema_version = 1
id = "pbqp-130"
key = "cli-bounded-runs"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["pbqp-071", "structure-023"]
+++
# Give `campion pbqp` node limits, a descent seed, stop and refusal records and a check command

## Outcome

`campion pbqp solve` takes a node limit, keeps fusion's seed, and gains an explicit `ls-descent` algorithm with its own move limit and seed. A new `campion pbqp check` verifies an assignment against an instance and recomputes its exact cost from the original tables. Under `--json`, every solve prints one versioned run record with a machine-readable reason why it stopped or was refused.

## Context

The Loom report (summarised in the layout-generator task) asked for stable bounded runs:

- time and node limits;
- one versioned JSON record for normal completion, limits and recognised refusals;
- a public check command;
- a deterministic node-limit test that tells apart a stop with no incumbent, a stop with a checked incumbent and a finished search;
- a refusal followed by a solvable case giving two usable records.

**Seeds.** pbqp-078 shipped `--seed` for fusion: `crates/campion-cli/src/pbqp.rs` declares it (around lines 76–78), refuses it for every other algorithm (around lines 189–191) and passes it to `Fusion::new` (around line 311). Keep that behaviour. The user decided on 2026-11-22 that `--seed` applies to pbqp-071's `pbqp.ls_descent`; the CLI has no descent algorithm yet, so add `ls-descent` (`pbqp.ls_descent`, experimental in `algorithms.toml`) with its own move limit and seed. Every deterministic algorithm refuses `--seed` with a documented error. `exact::Config.seed` selects an RN initial-solution heuristic and is not a random seed; do not reinterpret it.

**Stop reasons.** `search/control.rs` (around lines 19–81) keeps one stop flag that successful and interrupted workers share, so it cannot say why a solve stopped, and a completed solve that ends on node N can have the same statistics as an interrupted one. Carry the reason from the branch that stopped through the runner. Completion takes precedence once proof coverage is established; otherwise keep the first observed external stop, node limit or time limit, with a documented tie rule. structure-026 and structure-027 (cancellation handles and work units) are open; stay within PBQP's existing `Control` and `campion_core::Limits` and do not wait for them.

**Records.** structure-023 gave `RunRecord` (crates/campion-runner/src/record.rs) schema 2 with bound, direction and witness. Add the stop or refusal reason at the next schema version under record.rs's versioning rule, keep the existing success fields, and migrate the `benchmarks/*.py` readers with the schema; test a large integer cost through the actual reader. A refusal record may omit the cost scale and checksum when the instance was never parsed. Keep runner refusals separate from command-line syntax errors.

**Check.** The checker is `SolutionChecker::recompute_cost` (crates/campion-pbqp/src/check.rs). It distinguishes wrong length, out-of-domain options, forbidden unary choices and forbidden pairs. `pbqp check` accepts the solver's own assignment output unchanged, recomputes from the original tables and reports the original cost exactly: the scaled decimal value with its recorded digits, an i128 cost, or a lexicographic vector.

The existing command has `--algorithm`, `--time-limit`, `--json`, `--opb` and `--proof` (crates/campion-cli/src/pbqp.rs and main.rs, including `solve_with_limits` and `EXIT_CODES`).

## Boundaries

- Existing success statuses, exit codes and fusion's `--seed` keep their meaning.
- No new randomisation in existing algorithms.
- Other families' commands are unchanged except through shared helpers.
- No matrices are dumped into records.

## Done when

- [x] The help documents `--node-limit` and `--seed`. Fusion and `ls-descent` accept `--seed` and record it; every deterministic algorithm refuses it with a documented error. `ls-descent` has a documented move limit, and the docs state how it relates to the node limit. Each algorithm either enforces a requested node limit or refuses it with a documented unsupported-option refusal; no accepted limit is silently ignored (the RN adapters ignore `Limits` today).
- [x] The record gives a machine-readable reason: completed, time limit, node limit, external stop, or a refusal with its kind and message. The reason is carried from the solver through the runner, not inferred from final statistics, with completion taking precedence once coverage is established and a documented tie rule otherwise. The docs state which metadata a refusal record carries when the instance was never parsed and that command-line syntax errors are not runner refusals.
- [x] `campion pbqp check INSTANCE ASSIGNMENT` takes a documented assignment form, a file or inline zero-based option positions in node order, accepting the solver's own output unchanged. It prints the exact original cost (decimal with its digits, i128 or lexicographic vector), or reports wrong length, out-of-domain options, forbidden unary choices and forbidden pairs, with documented exit codes.
- [x] CLI round-trip tests cover a checked assignment, a node-limit stop with an incumbent and one without, a proof completed exactly at the node budget, explicit time-limit and node-limit reasons, RN's refusal of a node limit, a refusal record followed by a solvable run, fusion and `ls-descent` seeds, the seed refusal of a deterministic algorithm, `check` accepting the solver's output, and each `check` failure kind.
- [x] The `benchmarks/*.py` readers parse the new record version, and a test reads a cost above 2⁵³ exactly.

## Validation

- Run `just check`.

## Result

campion pbqp solve gains --node-limit and ls-descent; --seed for fusion and ls-descent (others refuse, exit 2); run records move to schema 3 with a stop reason (completed, time_limit, node_limit, external_stop; proof on the last allowed node is completed; node limit wins a tie); pbqp --json refusals print a refusal record; campion pbqp check verifies an assignment and prints the exact cost; StopReason and Limits::reached_by in core, Adapter::check_limits and solve_recorded in the runner; Python benchmark readers accept schema 2 and 3.

Validation:

- Worktree verifier: just check exit 0 (289 cargo results ok, pytest 865), ruff clean on changed benchmarks; fusion seed doc fix rechecked; identical staged diff on main.
