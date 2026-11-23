# PBQP fusion moves

Maturity: preview. The module is `campion_pbqp::fusion`, reached through the
facade as `campion::pbqp::fusion`, and its id in run records is
`pbqp.fusion`. It is the standalone heuristic that the S4 primal study chose
for promotion.

## What it does

Fusion (Lempitsky, Rother, Roth and Blake, *Fusion moves for Markov random
field optimization*, 2010) is large neighbourhood search over a pool of
solutions. A fusion of two solutions a and b fixes every node where they
agree and restricts every other node to its options in a and b, through
assumptions. It then runs the exact repair of LNS,
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) with the better input
as its warm start, under a cap of 1,000 search nodes. The restricted
instance is searched directly, so no QPBO step is needed, and a fusion never
returns a solution worse than the better of its inputs.

- **Pool.** At most 8 distinct solutions of finite cost, ordered by cost and
  then by assignment. Its first solution is the incumbent.
- **Sources.** The pool starts from the [RN heuristic](pbqp-rn-heuristic.md)
  `pbqp.rn_llvm`, descent and tabu search (10,000 moves each, seeded by the
  seed) and beam RN of width 4. When every pair has been fused, a refill
  runs descent or tabu search, alternately, from a random start.
- **Pairs.** Each pair is fused at most once, drawn uniformly from the pairs
  not yet fused by a generator that the seed seeds.
- **Stopping.** It stops at the time or node limit, when a source proves its
  solution optimal or RN proves the graph infeasible, and after 32 refills in
  a row that leave the incumbent unimproved.

Fusion proves nothing. Its result is `Feasible` with the incumbent and no
lower bound, or `Unknown` without a solution, never `Optimal` or
`Infeasible`. The statistics count the search nodes of the fusions and the
moves of local search, but not the steps of RN and beam RN. Every part
counts its work in nodes or moves, so the same graph, seed and node limit
give the same result on every run; a time limit stops it at a point that
depends on the machine. `proof::solve_fusion` writes a VeriPB proof of the
solutions it finds, from Rust only.

## When to use it

Use it when a good solution is needed quickly and no proof is: it found the
best-known solution on 41 of 42 pairwise instances and on all 30 compiler
instances within 60 seconds, against 12 and 29 for RN alone. It usually
stops well before the limit by its refill rule. LNS (`pbqp.lns`, still
experimental) is its closest rival and reached the best-known solution on
every instance. Use [`pbqp.dfs_bab_wdeg_edac_ls`](pbqp-dfs-bab-wdeg-edac-ls.md)
when the optimum or a lower bound is needed.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm fusion --seed 0 \
  crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Feasible
cost: 1.750000
assignment: 1 1
```

`--seed` is 0 when left out, and only fusion takes it. `--time-limit` stops
the search early. Fusion writes no proof from the command line.

## Bindings

Python runs it with `campion.pbqp.solve(graph, config="fusion", seed=0,
time_limit=None, node_limit=None)`. It takes no assumptions, warm start,
callbacks or proof.

C++ runs it with `pbqp::solve_fusion(graph, seed, time_limit, node_limit)`,
where either limit may be `std::nullopt`, or with `pbqp::solve(graph,
Config::Fusion, time_limit)`, which uses seed 0 and no node limit.

## Measured results

Measured in the S4 primal study (pbqp-077) on an Apple M1 Max with 10
cores, from a detached worktree at campion commit `6bc2f24`, built with the
default release profile. Each run had a 60-second limit and seed 0, and
every record was clean. The pairwise track is
`benchmarks/pbqp-{gap,dfs-bab,mid}.toml`, whose 42 feasible instances have
a reference value, and the compiler track is `benchmarks/pbqp-compiler.toml`
with 30 instances. The primal integral is in seconds, averaged over each
track's instances; a run that never reaches the reference counts as 120
seconds for its time to it.

**Every run was measured under load**: one-minute load averages of 11–184 on
the 10 cores. Seconds are inflated and noisy, and the margins below are
within that noise.

| Track | Configuration | Primal integral | Time to best-known (s) | Best-known reached |
|---|---|---:|---:|---:|
| pairwise (42) | `pbqp.fusion` | 0.0070 | 2.88 | 41/42 |
| pairwise (42) | `pbqp.lns` | 0.0066 | 0.095 | 42/42 |
| pairwise (42) | `pbqp.ls_descent` | 0.0295 | 3.14 | 41/42 |
| pairwise (42) | `pbqp.ls_tabu` | 1.5108 | 14.40 | 37/42 |
| pairwise (42) | `pbqp.rn_beam` | 3.9259 | 54.29 | 23/42 |
| pairwise (42) | `pbqp.rn_llvm` | 12.1442 | 85.71 | 12/42 |
| compiler (30) | `pbqp.fusion` | 0.1062 | 0.56 | 30/30 |
| compiler (30) | `pbqp.lns` | 0.2572 | 0.29 | 30/30 |
| compiler (30) | `pbqp.ls_descent` | 0.1017 | 0.41 | 30/30 |
| compiler (30) | `pbqp.ls_tabu` | 0.1677 | 4.09 | 29/30 |
| compiler (30) | `pbqp.rn_beam` | 7.1198 | 28.02 | 23/30 |
| compiler (30) | `pbqp.rn_llvm` | 0.3399 | 4.25 | 29/30 |

The study ranks standalone heuristics by their primal score, the primal
integral averaged over the two tracks, then by time to best-known. Fusion
ranks first with 0.0566, ahead of descent with 0.0656 and LNS with 0.1319.
Against RN it improves both figures on both tracks.

**The choice rests on margins that load could flip.** Fusion's lead over
LNS comes from the compiler integral alone, and most of that gap is the
arrival time of the same RN solution on `sqlite3VdbeExec.1` and
`sqlite3GenerateConstraintChecks`, measured while the load rose from 39 to
184 during the LNS run. LNS leads on every count that does not depend on
load: it reaches the reference on all 72 instances, while fusion's refill
rule stops it on `cap131` at 7948427, 0.18% above the optimum. In an earlier
run with a compiler load of about 10 (pbqp-098, commit `5819803`), LNS was
ahead on the compiler integral, 0.0916 against 0.0997. A load-free rerun of
the compiler segments of fusion and LNS may therefore choose LNS instead.

On `sqlite3GenerateConstraintChecks` fusion ends at 1009.076000, below the
manifest's best bound of 1060.469030, where RN alone stays.

To reproduce, run the heuristics over both tracks and summarise them:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study \
  pbqp.rn_llvm pbqp.rn_beam pbqp.ls_descent pbqp.ls_tabu pbqp.lns pbqp.fusion
just pbqp-study summarize target/pbqp-study \
  pbqp.rn_llvm pbqp.rn_beam pbqp.ls_descent pbqp.ls_tabu pbqp.lns pbqp.fusion
```

`pbqp-study run` runs one solver over all tracks before the next; the
figures above came from a driver that ran the solvers back to back on each
track manifest. The output is evidence, so it is not committed.
