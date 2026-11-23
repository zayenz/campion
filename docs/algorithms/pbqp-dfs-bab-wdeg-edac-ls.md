# PBQP branch and bound with dom/wdeg, EDAC and a local-search seed

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.dfs_bab_wdeg_edac_ls`, the configuration
`exact::Config::DFS_BAB_WDEG_EDAC_LS`. It is the exact configuration that the
S4 primal study chose for promotion. The default algorithm of
`campion pbqp solve` and of Python's `campion.pbqp.solve` stays
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md).

## What it does

It is [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) with a better
starting upper bound, as toulbar2 runs INCOP's IDWalk before branch and bound
with its `-i` option. Before the search starts, descent improves the
solution of the RN seed `pbqp.rn_llvm` within 10,000 moves
(`exact::LocalSearchSeed`), and each improving solution that satisfies the
assumptions goes to the incumbent, so the search prunes against the best of
them from the root on.

- The descent starts from RN's assignment, even when its cost is infinite,
  or from a random assignment of finite unary costs if RN wipes out. It does
  not run when RN solves the graph or proves it infeasible, nor with a warm
  start, which replaces both.
- It makes at most 10,000 moves and stops early at a limit. Moves are not
  search nodes, so the node limit does not count them. Its random draws come
  from a generator seeded with 0, so the configuration stays deterministic
  without a time limit.
- In proof mode each solution it offers is logged, as RN's is, so proofs
  check as for `pbqp.dfs_bab_wdeg_edac`.

Everything else is as in `pbqp.dfs_bab_wdeg_edac`: dom/wdeg with
last-conflict, EDAC with a budget of 10,000 repairs, binary branching, the
reductions R0, RE and RI, certificates for `i64` results, assumptions,
observers and proofs.

## When to use it

Use it in place of the default when the search has work to do: on the
pairwise instances that need more than a few nodes, the better first bound
saves nodes, and it finds good solutions sooner. On instances that RN and
the root bound settle at once, as most compiler instances are, the descent
is pure cost, about 0.6 s on `sqlite3VdbeExec.1`. Use
[fusion](pbqp-fusion.md) when a good solution is enough.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm dfs-bab-wdeg-edac-ls \
  crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

It takes `--time-limit`, and `--opb` with `--proof` to write a proof. The
command line always uses 10,000 moves.

## Bindings

Python runs it with `campion.pbqp.solve(graph,
config="dfs_bab_wdeg_edac_ls", ...)`. It takes the same `time_limit`,
`assumptions`, `warm_start`, `on_solution`, `on_bound` and `proof` as the
other exact configs, and `local_search_moves`, a positive number of moves
that replaces the 10,000.

C++ runs it with `pbqp::solve(graph, Config::DfsBabWdegEdacLs, time_limit)`,
or with `pbqp::solve_exact(graph, ExactConfig::DfsBabWdegEdacLs, time_limit,
assumptions, warm_start, on_solution, on_bound)`. Passing
`pbqp::LocalSearchSeed{.moves = n}` in place of the `ExactConfig`, to
`solve_exact` or `solve_exact_with_proof`, runs it with n moves; zero moves
give `SolveError::InvalidMoves`.

The descent stays the local search in both, since descent and tabu search
on their own are still experimental.

## Measured results

Measured in the S4 primal study (pbqp-077) on an Apple M1 Max with 10
cores, from a detached worktree at campion commit `6bc2f24`, built with the
default release profile. Each run had a 60-second limit, and every record
was clean. The pairwise track is `benchmarks/pbqp-{gap,dfs-bab,mid}.toml`,
43 instances, 42 of them with a reference value, and the compiler track is
`benchmarks/pbqp-compiler.toml`, 30 instances. PAR2 is the mean of each
run's seconds when it proved its result and 120 s otherwise. The primal
integral is in seconds, averaged over the instances with a reference.

**Every run was measured under load**: one-minute load averages of 11–184 on
the 10 cores. Seconds are inflated and noisy, and the margins below are
within that noise.

| Configuration | Proved, pairwise and compiler | PAR2, pairwise and compiler (s) | PAR2 score (s) | Above the best |
|---|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac_ls` | 43/43, 25/30 | 0.45, 20.11 | 10.28 | 0.0% |
| `pbqp.portfolio_primal@4` | 43/43, 25/30 | 0.63, 20.16 | 10.40 | 1.1% |
| `pbqp.dfs_bab_wdeg_edac` | 43/43, 25/30 | 0.74, 20.16 | 10.45 | 1.6% |
| `pbqp.portfolio@4` | 43/43, 25/30 | 0.60, 20.46 | 10.53 | 2.4% |

| Track | Configuration | Primal integral | Time to best-known (s) |
|---|---|---:|---:|
| pairwise (42) | `pbqp.dfs_bab_wdeg_edac_ls` | 0.0028 | 0.076 |
| pairwise (42) | `pbqp.dfs_bab_wdeg_edac` | 0.0040 | 0.025 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac_ls` | 0.1057 | 0.11 |
| compiler (30) | `pbqp.dfs_bab_wdeg_edac` | 0.3202 | 0.34 |

By the brief's rule, instances proved and then PAR2 averaged over the
tracks, with a margin under 1% counted as a tie that goes to the
configuration with fewer features, it ranks first. The primal portfolio,
on four threads, is 1.1% behind and the default 1.6%.

**The choice rests on margins that load could flip.** Both margins are
past the 1% tie margin but within the 7% noise measured on identical work
under load in pbqp-067. Had load pushed the default within 1%, the tie
would have gone to the default, which has fewer features. The gains that do
not depend on load are these:

- It proves the same 43 pairwise instances with 311,170 nodes against
  357,222.
- On `sqlite3GenerateConstraintChecks`, which neither proves, it ends at
  1009.202750 against 1060.469030.

It lowers the primal integral on both tracks and the time to best-known on
the compiler track. On the pairwise track it reaches the best-known
solution later on average, mostly on `regalloc-30-1` (1.21 s against
0.18 s) and `regalloc-30-2` (1.77 s against 0.09 s), where the search from
the descent's incumbent finds the optimum later: 51,960 nodes against
42,134 on `regalloc-30-1`. It is earlier on 27 pairwise instances and later
on 15.

To reproduce, run the exact configurations over both tracks and rank them:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_ls pbqp.portfolio@4 pbqp.portfolio_primal@4
just pbqp-study summarize target/pbqp-study \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_ls pbqp.portfolio@4 pbqp.portfolio_primal@4
```

`pbqp-study run` runs one solver over all tracks before the next; the
figures above came from a driver that ran the solvers back to back on each
track manifest. The output is evidence, so it is not committed.
