# PBQP parallel hybrid best-first search with dom/wdeg and EDAC

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.phbfs_wdeg_edac`, the configuration `exact::Config::PHBFS_WDEG_EDAC` run
with `Inputs::threads` set to the thread count, which run records keep as
`threads`. It is not a default algorithm; the [page of the LAP clique
bound](pbqp-dfs-bab-wdeg-edac-lap.md) lists those, which are sequential.

## What it does

It searches with the propagation and ordering of
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md), dom/wdeg with
last-conflict and EDAC with a budget of 10,000 repairs, by hybrid best-first
search (Allouche et al. 2015) on several worker threads that share one list
of open nodes (`exact::Strategy::ParallelHbfs`; Beldjilali et al. 2022).

- **Master and workers.** A master on the calling thread owns the open list
  and never searches. It leases the open node of least bound to each idle
  worker. The worker rebuilds the node by replaying its path of decisions
  from its own root, dives below it with at most Z backtracks, and sends back
  the branches still open and the incumbent cost it ended under. Each worker
  adapts its own Z and keeps its own dom/wdeg weights. The workers share
  only the incumbent and the limits.
- **Bounds and termination.** A lease is outstanding until the master
  merges what its worker sent back, and the merge queues the returned
  branches in the same step, so every region is closed once nothing is
  queued and no lease is out. The global lower bound is the least of the
  incumbent cost and the bounds of the queued, leased and returned regions,
  and the master reports it when it rises. On a limit or a stop request it
  leases nothing more and waits for every outstanding lease, whose stack
  comes back as open branches, so the final bound covers it.
- **Threads.** The solve uses `threads + 1` OS threads; the master mostly
  sleeps. Every worker propagates the root once, and each root counts as a
  search node. A node limit holds for all the workers together and may
  overshoot by at most `threads − 1` nodes.
- **Determinism.** With one thread the search repeats sequential HBFS node
  for node. Above one thread, the order in which messages arrive varies from
  run to run, and so do the search nodes, the solutions found and the
  reported bounds. A proved optimum's cost and a proof of infeasibility do
  not vary.
- **Proofs.** Proof mode logs a sequential search, so it refuses this
  configuration, even on one thread, and a portfolio refuses it as a worker.

The seed, the warm start, assumptions, the reductions R0, RE and RI and
certificates for `i64` results are as in `pbqp.dfs_bab_wdeg_edac`.
[Hybrid best-first search](pbqp-exact-techniques.md#hybrid-best-first-search)
describes sequential HBFS, and the rustdoc of `exact::Strategy::ParallelHbfs`
states the master's rules.

## When to use it

Use it in place of `pbqp.dfs_bab_wdeg_edac` when several cores are free and
the search has work to do. On four or eight threads it proved the benchmark
instances faster than that configuration and proved one compiler instance that
it leaves open. On one or two threads it was slower, and on instances that RN
and the root bound settle at once, as most compiler instances are, the threads
only add setup cost. It has not been measured against
[`pbqp.dfs_bab_wdeg_edac_lap`](pbqp-dfs-bab-wdeg-edac-lap.md), which proves
all 30 compiler instances. Use a sequential configuration when results must
repeat run for run, or when a proof is needed. Deterministic parallel HBFS,
`pbqp.dhbfs_wdeg_edac`, repeats its results at every thread count but is still
experimental.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm phbfs-wdeg-edac --threads 4 \
  crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

`--threads` is required with this algorithm and refused with every other.
It takes `--time-limit`, and refuses `--opb` and `--proof`.

## Bindings

Python runs it with `campion.pbqp.solve(graph, config="phbfs_wdeg_edac",
threads=4, ...)`. `threads` is required and must be positive, and only this
config takes it. It takes the same `time_limit`, `assumptions`,
`warm_start`, `on_solution` and `on_bound` as the other exact configs, and
refuses `proof`. The solve releases the GIL, and the callbacks run on the
calling thread, one at a time, while the workers search on theirs.

C++ runs it with `pbqp::solve_exact(graph, pbqp::ParallelHbfs{.threads = 4},
time_limit, assumptions, warm_start, on_solution, on_bound)`. Zero threads
give `SolveError::InvalidThreads`. The closures run on the calling thread,
since Diplomat closures cannot cross threads, and an exception that leaves
one aborts the program. No `solve_exact_with_proof` overload takes a
`ParallelHbfs`, and `pbqp::solve` with a `Config` does not offer it, since it
needs a thread count.

Both report the lower bound in the result, but not the certificate.

## Measured results

Measured on 22 November 2026 on an Apple M1 Max with 64 GB and 10 cores
(8 performance, 2 efficiency) running macOS 27.0.1. The code was snapshot
commit `6de1ddf` (campion `9a48053` plus benchmark driver and manifests),
run from a clean detached worktree, so every record was clean, and built
with the default release profile. Each run had a 60-second limit, in a fresh
process, one run at a time. The pairwise track is
`benchmarks/pbqp-{gap,dfs-bab,mid}.toml`, 43 instances, and the compiler
track `benchmarks/pbqp-compiler.toml`, 30 instances. PAR2 is the mean of
each run's seconds when it proved its result and 120 s otherwise. Time to
optimality sums the seconds over the instances that every configuration in
the comparison proved: 43 pairwise and 25 compiler instances.

**Every run was measured under load**: one-minute load averages of 44–273 on
the 10 cores. Under that load, the same search took 7% less time in one
segment than in another, so wall-time margins below 7% are noise, and
speedups partly measure how the scheduler shares an oversubscribed machine.

| Configuration | Threads | Pairwise proved | Pairwise PAR2 (s) | Pairwise time to optimality (s) | Pairwise nodes | Compiler proved | Compiler PAR2 (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 1 | 43/43 | 0.58 | 24.80 | 357,222 | 25/30 | 20.06 |
| `pbqp.phbfs_wdeg_edac` | 1 | 43/43 | 0.85 | 36.61 | 429,541 | 25/30 | 20.07 |
| `pbqp.phbfs_wdeg_edac` | 2 | 43/43 | 0.68 | 29.37 | 405,741 | 25/30 | 20.06 |
| `pbqp.phbfs_wdeg_edac` | 4 | 43/43 | 0.16 | 6.73 | 380,810 | 26/30 | 16.74 |
| `pbqp.phbfs_wdeg_edac` | 8 | 43/43 | 0.22 | 9.43 | 389,018 | 26/30 | 16.56 |

On four and eight threads it proves `ecjpake_zkp_write` from the compiler
track in 20.40 s and 14.90 s, which the default leaves at a lower bound of
12 against a best solution of 21 after 8.4 M nodes in 60 s. It needs about
10.2–10.4 M nodes there, so the gain comes from throughput: the parallel
search adds few nodes, 381–406 k on the pairwise track at 2–8 threads
against 430 k for sequential HBFS. Peak memory grows with the threads, from
52 MB to 122 MB on the pairwise track and from 1.0 GB to 1.8 GB on the
compiler track, where the largest instances set it.

Ranking by instances proved and then mean PAR2 across both tracks — with a
margin under 1% treated as a tie in favour of fewer features — the parallel
configurations rank:

| Configuration | Proved score | PAR2 score (s) | Above the best |
|---|---:|---:|---:|
| `pbqp.phbfs_wdeg_edac@8` | 0.9333 | 8.39 | 0.0% |
| `pbqp.phbfs_wdeg_edac@4` | 0.9333 | 8.45 | 0.7% |
| `pbqp.dhbfs_wdeg_edac@8` | 0.9333 | 8.51 | 1.5% |
| `pbqp.dhbfs_wdeg_edac@4` | 0.9333 | 8.59 | 2.4% |
| `pbqp.portfolio@8` | 0.9333 | 9.05 | 7.9% |

`pbqp.dfs_bab_wdeg_edac`, the sequential default of that time, scores 0.9167
and 10.32 s. Parallel HBFS ranks first at eight threads and ties at four, and
the thread count is a setting of the id, so `pbqp.phbfs_wdeg_edac` is the
promoted parallel configuration.

**The choice rests on margins that load could flip.** Deterministic HBFS is
1.5% and 2.4% behind, within the noise, and faster on the pairwise track at
eight threads (6.77 s against 9.43 s); a tie would also go to parallel HBFS,
which has fewer features. A load-free rerun of both HBFS modes at four and
eight threads could revisit the choice. The portfolio is out on evidence
that load does not change: it multiplies nodes, 2.36 M pairwise at eight
threads against 357 k, without lowering time to optimality. Its figures
predate shared closed regions for the default portfolio; parallel HBFS
neither publishes nor adopts those regions, so its own figures stand.

To reproduce, build `campion-bench` in release and run the study at each
thread count:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study pbqp.dfs_bab_wdeg_edac \
  pbqp.phbfs_wdeg_edac@1 pbqp.phbfs_wdeg_edac@2 pbqp.phbfs_wdeg_edac@4 pbqp.phbfs_wdeg_edac@8
just pbqp-study summarize target/pbqp-study pbqp.dfs_bab_wdeg_edac \
  pbqp.phbfs_wdeg_edac@1 pbqp.phbfs_wdeg_edac@2 pbqp.phbfs_wdeg_edac@4 pbqp.phbfs_wdeg_edac@8
```

The manifests `benchmarks/pbqp-{gap,compiler}-threads-{1,2,4,8}.toml` run the
same thread counts with `just bench`, and `just crosscheck-toulbar2` checks
their optima. The output is evidence, so it is not committed.
