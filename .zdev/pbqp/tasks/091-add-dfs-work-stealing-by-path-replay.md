+++
schema_version = 1
id = "pbqp-091"
key = "work-stealing"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-065", "pbqp-090"]
+++
# Add DFS work stealing by path replay

## Outcome

Parallel DFS can split work by stealing open alternatives, which the thief rebuilds by replaying the decision path, as benchmark configuration `pbqp.dfs_steal_wdeg_edac`, measured against parallel HBFS on proofs.

## Context

D12 in `brief.md` delays DFS work stealing to S7 and says it reuses the path store and open-node record of HBFS. [search-and-state.md](../background/search-and-state.md) §4 describes Gecode's steal depth and confidence-based stealing, and [portfolio-lessons.md](../background/portfolio-lessons.md) §1 the in-flight-steal termination defect and that splitting wins proofs. It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Proof mode refuses it.
- Termination detection is tested under adversarial interleavings, as in parallel HBFS.

## Done when

- [ ] `pbqp.dfs_steal_wdeg_edac` runs on the given thread count, and concurrency tests cover a steal in flight when every other worker is idle.
- [ ] The exact-search oracle checks run it with 1, 2 and 4 threads, and the task result compares speedup with parallel HBFS on both tracks.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
