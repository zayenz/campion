# PBQP branch and bound with dom/wdeg, EDAC and an alternating root

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.dfs_bab_wdeg_edac_alt`, the configuration
`exact::Config::DFS_BAB_WDEG_EDAC_ALT`. It is the candidate to replace
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) as the default
algorithm of `campion pbqp solve` and of Python's `campion.pbqp.solve`; the
promotion waits for a timing run on a quiet machine.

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

Use it when the optimum is needed and the root bound matters, as on grids.
On the benchmark tracks it proves the same instances as
`pbqp.dfs_bab_wdeg_edac`, the default, with slightly fewer nodes and
instructions in total. Use the brute-force solver as an oracle on tiny
instances, and the RN heuristic when a good solution is enough.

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

Measured on 14 November 2026 on an Apple M1 Max with 64 GB of memory
running macOS 27.0.1, at campion commit `628782f` plus the change that added
this configuration, each run in a fresh process with a 60-second limit. The
machine was shared: one-minute load averages were 540–600, far above its 10
cores, so seconds are inflated and noisy. Each track manifest ran both
configurations back to back, so the two met the same load. Instructions
retired come from `/usr/bin/time -l` on a separate command-line run of each
instance that both configurations proved, and depend little on load.

| Configuration | Pairwise proved | Pairwise PAR2 (s) | Compiler proved | Compiler PAR2 (s) |
|---|---:|---:|---:|---:|
| `pbqp.dfs_bab_wdeg_edac_alt` | 42/43 | 3.690 | 25/30 | 20.484 |
| `pbqp.dfs_bab_wdeg_edac` | 42/43 | 3.691 | 25/30 | 20.570 |

The brief's rule for choosing a default asks for a timing run whose load
average stays below the machine's core count, so these PAR2 figures cannot
decide it, and `pbqp.dfs_bab_wdeg_edac` stays the default until such a run.

Both proved the same instances; under this load neither proved
`CELAR6-SUB1`, which `pbqp.dfs_bab_wdeg_edac` proves in 41 s on a quiet
machine. On the 67 instances both proved, this configuration searched 0.85%
fewer nodes and retired 0.63% fewer instructions in total (median per
instance −0.4%). The rounds cost most on small instances: up to 7% more
instructions on `isel-64-2` and 4.5% on `CELAR7-SUB0`. They save most on
grids, where the stronger root prunes the tree: `grid-9x9-1` takes 135 nodes
instead of 1,053 and 84% fewer instructions, and `example` 481 nodes
instead of 915.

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
the figures above came from a scratch script that alternated per manifest.
The output is evidence, so it is not committed.

## Gap to toulbar2

The gap to toulbar2 in nodes and per-node cost is that of
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md#gap-to-toulbar2). On
the gap instances the stronger root changes node counts little: 116 on
`CELAR6-SUB0` as before, 362 instead of 320 on `CELAR7-SUB0`, 560 instead of
580 on `cap131` and 481 instead of 915 on `example`.
