+++
schema_version = 1
id = "pbqp-065"
key = "parallel-hbfs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-063"]
+++
# Run HBFS in parallel with the open list as the work pool

## Outcome

HBFS can run as a master and workers, where workers take open nodes from the shared open list, run node-bounded DFS probes and return their open nodes, as benchmark configuration `pbqp.phbfs_wdeg_edac`, with termination detection tested under adversarial interleavings.

## Context

D12 in `brief.md` makes parallel HBFS the third S3 step, following Beldjilali et al. (CP 2022): the master owns the open list and sends the best node with the incumbent, and each worker rebuilds the node by replaying its path, probes with its own Z and returns its open nodes ([search-and-state.md](../background/search-and-state.md) §4). Optimality and infeasibility are conclusions from coverage; detecting termination in the pool is a proof step, and its tests use adversarial interleavings, for example with `loom` ([portfolio-lessons.md](../background/portfolio-lessons.md) §1, the in-flight steal defect). Build on the open-node record, path store and HBFS of the hbfs task and the thread input and incumbent sharing of the portfolio task. Read the [parallel slice](../slices/parallel.md). While work is leased, the global lower bound must cover every region not yet closed: the least of the incumbent's cost and, for each queued, leased or returning region, its bound capped by the cutoff under which it was derived (state-restoration.md §5.5). A leased region counts at its lease bound until its worker's results are merged, and the open nodes it returns enter the list before the lease is released. Sequential DFS combines its open bound, the incumbent and abandoned regions the same way in `frontier_bound` (`crates/campion-pbqp/src/search/dfs.rs`).

## Boundaries

- Proof mode refuses it.
- Workers own their search state; nothing but open nodes, bounds and the incumbent crosses threads.

## Done when

- [ ] `pbqp.phbfs_wdeg_edac` runs HBFS on the thread count given, and its documentation states how work is handed out and how termination is detected and how the global lower bound covers queued, leased and returning regions.
- [ ] Concurrency tests under adversarial interleavings cover a node in flight between master and worker when every other worker is idle, and a schedule where the least-bound region is leased while a bound callback fires and the solve is stopped: neither the callback nor the stopped result reports a bound above that region's capped bound or the incumbent.
- [ ] The exact-search oracle checks run it with 1, 2 and 4 threads, and a stress test with many short runs finds no wrong optimum or infeasibility.
- [ ] Manifests run it at 1, 2, 4 and 8 threads on the gap and compiler manifests, with proven optima agreeing with toulbar2.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
