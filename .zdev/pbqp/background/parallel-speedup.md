# Parallel speedup curves on both tracks (pbqp-067)

**Question.** How do the portfolio, parallel HBFS and deterministic
parallel HBFS scale from 1 to 8 threads on the pairwise and compiler
tracks? Which parallel configuration should S3 promote under D17's rule?
This is the speedup-curve part of the S3 exit criterion in D14.

**Answer, in short.** The curves are recorded, but every segment ran at a
one-minute load between 44 and 273 on a 10-core machine. All figures below
are measured under load. Load from other sessions makes wall-time speedup
a poor measure of parallel scaling. The load-independent facts are clear:
node counts, proved optima, determinism and RSS. D17's rule, applied to
the figures as measured, chooses `pbqp.phbfs_wdeg_edac` for promotion. Its
wall-time margins are smaller than the measured load noise, so a load-free
rerun may revisit the choice; see [What is missing](#what-is-missing).
The portfolio figures here predate shared closed regions, which the
default portfolio has used since pbqp-120 (brief question 16 in
[settled-questions.md](settled-questions.md#question-16-shared-removals-in-a-live-state)
has its measurements).

## Candidates

The sequential baseline is `pbqp.dfs_bab_wdeg_edac`, the default that
pbqp-062 kept (D17, BAB integration). Each parallel id runs at 1, 2, 4 and
8 threads, written `ID@THREADS` in `benchmarks/pbqp_study.py`. That script
records the thread count, the worker list and the deterministic k in each
summary row (`CONFIGURATIONS`).

| Id | Workers at t threads | k |
|---|---|---|
| `pbqp.portfolio` | the first t workers of `exact::Portfolio::default`: `pbqp.dfs_bab_wdeg_edac`; `pbqp.hbfs_wdeg_edac` seeded by `pbqp.rn_early_llvm`; `pbqp.dfs_bab_wdeg_edac_luby` seeded by `pbqp.rn_early_ratio`; unseeded `pbqp.dfs_bab_wdeg_fdac`, `pbqp.dfs_bab_wdeg_edac_rii` and `pbqp.dfs_bab_edac`; `pbqp.dfs_bab_wdeg_edac` with Luby unit 1,000; `pbqp.hbfs_wdeg_edac` with d-way branching | – |
| `pbqp.phbfs_wdeg_edac` | t × `pbqp.hbfs_wdeg_edac` sharing the open list | – |
| `pbqp.dhbfs_wdeg_edac` | t × `pbqp.hbfs_wdeg_edac` in bulk-synchronous rounds | 8 |

The study's tie-break key gives a portfolio the features of its workers,
so it gains Luby restarts from 3 workers and RII from 5. Strategies rank
DFS, HBFS, portfolio, parallel HBFS, deterministic parallel HBFS.

## Provenance

Measured on 22 November 2026, 16:27–17:36 UTC, on the Apple M1 Max with
64 GB and 10 cores (8 performance, 2 efficiency), running macOS 27.0.1 on AC
power. The code is snapshot commit `6de1ddf`: main at `9a48053` plus the
pbqp-067 diff, that is, the study script and the dhbfs manifests. The
snapshot was run from a clean detached worktree, so every record says
`dirty: false`. campion-bench was built in release from it with the default
profile. Every run had a 60-second wall-clock limit and ran in a fresh
process, one at a time. The pairwise track has 43 instances
(`pbqp-gap.toml`, `pbqp-dfs-bab.toml`, `pbqp-mid.toml`). The compiler track
has 30 (`pbqp-compiler.toml`).

**Load.** Under the relaxed rule in Evaluation (2026-11-22), each
configuration was one segment: `pbqp_study.py run` over all four manifests,
4.5–6 minutes. Load never delayed or rejected a segment. The driver
recorded the one-minute load average before and after each segment, plus
the highest reading sampled every 30 s. The baseline ran first. Then the
three families ran back to back at each thread count, so compared
configurations saw similar load. Every reading exceeds the core count, so
every figure is measured under load.

| Segment | UTC | Load before | Load after | Peak during |
|---|---|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 16:27–16:33 | 235 | 73 | 235 |
| `pbqp.portfolio@1` | 16:33–16:38 | 73 | 210 | 232 |
| `pbqp.phbfs_wdeg_edac@1` | 16:38–16:44 | 210 | 109 | 210 |
| `pbqp.dhbfs_wdeg_edac@1` | 16:44–16:50 | 109 | 137 | 194 |
| `pbqp.portfolio@2` | 16:50–16:56 | 137 | 93 | 145 |
| `pbqp.phbfs_wdeg_edac@2` | 16:56–17:02 | 93 | 273 | 331 |
| `pbqp.dhbfs_wdeg_edac@2` | 17:02–17:07 | 273 | 152 | 273 |
| `pbqp.portfolio@4` | 17:07–17:13 | 152 | 98 | 247 |
| `pbqp.phbfs_wdeg_edac@4` | 17:13–17:17 | 98 | 47 | 101 |
| `pbqp.dhbfs_wdeg_edac@4` | 17:17–17:22 | 47 | 44 | 74 |
| `pbqp.portfolio@8` | 17:22–17:27 | 44 | 244 | 244 |
| `pbqp.phbfs_wdeg_edac@8` | 17:27–17:32 | 244 | 251 | 274 |
| `pbqp.dhbfs_wdeg_edac@8` | 17:32–17:36 | 251 | 129 | 251 |

**How large the load noise is.** `pbqp.portfolio@1` runs one worker,
`pbqp.dfs_bab_wdeg_edac`, so it does the same search as the baseline. Its
pairwise node count is identical (357,222), yet its time to optimality is
7% lower (23.20 s against 24.80 s), and on CELAR6-SUB1 it takes 17.65 s
against 18.55 s for the same 171,171 nodes. Deterministic parallel HBFS
searches 358,539 pairwise nodes at every thread count, yet at 1 thread it
takes 44.79 s, 1.8× the baseline's time for 0.4% more nodes. Some of that
gap may be the cost of its rounds, but load cannot be separated from it.

## Curves

Time to optimality is the seconds summed over the instances that all 13
configurations prove: 43 pairwise and 25 compiler instances. Speedups are
ratios of these sums. Every row is measured under load. Load is the
one-minute reading before / after the segment.

### Pairwise track

| Configuration | Threads | Proved | PAR2 (s) | Time to optimality (s) | Speedup over the baseline | Speedup over 1 thread | Nodes | Peak RSS (MB) | Load |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 1 | 43/43 | 0.58 | 24.80 | 1.00 | – | 357,222 | 57 | 235 / 73 |
| `pbqp.portfolio` | 1 | 43/43 | 0.54 | 23.20 | 1.07 | 1.00 | 357,222 | 56 | 73 / 210 |
| `pbqp.portfolio` | 2 | 43/43 | 0.55 | 23.54 | 1.05 | 0.99 | 771,649 | 59 | 137 / 93 |
| `pbqp.portfolio` | 4 | 43/43 | 0.77 | 33.16 | 0.75 | 0.70 | 1,477,534 | 68 | 152 / 98 |
| `pbqp.portfolio` | 8 | 43/43 | 0.52 | 22.35 | 1.11 | 1.04 | 2,357,284 | 121 | 44 / 244 |
| `pbqp.phbfs_wdeg_edac` | 1 | 43/43 | 0.85 | 36.61 | 0.68 | 1.00 | 429,541 | 52 | 210 / 109 |
| `pbqp.phbfs_wdeg_edac` | 2 | 43/43 | 0.68 | 29.37 | 0.84 | 1.25 | 405,741 | 62 | 93 / 273 |
| `pbqp.phbfs_wdeg_edac` | 4 | 43/43 | 0.16 | 6.73 | 3.68 | 5.44 | 380,810 | 86 | 98 / 47 |
| `pbqp.phbfs_wdeg_edac` | 8 | 43/43 | 0.22 | 9.43 | 2.63 | 3.88 | 389,018 | 122 | 244 / 251 |
| `pbqp.dhbfs_wdeg_edac` | 1 | 43/43 | 1.04 | 44.79 | 0.55 | 1.00 | 358,539 | 58 | 109 / 137 |
| `pbqp.dhbfs_wdeg_edac` | 2 | 43/43 | 0.32 | 13.63 | 1.82 | 3.28 | 358,539 | 63 | 273 / 152 |
| `pbqp.dhbfs_wdeg_edac` | 4 | 43/43 | 0.20 | 8.62 | 2.88 | 5.20 | 358,539 | 83 | 47 / 44 |
| `pbqp.dhbfs_wdeg_edac` | 8 | 43/43 | 0.16 | 6.77 | 3.67 | 6.62 | 358,539 | 123 | 251 / 129 |

Most of the pairwise time is CELAR6-SUB1 and the two regalloc-30
instances.

| Configuration | CELAR6-SUB1 | regalloc-30-1 | regalloc-30-2 |
|---|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 18.55 s, 171,171 | 1.51 s, 42,134 | 4.44 s, 137,217 |
| `pbqp.portfolio@1` | 17.65 s, 171,171 | 1.42 s, 42,134 | 3.83 s, 137,217 |
| `pbqp.portfolio@2` | 16.48 s, 323,475 | 1.64 s, 90,048 | 5.28 s, 352,116 |
| `pbqp.portfolio@4` | 26.30 s, 720,069 | 1.44 s, 150,958 | 5.11 s, 595,694 |
| `pbqp.portfolio@8` | 17.32 s, 1,232,469 | 1.75 s, 364,096 | 3.13 s, 737,826 |
| `pbqp.phbfs_wdeg_edac@1` | 29.69 s, 232,675 | 1.99 s, 41,158 | 4.55 s, 149,810 |
| `pbqp.phbfs_wdeg_edac@2` | 19.81 s, 165,242 | 1.75 s, 36,671 | 7.40 s, 198,043 |
| `pbqp.phbfs_wdeg_edac@4` | 4.75 s, 174,704 | 0.47 s, 43,777 | 1.34 s, 155,319 |
| `pbqp.phbfs_wdeg_edac@8` | 6.72 s, 183,541 | 0.56 s, 42,680 | 1.74 s, 155,606 |
| `pbqp.dhbfs_wdeg_edac@1` | 31.28 s, 164,017 | 3.35 s, 41,233 | 9.03 s, 143,878 |
| `pbqp.dhbfs_wdeg_edac@2` | 9.78 s, 164,017 | 0.89 s, 41,233 | 2.56 s, 143,878 |
| `pbqp.dhbfs_wdeg_edac@4` | 6.24 s, 164,017 | 0.57 s, 41,233 | 1.53 s, 143,878 |
| `pbqp.dhbfs_wdeg_edac@8` | 4.93 s, 164,017 | 0.44 s, 41,233 | 1.16 s, 143,878 |

### Compiler track

| Configuration | Threads | Proved | PAR2 (s) | Time to optimality (s) | Speedup over the baseline | Speedup over 1 thread | Nodes | Peak RSS (MB) | Load |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 1 | 25/30 | 20.06 | 1.82 | 1.00 | – | 13,021,741 | 1182 | 235 / 73 |
| `pbqp.portfolio` | 1 | 25/30 | 20.06 | 1.81 | 1.01 | 1.00 | 11,668,087 | 994 | 73 / 210 |
| `pbqp.portfolio` | 2 | 25/30 | 20.17 | 4.98 | 0.37 | 0.36 | 18,014,519 | 1238 | 137 / 93 |
| `pbqp.portfolio` | 4 | 25/30 | 20.07 | 2.13 | 0.86 | 0.85 | 43,217,250 | 1304 | 152 / 98 |
| `pbqp.portfolio` | 8 | 26/30 | 17.57 | 3.86 | 0.47 | 0.47 | 98,912,757 | 1757 | 44 / 244 |
| `pbqp.phbfs_wdeg_edac` | 1 | 25/30 | 20.07 | 1.98 | 0.92 | 1.00 | 7,844,406 | 989 | 210 / 109 |
| `pbqp.phbfs_wdeg_edac` | 2 | 25/30 | 20.06 | 1.89 | 0.97 | 1.05 | 12,048,376 | 1236 | 93 / 273 |
| `pbqp.phbfs_wdeg_edac` | 4 | 26/30 | 16.74 | 1.77 | 1.03 | 1.12 | 16,562,823 | 1518 | 98 / 47 |
| `pbqp.phbfs_wdeg_edac` | 8 | 26/30 | 16.56 | 1.80 | 1.01 | 1.10 | 20,646,189 | 1768 | 244 / 251 |
| `pbqp.dhbfs_wdeg_edac` | 1 | 25/30 | 20.06 | 1.79 | 1.02 | 1.00 | 10,671,779 | 1003 | 109 / 137 |
| `pbqp.dhbfs_wdeg_edac` | 2 | 26/30 | 17.59 | 3.58 | 0.51 | 0.50 | 13,808,550 | 1097 | 273 / 152 |
| `pbqp.dhbfs_wdeg_edac` | 4 | 26/30 | 16.98 | 1.75 | 1.04 | 1.02 | 16,265,800 | 1335 | 47 / 44 |
| `pbqp.dhbfs_wdeg_edac` | 8 | 26/30 | 16.87 | 1.81 | 1.01 | 0.99 | 17,680,972 | 1836 | 251 / 129 |

The 25 instances that every configuration proves take under 2 s in total.
One of them, sqlite3VdbeExec.1, takes 1.7–1.8 s at the root with one node.
So the compiler track has no time-to-optimality curve to speak of. Its
differences are setup costs: the portfolio at 2 threads takes 4.94 s on
that instance and deterministic HBFS at 2 threads 3.55 s. The track
separates the configurations only on
`aarch64…mbedtls…ecjpake.c__ecjpake_zkp_write.0`. No configuration proves
it at 1 thread, nor do the portfolio at 2 and 4 threads and parallel HBFS
at 2. The others prove it within 60 s:

| Configuration | ecjpake_zkp_write |
|---|---:|
| `pbqp.dfs_bab_wdeg_edac` | best 21.00, LB 12, 8,399,245 nodes at 60 s |
| `pbqp.dhbfs_wdeg_edac@2` | 44.18 s, 10,518,371 |
| `pbqp.dhbfs_wdeg_edac@4` | 27.64 s, 10,518,371 |
| `pbqp.dhbfs_wdeg_edac@8` | 24.34 s, 10,518,371 |
| `pbqp.phbfs_wdeg_edac@4` | 20.40 s, 10,171,802 |
| `pbqp.phbfs_wdeg_edac@8` | 14.90 s, 10,404,088 |
| `pbqp.portfolio@8` | 43.33 s, 44,838,152 |

The other four compiler instances stay at the root bound with the same
incumbents under every configuration (`mpi_miller_rabin`,
`convertToWithoutRowidTable`, `sqlite3GenerateConstraintChecks`,
`BZ2_compressBlock.2`; question 15). One exception: `pbqp.portfolio@4` found
1044.47 on sqlite3GenerateConstraintChecks, below its manifest
`best_bound` of 1060.47.

### D17 applied to the figures as measured

Ranked by proved score, then PAR2 score, over all 12 parallel
configurations:

| Rank | Configuration | Proved score | PAR2 score (s) | PAR2 above the best |
|---:|---|---:|---:|---:|
| 1 | `pbqp.phbfs_wdeg_edac@8` | 0.9333 | 8.39 | 0.0% |
| 2 | `pbqp.phbfs_wdeg_edac@4` | 0.9333 | 8.45 | 0.7% |
| 3 | `pbqp.dhbfs_wdeg_edac@8` | 0.9333 | 8.51 | 1.5% |
| 4 | `pbqp.dhbfs_wdeg_edac@4` | 0.9333 | 8.59 | 2.4% |
| 5 | `pbqp.dhbfs_wdeg_edac@2` | 0.9333 | 8.95 | 6.8% |
| 6 | `pbqp.portfolio@8` | 0.9333 | 9.05 | 7.9% |
| 7 | `pbqp.portfolio@1` | 0.9167 | 10.30 | 22.8% |
| 8 | `pbqp.portfolio@2` | 0.9167 | 10.36 | 23.5% |
| 9 | `pbqp.phbfs_wdeg_edac@2` | 0.9167 | 10.37 | 23.7% |
| 10 | `pbqp.portfolio@4` | 0.9167 | 10.42 | 24.2% |
| 11 | `pbqp.phbfs_wdeg_edac@1` | 0.9167 | 10.46 | 24.7% |
| 12 | `pbqp.dhbfs_wdeg_edac@1` | 0.9167 | 10.55 | 25.8% |

The baseline scores 0.9167 and 10.32 s. Taken literally, the rule picks
`pbqp.phbfs_wdeg_edac@8`. It ties with `pbqp.phbfs_wdeg_edac@4` under the
1% margin, has the same features, and has the lower PAR2 score. Per
thread count, the rule picks the portfolio at 1 thread, deterministic HBFS
at 2, and parallel HBFS at 4 and 8.

**Chosen: `pbqp.phbfs_wdeg_edac`.** It leads at both 4 and 8 threads, and
the thread count is a setting of the id, not a separate configuration.
Under the relaxed load rule in Evaluation the figures stand, marked as
measured under load.

The pick is fragile under the load noise. Ranks 1 to 4 differ by
0.7–2.4%. Measured noise on identical work is at least 7%. The proved-score
split rests on one instance proved in 15–44 s against a 60 s limit, by
runs whose load varied from 44 to 274. Per D17 a tie between
`pbqp.phbfs_wdeg_edac@8` and `pbqp.dhbfs_wdeg_edac@8` would go to parallel
HBFS, which has fewer features. But a load-free run could just as well
put deterministic HBFS more than 1% ahead. On the pairwise track it is
already faster at 8 threads (6.77 s against 9.43 s).

## Findings

These hold regardless of load:

1. **Deterministic parallel HBFS is deterministic across thread counts.**
   On all 43 pairwise and 25 compiler instances proved at every thread
   count, runs at 1, 2, 4 and 8 threads agree in status, cost, solution
   record, bound and nodes. The five compiler instances that reach the
   limit are excluded, since the limit is checked between rounds. This
   adds to pbqp-066's identity tests under node limits.
2. **Parallel HBFS adds little search.** Parallel HBFS searches 381–406 k
   pairwise nodes at 2–8 threads, against 430 k for sequential HBFS.
   Deterministic HBFS searches 358,539 at every count, within 0.4% of DFS.
   Their wall-time gains therefore come from throughput, not luck. On
   ecjpake_zkp_write, both need 10.2–10.5 M nodes to prove it. DFS reaches
   8.4 M nodes in 60 s at 1 thread and does not finish.
3. **The portfolio duplicates search.** Its pairwise nodes grow with the
   thread count, from 357 k at 1 thread to 2.36 M at 8. Its time to
   optimality does not improve (23.20 s at 1 thread, 22.35 s at 8). It
   proves ecjpake_zkp_write at 8 threads only after 44.8 M nodes. This
   repeats the lesson of [portfolio-lessons.md](portfolio-lessons.md): a
   portfolio's gain is diversity, and these instances do not reward it.
4. **Memory grows with threads.** On the pairwise track peak RSS goes from
   52–58 MB at 1 thread to about 122 MB at 8, for every family. On the
   compiler track it goes from 1.0–1.2 GB to 1.76–1.84 GB. That track's
   peak comes from its largest instances.
5. **Direction of the curves.** At every load seen, 4 and 8 threads of
   either HBFS mode beat the baseline on the pairwise track by 2.6–3.7×
   and prove one more compiler instance. That direction holds. The size
   of the speedups, and the order of the modes and thread counts at the
   top, do not. Under oversubscription, a process with more threads also
   gets a larger share of a machine it shares with other work. A loaded
   speedup therefore partly measures scheduling, not parallel efficiency.

## What is missing

- **A load-free comparison of the contenders**, to confirm the choice. That means
  `pbqp.phbfs_wdeg_edac` and `pbqp.dhbfs_wdeg_edac` at 4 and 8 threads,
  with `pbqp.dfs_bab_wdeg_edac` as the baseline. They should run back to
  back at a one-minute load at most the core count, from one clean
  snapshot. Only such figures can decide D17's 1% margin, and only they
  give speedups that measure parallel scaling. Repeating each segment once
  would show the run-to-run spread.
- **CPU time in run records**, which Evaluation asks for once records
  carry it. It would separate the work done from the wall time under load.
- Neither blocks the choice above, which is pbqp-068's input. A load-free
  rerun that put deterministic HBFS more than 1% ahead would revisit it.

## Reproducing

The driver, the analysis script, the JSON lines, the summaries and the
load log are in `target/pbqp-067/` of the pbqp-067 worktree, which is not
tracked. The files are `driver.py`, `analyse.py`, `loads-6de1ddf.jsonl`,
`study-6de1ddf/` and `analysis-6de1ddf.md`. `driver.py` runs from a clean
worktree of the snapshot and calls `pbqp_study.py run` once per
configuration. `analyse.py` prints the curves, the per-thread-count rule,
the determinism check and the instance tables. The same study, without the
load log:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-067/study \
  pbqp.dfs_bab_wdeg_edac \
  pbqp.portfolio@1 pbqp.phbfs_wdeg_edac@1 pbqp.dhbfs_wdeg_edac@1 \
  pbqp.portfolio@2 pbqp.phbfs_wdeg_edac@2 pbqp.dhbfs_wdeg_edac@2 \
  pbqp.portfolio@4 pbqp.phbfs_wdeg_edac@4 pbqp.dhbfs_wdeg_edac@4 \
  pbqp.portfolio@8 pbqp.phbfs_wdeg_edac@8 pbqp.dhbfs_wdeg_edac@8
just pbqp-study summarize target/pbqp-067/study pbqp.dfs_bab_wdeg_edac \
  pbqp.portfolio@1 pbqp.phbfs_wdeg_edac@1 pbqp.dhbfs_wdeg_edac@1 \
  pbqp.portfolio@2 pbqp.phbfs_wdeg_edac@2 pbqp.dhbfs_wdeg_edac@2 \
  pbqp.portfolio@4 pbqp.phbfs_wdeg_edac@4 pbqp.dhbfs_wdeg_edac@4 \
  pbqp.portfolio@8 pbqp.phbfs_wdeg_edac@8 pbqp.dhbfs_wdeg_edac@8
```
