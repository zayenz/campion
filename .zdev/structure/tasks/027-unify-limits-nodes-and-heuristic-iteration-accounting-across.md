+++
schema_version = 1
id = "structure-027"
key = "limits-nodes-semantics"
area = "structure"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Define the work unit behind Limits::nodes for each algorithm that takes Limits

## Outcome

`Limits::nodes` is a reproducible work cap for searches and iterative heuristics, and `Statistics::nodes` reports the same unit the cap counts. Each algorithm that takes `Limits` documents its unit and either enforces a requested node or zero budget or refuses it; no ignored limit is reported as respected.

## Context

`docs/conventions.md` ("Open design points") records the conflict: scheduling's tabu search counts one iteration as one node so that a node budget reproduces a run, while clustering keeps iteration caps in each algorithm's `Options` (such as `lloyd::Options::max_iterations`), does not read `Limits::nodes`, and still reports completed iterations in `statistics.nodes`. Several adapters report zero nodes whatever the work (for example the project-scheduling heuristic adapters in `crates/campion-project-scheduling/src/runner.rs`, around lines 438–470), and `pbqp-130` needs a node limit that every PBQP algorithm either enforces or refuses.

The rule, decided 2026-12-12 after the external review:

- The unit is defined per algorithm: one DFS expansion for a search, one complete Lloyd pass, one tabu iteration, one decoded schedule. Each algorithm's docs name its unit, and `Statistics::nodes` counts it.
- When an algorithm also has its own maximum, such as `max_iterations`, the tighter of that and the requested cap applies. Separate parameters for convergence and training stay in `Options`.
- A zero budget may return a checked witness the algorithm already has, such as a greedy incumbent; otherwise it returns `Unknown` or refuses an unsupported zero limit.
- A fixed constructive rule with no meaningful partial output may run to completion; its docs say so, and a request for a node limit it cannot honour is refused rather than ignored.
- `crates/campion-clustering/src/lloyd.rs` (lines 74–77) promises a clustering after one pass even under an expired time limit. Changing that needs an explicit compatibility note in the clustering docs and the clustering brief's "Limits" bullet.

Start with the families that take `Limits` today (PBQP, clique, scheduling, clustering) and the adapters that report zero nodes. This task decides and implements the rule; `structure-026` adds cancellation on top of it.

## Boundaries

- Keep deterministic single-thread node stops exactly as they are, and keep the parallel overshoot that `crates/campion-pbqp/src/search/control.rs` documents.
- Change the run-record schema only under the versioning rule in `crates/campion-runner/src/record.rs`.
- Do not add a separate iteration limit to `campion-core`.

## Done when

- [x] `docs/conventions.md` states the rule above and removes the `Limits::nodes` entry from "Open design points"; an ADR records it if `campion-core` changes.
- [x] Every algorithm that takes `Limits` documents its work unit, and its runner adapter reports that unit in `Statistics::nodes`.
- [x] Each such algorithm enforces a requested node cap and a zero budget as the rule says, or refuses them with a documented error; tests cover a node-capped run, a zero budget and a refusal in at least scheduling, clustering and PBQP.
- [x] Any change to Lloyd's zero-time pass carries a compatibility note in the clustering docs and brief.

## Validation

- `cargo test --workspace --locked`
- `just rust`

## Result

Each algorithm documents the unit its node limit counts and stops at it; adapters without one refuse a node limit, as ADR 0017 and the conventions record.

Validation:

- just check passed on the implementation commit
- After rebasing: tests of campion-network, runner, bench, cli and clustering passed, with clippy -D warnings and cargo doc --workspace
- Independent verifier: PASS; its correction to the ADR's adapter counts is applied
