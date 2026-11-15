+++
schema_version = 1
id = "structure-012"
key = "registry-on-landing"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Register every runnable solver in algorithms.toml when it lands

## Outcome

`algorithms.toml` has an entry for every solver id the runner adapters expose, experimental until promoted, and a test fails when one is missing in either direction.

## Context

The user settled this rule on 2026-11-14: an algorithm gets its registry entry, at experimental, in the task that makes it runnable; a promotion task changes the level to preview; `experimental::` placement behind the `experimental` feature is reserved for speculative work and is no longer required of ordinary new algorithms. Today 17 runnable ids have no entry: `clique.{max_clique,max_independent_set,min_vertex_cover}`, `flow.{ssp,network_simplex,chinese_postman}`, `graph.{chordal,degeneracy,dsatur,k_truss,min_degree,min_fill,triangles}`, `project.{cpm,stn}` and `stable.{gale_shapley,roommates}`. The test in `crates/campion/tests/registry.rs` only checks that each entry's module exists. The new test needs the adapters' ids: `campion-bench`'s dispatch is a `match` in a binary and has no clique arm, so list the ids from the family crates, for example a public id list beside each family's adapters. The old practice is also written in `.zdev/path-search/brief.md` and in about 30 open task files ("the promotion task adds the registry entry"); those tasks are not edited, which is why `AGENTS.md` and the failure message must carry the rule. The PBQP runner also exposes benchmark configuration ids that are not algorithms (`crates/campion-pbqp/src/runner.rs`); keep those in one explicit list the test reads. ADR 0006, "Maturity" in `docs/architecture.md`, the Maturity paragraph of `.zdev/graph/brief.md` and D14's Maturity paragraph in `.zdev/pbqp/brief.md` state the old practice. `campion-flow` and `campion-stable-matching` declare `proof` and `experimental` features that gate no code. If a promotion task has landed first, its ids already have preview entries; leave them. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Promote nothing: no entry moves to preview here.
- Move no code into or out of an `experimental` module.

## Done when

- [x] ADR 0006 and the architecture's Maturity section state the rule above, and the graph, path-search and PBQP briefs agree with it.
- [x] Each of the 17 ids has an entry at experimental, or at preview where a promotion task already put it.
- [x] A test fails when a solver id that a family's runner adapter exposes has no entry and is not in the PBQP configuration list, and when an entry names no adapter id or module; its failure message states the rule.
- [x] `campion-flow` and `campion-stable-matching` no longer declare features that gate no code.
- [x] `AGENTS.md` states the rule in one sentence and says it overrides older task or brief text that leaves the entry to a promotion task.

## Validation

- Run `just rust`.
- Run `zdev check --format json`.

## Result

Every runnable solver now has its algorithms.toml entry at experimental when it lands, and promotion only raises it to preview. The registry test checks both directions against each family's SOLVER_IDS. ADR 0006, the architecture, AGENTS.md and the graph, path-search and PBQP briefs state the rule. Flow and stable matching drop features that gated no code.

Validation:

- just rust passed; zdev check ok; git diff --check clean; independent verifier pass
