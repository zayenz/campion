+++
schema_version = 1
id = "pbqp-031"
key = "rii-in-search"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "exact"
blocked_by = ["pbqp-027"]
+++
# Measure RII during search

## Outcome

A separate solver id runs the exact solver with RII during search, and its effect on nodes and time is measured.

## Context

Open question 13 in `.zdev/pbqp/brief.md` asks whether on-the-fly RII pays for its matrix creation and trail cost. RII is an optional rule of the engine's elimination class (propagation-engine task), and its matrices live in the per-worker arena released on undo (D4). ADR 0009 compares solvers through one manifest per id, so add a bench id such as `pbqp.dfs_bab_rii` rather than a flag, with one manifest each mirroring the exact-harness manifests for the register-allocation-like and grid generators.

## Boundaries

- Keep RII off in `pbqp.dfs_bab`; changing the default is a later decision.
- Do not register the new id in `algorithms.toml`.

## Done when

- [ ] The RII variant matches brute force on generated instances.
- [ ] The task result reports nodes and time of `pbqp.dfs_bab` and the RII variant on the register-allocation-like and grid manifests, and answers open question 13 for these instances.

## Validation

- Run `just check`.
- Run the exact-solver manifests for both ids.
