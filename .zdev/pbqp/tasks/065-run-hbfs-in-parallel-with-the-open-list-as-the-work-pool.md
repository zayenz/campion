+++
schema_version = 1
id = "pbqp-065"
key = "parallel-hbfs"
area = "pbqp"
status = "done"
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

- [x] `pbqp.phbfs_wdeg_edac` runs HBFS on the thread count given, and its documentation states how work is handed out and how termination is detected and how the global lower bound covers queued, leased and returning regions.
- [x] Concurrency tests under adversarial interleavings cover a node in flight between master and worker when every other worker is idle, and a schedule where the least-bound region is leased while a bound callback fires and the solve is stopped: neither the callback nor the stopped result reports a bound above that region's capped bound or the incumbent.
- [x] The exact-search oracle checks run it with 1, 2 and 4 threads, and a stress test with many short runs finds no wrong optimum or infeasibility.
- [x] Manifests run it at 1, 2, 4 and 8 threads on the gap and compiler manifests, with proven optima agreeing with toulbar2.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Parallel HBFS runs as Strategy::ParallelHbfs under the benchmark configuration pbqp.phbfs_wdeg_edac, which takes a required threads option. The calling thread is a master that does not probe. It owns a PBQP-free Pool (search/pool.rs) holding the open list, the outstanding leases and the bound bookkeeping, and runs the observer. It spawns one scoped worker per thread, so a run uses threads + 1 OS threads. Each worker owns a Dfs with its own state, ordering and backtrack limit Z, which starts at 1 and adapts by toulbar2's rule. A worker rebuilds a leased node by replaying its path from the root checkpoint, dives with at most Z backtracks, and returns a probe with its open nodes, the bound of anything it abandoned and its cutoff. A lease stays outstanding until its probe is merged, and the returned open nodes enter the list in the same merge that releases the lease, so the in-flight steal defect cannot occur. The solve is a proof only when nothing is queued after pruning, no lease is out, the root was explored, nothing was abandoned and no worker panicked. The global lower bound is min(incumbent, least cutoff recorded, least queued bound, least leased bound, abandoned bound), reported only when it rises. The adversarial-interleaving tests are scripted schedules that drive the production Pool and Master step methods; loom was not added, because all coordination runs on the master thread and workers share only the incumbent and Control's atomics. Both Done-when schedules are explicit tests, alongside a pool-model proptest, oracle checks at 1, 2 and 4 threads, a 480-run stress test and a 1-thread equivalence test against sequential HBFS. Deviations: every worker propagates its root under one cutoff read before spawning, and the first dispatch always leases the root (the proptests found a race at a node limit of 1). Workers each count their own root, so node counts include threads - 1 extra roots, and a summed node limit can overshoot by up to threads - 1. phbfs is refused as a portfolio worker (PortfolioError::ParallelWorker), because sharing threads between long-lived workers is D12's later design. Proof mode refuses it even at 1 thread (ProofError::ParallelSearch). Open question 16 stays open. Results at 60 s (PAR2 counts an unproved instance as 120 s): gap 7/8 at every thread count, PAR2 16.6/16.3/15.6/15.6 at 1/2/4/8 threads (sequential HBFS 7/8 at 15.05). Compiler 24/30 at 1 thread (25 in the cross-check's re-run) and 25/30 at 2, 4 and 8, PAR2 24.1/21.2/21.6/21.0 (HBFS 25/30 at 20.11). At 1 thread phbfs searches about 10% fewer nodes per second than HBFS, because each probe costs a master round trip. The runs went at load 376-929, so thread scaling cannot be read from them; speedup measurement belongs to pbqp-067.

Validation:

- cargo fmt check, just check (2587 Rust tests, 523 Python tests, 6/6 CTest), clippy for campion-pbqp across feature sets, and git diff --check passed. just bench ran on the 8 phbfs manifests one at a time with 0 contradictions. just crosscheck-toulbar2 found 0 MISMATCH on all 8; the only UNPROVEN lines are time-limited instances (gap CELAR6-SUB1 at 1 and 2 threads; the same 5 compiler instances as pbqp-059 and pbqp-063). Proofs: 151 of 156 files are byte-identical against 79ec649, and the 5 that differ are all time-limited runs. The change was validated on 79ec649 and carried onto 9d614f1 (pbqp-108 plus peer commits) without conflicts. The independent Codex verifier passed on the first round on 9d614f1: it reran the campion-pbqp release tests, the campion-bench tests, clippy (workspace and no-default-features), fmt and diff check, traced termination, lease merging, bound caps and shutdown, and confirmed the proofs, manifests and benchmark artifacts.
