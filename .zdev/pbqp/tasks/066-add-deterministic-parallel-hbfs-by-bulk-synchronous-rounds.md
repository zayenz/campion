+++
schema_version = 1
id = "pbqp-066"
key = "deterministic-hbfs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-065"]
+++
# Add deterministic parallel HBFS by bulk-synchronous rounds

## Outcome

A deterministic parallel mode runs HBFS in rounds, sending the k best open nodes to workers for node-limited probes and merging open nodes and incumbents at a barrier in task order, so results and statistics are identical on every run and every thread count for a given k.

## Context

D12 and open question 14 in `brief.md` settle deterministic mode as bulk-synchronous HBFS rounds ([search-and-state.md](../background/search-and-state.md) §4, option 2). D18 requires work measured in nodes, the UB a task sees fixed when it starts, random choices seeded per task, and incumbent ties broken by (cost, lexicographic assignment). Because k, not the thread count, fixes the split, thread count only changes scheduling. [propagation-and-bounds.md](../background/propagation-and-bounds.md) §5 explains why UB updates must be reproducible for replay to give the same bounds. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Proof mode refuses it.
- No wall-clock input affects any decision in this mode; a time limit is checked only at round barriers.

## Done when

- [ ] A deterministic option of parallel HBFS, with k as a parameter, is selectable as `pbqp.dhbfs_wdeg_edac`.
- [ ] Tests show identical status, cost, assignment, lower bound and statistics across repeated runs and across 1, 2, 4 and 8 threads for the same k and node limit.
- [ ] The exact-search oracle checks cover the mode, and manifests run it on the gap and compiler manifests with proven optima agreeing with toulbar2.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
