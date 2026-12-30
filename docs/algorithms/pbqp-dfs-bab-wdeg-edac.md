# PBQP branch and bound with dom/wdeg and EDAC

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.dfs_bab_wdeg_edac`, the configuration
`exact::Config::DFS_BAB_WDEG_EDAC`. It was the default algorithm of `campion
pbqp solve` and of Python's `campion.pbqp.solve` for every cost type until
December 2026. It is still the default for lexicographic and `f64` costs; on
`i64` and `i128` costs the default is
[`pbqp.dfs_bab_wdeg_edac_lap`](pbqp-dfs-bab-wdeg-edac-lap.md).

## What it does

It is the search of [`pbqp.dfs_bab`](pbqp-dfs-bab.md) with two changes, both
chosen by measurement on the pairwise and compiler tracks:

- **Node ordering.** After a branch fails, it branches next on the node of
  the failed decision while that node is undecided (last-conflict).
  Otherwise it picks the node with the fewest live options per unit of
  weight on its live edges (dom/wdeg), where an edge gains weight each time
  propagation fails on it. See
  [Weighted-degree ordering](pbqp-exact-techniques.md#weighted-degree-ordering).
- **Lower bound.** Each search node enforces EDAC in place of AC*, with a
  budget of 10,000 existential repairs per propagation run. EDAC moves cost
  between nodes through their edges, so it raises the lower bound where AC*
  cannot. See [EDAC](pbqp-exact-techniques.md#edac).

Everything else is as in `pbqp.dfs_bab`: binary branching, the value order
that prefers the incumbent's option, the `pbqp.rn_llvm` seed or a warm
start, the reductions R0, RE and RI without RII, certificates for `i64`
results, assumptions, observers and determinism without a time limit.

## When to use it

Use it when the optimum is needed on `f64` costs, or on lexicographic costs,
which [`pbqp.dfs_bab_wdeg_edac_lap`](pbqp-dfs-bab-wdeg-edac-lap.md) refuses,
or to repeat an earlier run record. On integer costs that one adds a bound
that also proves the register-allocation instances that this one leaves open.
This one proves more instances than `pbqp.dfs_bab` on the
benchmark tracks.
[`pbqp.dfs_bab_wdeg_edac_alt`](pbqp-dfs-bab-wdeg-edac-alt.md) adds a stronger
root and proves the same instances, but on the pairwise track it is about 1%
slower. With several free cores,
[`pbqp.phbfs_wdeg_edac`](pbqp-phbfs-wdeg-edac.md) runs the same propagation
and ordering as parallel hybrid best-first search, which was faster on four
and eight threads but repeats neither its search nor its solutions from run to
run. Use `pbqp.dfs_bab` to reproduce earlier run records. Use the brute-force
solver as an oracle on tiny instances, and the RN heuristic when a good
solution is enough.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm dfs-bab-wdeg-edac \
  crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

With `--cost-type lex` and no `--algorithm` the command runs this
configuration too. The command sets no time limit.

## Bindings

Python runs it with `campion.pbqp.solve(graph, config="dfs_bab_wdeg_edac",
...)`, and by default for a `float64` graph. It takes the same `time_limit`,
`assumptions`, `warm_start`, `on_solution` and `on_bound` as `"dfs_bab"`.

C++ runs it with `pbqp::solve(graph, Config::DfsBabWdegEdac, time_limit)`,
or with `pbqp::solve_exact(graph, ExactConfig::DfsBabWdegEdac, time_limit,
assumptions, warm_start, on_solution, on_bound)`. The callbacks are closures
that run on the calling thread; an exception that leaves one aborts the
program. `pbqp::solve_exact` without an `ExactConfig` still runs
`pbqp.dfs_bab`.

Both report the lower bound in the result, but not the certificate.

## Measured results

This configuration's figures were measured from a clean checkout of campion
commit `42cebf0`; the `pbqp.dfs_bab` and toulbar2 figures come from the
configuration comparison at commit `39c7edf`. The machine was an Apple M1
Max with 64 GB of memory running macOS 27.0.1, each run in a fresh process
with a 60-second limit, one run at a time. toulbar2 was pytoulbar2 1.4.0.1.

The pairwise track is `benchmarks/pbqp-gap.toml`,
`benchmarks/pbqp-dfs-bab.toml` and `benchmarks/pbqp-mid.toml`, 43 instances.
The compiler track is `benchmarks/pbqp-compiler.toml`, 30 instances dumped
from LLVM. PAR2 is the mean of each run's seconds when it proved its result
and 120 s otherwise:

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) |
|---|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac` | 43/43 | 1.17 | 25/30 | 20.10 |
| `pbqp.dfs_bab` | 33/43 | 28.47 | 25/30 | 20.11 |

Averaged over the two tracks, this configuration has a PAR2 score of
10.64 s against 24.29 s for `pbqp.dfs_bab`. Across ten configurations of
ordering, consistency and RII at `39c7edf`, this configuration scored
11.58 s and its variant with RII during search 11.57 s, within the 1% tie
margin, so RII stays off. At `42cebf0` this configuration proves every
pairwise instance, `CELAR6-SUB1` in 41 s. Every configuration proved the
same 25 compiler instances, so the compiler track did not separate them; on
the five it leaves, the lower bound stays at the root bound.

A later comparison of search strategies — DFS, DFS with Luby restarts and
HBFS under LLVM's rule, max degree and dom/wdeg, all with EDAC — measured at
snapshot commit `388f73b` (campion `0f6b7d5` plus benchmark ids and driver)
with one-minute load at most 10 on the 10 cores, kept this configuration as the
sequential default of that time: it proved 43/43 pairwise and 25/30 compiler
instances with a PAR2 of 0.52 s and 20.06 s (mean 10.29 s), against
10.38 s for `pbqp.hbfs_wdeg_edac` (within the 1% tie margin, where ties go
to DFS). A further comparison against alternating root DAC at commit
`68a5258` kept it again; see
[`pbqp.dfs_bab_wdeg_edac_alt`](pbqp-dfs-bab-wdeg-edac-alt.md).

To reproduce, build in release and run the study script for this
configuration, and cross-check the mid-sized instances with toulbar2:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab
just pbqp-study summarize target/pbqp-study pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab
just crosscheck-toulbar2 benchmarks/pbqp-mid.toml
just crosscheck-toulbar2 --solver pbqp.dfs_bab_wdeg_edac benchmarks/pbqp-mid.toml
```

The output is evidence, so it is not committed.

## Gap to toulbar2

Search nodes and seconds on the eight gap instances, or the best cost and
lower bound at 60 s. toulbar2's defaults use EDAC*, and its bare search turns
off HBFS, its own weighted-degree and last-conflict ordering, DEE, variable
elimination and domain halving:

| Instance | toulbar2 defaults | toulbar2 bare, EDAC* | `pbqp.dfs_bab` | `pbqp.dfs_bab_wdeg_edac` |
|---|---:|---:|---:|---:|
| `CELAR6-SUB0` | 234, 0.022 s | 154, 0.016 s | 5,739, 0.51 s | 116, 0.034 s |
| `CELAR7-SUB0` | 267, 0.024 s | 424, 0.026 s | 10,291, 1.0 s | 320, 0.067 s |
| `warehouse` | 3 | 15 | 7 | 3 |
| `smallLibfirmGraph` | 9 | 12 | 1 | 1 |
| `problematic` | 7 | 45 | 1 | 1 |
| `CELAR6-SUB1` | 29,345, 3.4 s | best 2669, LB 0 | best 2669, LB 0 | 171,171, 40.9 s |
| `cap131` | 87, 0.033 s | 139, 0.029 s | best 8,538,108, LB 6,240,697 | 580, 0.16 s |
| `example` | 297, 0.009 s | 256, 0.008 s | best 27, LB 5 | 915, 0.034 s |

In nodes the gap has closed at equal consistency: this configuration
searches fewer nodes than toulbar2's bare EDAC* search on `CELAR6-SUB0` and
`CELAR7-SUB0`, and within about 4× of it on `cap131` and `example`. It
also proves `CELAR6-SUB1`, which toulbar2 proves only with its search extras
on. The gap left is per-node cost. On `CELAR6-SUB1`, the one run long
enough to give a clean rate, this solver spends 239 µs per node and
toulbar2's bare EDAC* search 24 µs, about 10× more (17× before the
speed-ups). A profile at `42cebf0` puts the largest shares in AC* edge
projection, 39%, and EDAC's full-support checks, 31%; hard propagation is
down to 2%.
