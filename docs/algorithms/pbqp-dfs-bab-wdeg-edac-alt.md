# PBQP branch and bound with dom/wdeg, EDAC and an alternating root

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.dfs_bab_wdeg_edac_alt`, the configuration
`exact::Config::DFS_BAB_WDEG_EDAC_ALT`. It was measured as a replacement for
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) as the default
algorithm of `campion pbqp solve` and of Python's `campion.pbqp.solve`. It
proves the same instances but is about 1% slower on the pairwise track, so
it is not the default.

## What it does

It is [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) with a stronger
root. Directional arc consistency moves cost toward the earlier node of each
edge, so the fixpoint of EDAC depends on the node order. Once the root
reaches its fixpoint in ascending node order, it propagates again in
descending order and then in ascending order, each time with every node
queued, and repeats these rounds while a round raises the lower bound by
more than 0.5% (`exact::RootDac::Alternating`). Each order's fixpoint is a
valid lower bound. The search below the root keeps ascending order, as in
`pbqp.dfs_bab_wdeg_edac`, on the reparameterised instance.

toulbar2 runs the same rounds before every search, in
`Solver::preprocessing`, and no option turns them off. They are the main
reason toulbar2's EDAC root bound was higher than Campion's. See
[Alternating DAC orders at the root](pbqp-dfs-bab.md#alternating-dac-orders-at-the-root).

Everything else is as in `pbqp.dfs_bab_wdeg_edac`: dom/wdeg with
last-conflict, EDAC with a budget of 10,000 existential repairs per
propagation run, binary branching, the `pbqp.rn_llvm` seed or a warm start,
the reductions R0, RE and RI, certificates for `i64` results, assumptions,
observers, proofs and determinism without a time limit.

## When to use it

Use it when the optimum is needed and the root bound matters, as on grids,
where it searches far fewer nodes. On the benchmark tracks it proves the
same instances as `pbqp.dfs_bab_wdeg_edac`, the default, which is about 1%
faster on the pairwise track because the rounds cost more than they save on
`CELAR6-SUB1`. Use the brute-force solver as an oracle on tiny instances,
and the RN heuristic when a good solution is enough.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm dfs-bab-wdeg-edac-alt \
  crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

With no `--algorithm` the command runs `pbqp.dfs_bab_wdeg_edac` instead.
The command sets no time limit.

## Bindings

Python runs it with `campion.pbqp.solve(graph,
config="dfs_bab_wdeg_edac_alt", ...)`. It takes the same `time_limit`,
`assumptions`, `warm_start`, `on_solution`, `on_bound` and `proof` as the
other exact configs.

C++ runs it with `pbqp::solve(graph, Config::DfsBabWdegEdacAlt, time_limit)`,
or with `pbqp::solve_exact(graph, ExactConfig::DfsBabWdegEdacAlt,
time_limit, assumptions, warm_start, on_solution, on_bound)`.

## Measured results

Measured on 30 November 2026 on an Apple M1 Max with 64 GB of memory
running macOS 27.0.1, at campion commit `68a5258` from a clean checkout,
each run in a fresh process with a 60-second limit. Three rounds ran both
configurations back to back on each track manifest, alternating which went
first. The machine was shared. The one-minute load average before and after
each run was 7.8–115, above the 10 cores in every round. Only the second
round's pairwise runs stayed near 10 (8.3–10.8; the default's first run
started at 10.77). The seconds are therefore measured under load. The table gives the median over the three rounds.

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) |
|---|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac_alt` | 43/43 | 0.5337 | 25/30 | 20.071 |
| `pbqp.dfs_bab_wdeg_edac` | 43/43 | 0.5281 | 25/30 | 20.070 |

Both prove the same instances in every round. On the pairwise track this
configuration's PAR2 is 1.07% higher, more than the 1% that the choice of
default counts as a tie, so `pbqp.dfs_bab_wdeg_edac` stays the default.
Instruction and node counts, which do not depend on load, show the same.
Instructions retired, from `/usr/bin/time -l` on a separate command-line run
of each pairwise instance, rise 1.04% in total (267.76 G to 270.53 G),
although nodes fall 0.30% (357,222 to 356,149). Most of the cost is on
`CELAR6-SUB1`, which accounts for three quarters of pairwise PAR2. There
this configuration searches 171,680 nodes instead of 171,171 and retires
1.6% more instructions. The rounds save most on grids, where the stronger root
prunes the tree: `grid-9x9-1` takes 135 nodes instead of 1,053 and 82% fewer
instructions, and `example` 481 nodes instead of 915. They cost most on
small instances: `CELAR7-SUB0` takes 362 nodes instead of 320.

At the root, the bound is never below that of `pbqp.dfs_bab_wdeg_edac`. On
the 14 instances of the persistency study with a nonzero root bound, it
equals or passes toulbar2's EDAC root on six and is at most 1.6% below it on
the rest; `.zdev/pbqp/background/toulbar2-gap.md` §6 has the table.

To reproduce, derive manifests for both configurations from the track
manifests and run each pair back to back, then cross-check the gap
instances with toulbar2:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_alt
just pbqp-study summarize target/pbqp-study pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_alt
just crosscheck-toulbar2 benchmarks/pbqp-gap-edac-alt.toml
```

`pbqp-study run` runs one configuration over all tracks before the next;
the figures above came from a scratch script that alternated per manifest
and recorded the load around each run. The output is evidence, so it is not
committed. `.zdev/pbqp/background/toulbar2-gap.md` §6 has every round's
figures and loads.

## Gap to toulbar2

The gap to toulbar2 in nodes and per-node cost is that of
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md#gap-to-toulbar2). On
the gap instances the stronger root changes node counts little: 116 on
`CELAR6-SUB0` as before, 362 instead of 320 on `CELAR7-SUB0`, 560 instead of
580 on `cap131` and 481 instead of 915 on `example`.
