# PBQP branch and bound with dom/wdeg, EDAC and the LAP clique bound

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is
`pbqp.dfs_bab_wdeg_edac_lap`, the configuration
`exact::Config::DFS_BAB_WDEG_EDAC_LAP`.

It is the default algorithm of `campion pbqp solve` and of Python's
`campion.pbqp.solve` on integer costs, but not on every cost type:

| Costs | Command line | Python | Default algorithm |
|---|---|---|---|
| `i64` | `--cost-type i64` | `int64` | `pbqp.dfs_bab_wdeg_edac_lap` |
| `i128` | `--cost-type i128` | – | `pbqp.dfs_bab_wdeg_edac_lap` |
| `Lex<K>`, `HeapLex` | `--cost-type lex` | – | [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) |
| `f64` | – | `float64` | `pbqp.dfs_bab_wdeg_edac` |

`exact::ExactCost::DEFAULT_CONFIG` holds this choice for each cost type. C++
has no default algorithm: every solve names one, except the overload of
`solve_exact` without an `ExactConfig`, which still runs `pbqp.dfs_bab`.

## What it does

It is [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) with one more
lower bound. When k values interfere pairwise and share fewer than k
registers, some of them must spill, but every pair alone can be coloured, so
EDAC sees no cost. The LAP clique bound finds node-disjoint cliques of such
nodes at the root and solves, for each, a minimum-cost assignment of its nodes
to its registers or to spill. The sum of these costs adds to the lower bound
at every search node, and the assignments also remove options that are too
expensive.

The bound reads cliques and registers from the instance's ∞ entries, so it
needs no annotation. Where no clique raises the bound, the search is node for
node that of `pbqp.dfs_bab_wdeg_edac`. The
[LAP clique bound](pbqp-exact-techniques.md#lap-clique-bound) section gives
the construction and the proof steps.

Ordering, the RN seed, the reductions R0, RE and RI, `i64` certificates,
assumptions, warm starts and observers are as in `pbqp.dfs_bab_wdeg_edac`.
Like that configuration, this one searches the independent components of the
root separately on exact costs, and each component's search counts the cliques
over its own nodes alone. It still searches the instance as a whole on `f64`
costs, in proof mode, under a discrepancy limit, and with `sym=on`, VAC or Luby
restarts, and so does each worker of a portfolio of more than one. With `dds=on`
it splits the root but no node below it.

## When to use it

Use it when the optimum is needed, above all on register-allocation
instances. Name `pbqp.dfs_bab_wdeg_edac` instead to repeat a run recorded under
the earlier default. Lexicographic costs need `pbqp.dfs_bab_wdeg_edac`: this
configuration refuses them, with `SolveError::CliqueBoundNeedsScalarCosts`,
because the assignment solver bounds scalar sums only.

An instance that falls apart into components needs no other configuration. On
two disjoint copies of `regalloc-20-2` this one takes 360 nodes, as
`pbqp.dfs_bab_wdeg_edac` does, against 167 on one copy. Up to
commit `1dd71c7a` it kept the root whole and took 45,035. In proof mode it still
searches both copies as one problem.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

With no `--algorithm` the command runs this configuration on `i64` and `i128`
costs; `--algorithm dfs-bab-wdeg-edac-lap` names it. With `--cost-type lex`
and no `--algorithm` it runs `pbqp.dfs_bab_wdeg_edac`. The run record names
the algorithm that ran. The command sets no time limit, and takes
`--time-limit`, and `--opb` with `--proof` to write a proof.

## Bindings

Python runs it with `campion.pbqp.solve(graph,
config="dfs_bab_wdeg_edac_lap", ...)`, and by default for an `int64` graph. A
`float64` graph runs `"dfs_bab_wdeg_edac"` by default. It takes the same
`time_limit`, `assumptions`, `warm_start`, `on_solution`, `on_bound`, `proof`
and `cancellation` as the other exact configs.

C++ runs it with `pbqp::solve(graph, Config::DfsBabWdegEdacLap, time_limit)`,
with `pbqp::solve_exact(graph, ExactConfig::DfsBabWdegEdacLap, time_limit,
assumptions, warm_start, on_solution, on_bound)`, or with
`pbqp::solve_exact_with_proof` and the same `ExactConfig`.

## Proofs

| Costs | Proof mode |
|---|---|
| `i64` | Writes VeriPB proofs. VeriPB accepted those of the five compiler instances below |
| `i128` | Writes proofs. VeriPB has checked none of this configuration at this type |
| `f64` | Refuses with `ProofError::InexactCosts`, as for every solver |
| `Lex<K>`, `HeapLex` | The solver refuses these costs, so there is nothing to prove |

## Measured results

### Integer costs

Measured on 29 December 2026 on an Apple M1 Max with 64 GB of memory and 10
cores, with the default release profile. The records name campion commit
`e8b6886d`, and the binary was built at `020a8b4a`; no Rust code differs
between the two. Each solve was a process of its own with a 60-second limit,
one at a time, and the configurations ran back to back on each entry.
toulbar2 was pytoulbar2 1.4.0.1 at its defaults; its limit counted CPU
seconds, so load did not cost it search time.

**Every run was measured under load**: one-minute load averages of 53–156 on
the 10 cores. PAR2 is the mean of each run's seconds when it proved its
result and 120 s otherwise. CPU is the total over the track.

| Track | Configuration | Proved | PAR2 (s) | Nodes | CPU (s) |
|---|---|---:|---:|---:|---:|
| pairwise | `pbqp.dfs_bab_wdeg_edac_lap` | 43/43 | 1.22 | 357,193 | 27.4 |
| pairwise | `pbqp.dfs_bab_wdeg_edac` | 43/43 | 1.13 | 357,222 | 27.8 |
| pairwise | toulbar2 | 43/43 | 0.45 | 128,337 | 10.9 |
| compiler | `pbqp.dfs_bab_wdeg_edac_lap` | 30/30 | 0.74 | 4,303 | 22.3 |
| compiler | `pbqp.dfs_bab_wdeg_edac` | 25/30 | 20.17 | 7,305,642 | 190.3 |
| compiler | toulbar2 | 25/30 | 20.09 | 6,243,863 | 313.1 |
| layout | `pbqp.dfs_bab_wdeg_edac_lap` | 5/5 | 0.45 | 216 | 1.6 |
| layout | `pbqp.dfs_bab_wdeg_edac` | 5/5 | 0.52 | 164 | 1.6 |
| layout | toulbar2 | 3/5, 2 refused | 48.04 | 0 | 0.7 |

The pairwise track is `benchmarks/pbqp-{gap,dfs-bab,mid}.toml`, the compiler
track `benchmarks/pbqp-compiler.toml` and the layout track
`benchmarks/pbqp-layout.toml`. Ranked by the fraction proved and then PAR2,
both averaged over the tracks, this configuration came first of six with a
proved score of 1.0000 and 0.75 s. `pbqp.dfs_bab_wdeg_edac` came second with
0.9444 and 7.16 s. The ranking read the three layout entries that all six
could run.

The difference is five compiler instances, which no other contender proved,
not even with 62 CPU seconds each:

| Instance | Seconds | Nodes |
|---|---:|---:|
| `ecjpake_zkp_write` | 0.00 | 1 |
| `mpi_miller_rabin` | 0.02 | 1 |
| `convertToWithoutRowidTable` | 0.04 | 59 |
| `BZ2_compressBlock.2` | 0.95 | 408 |
| `sqlite3GenerateConstraintChecks` | 15.85 | 3,809 |

In these runs the configuration still searched the instance as a whole. Since
30 December 2026 it searches the root's independent components separately. That
changes the node count of the three entries whose root falls apart, and of no
other on these tracks:

| Instance | Components | Nodes before | Nodes since |
|---|---:|---:|---:|
| `sqlite3GenerateConstraintChecks` | 3 | 3,809 | 3,626 |
| `BZ2_compressBlock.2` | 8 | 408 | 227 |
| `layout-3153-full` | 20 | 212 | 160 |

The counts were taken on 30 December 2026 **under load**, those before with the
solver of commit `1dd71c7a`, and every optimum stayed the same.
`sqlite3GenerateConstraintChecks` missed the 60-second limit once at load
averages of 200–220, and took 19.7 s in a second run at 157–169. `CELAR6-SUB1`,
whose root does not fall apart, also missed the limit in the first run, and took
its earlier 171,171 nodes in the second.

With `i128` costs both configurations proved the three entries of
`benchmarks/pbqp-layout-i128.toml`, this one in 0.03, 1.66 and 1.93 s and
`pbqp.dfs_bab_wdeg_edac` in 0.02, 1.09 and 1.43 s, one run each at loads of
162–176.

### f64 costs

Measured on 30 December 2026 on the same machine, from a clean checkout of
campion commit `d21c4639`, by the same method with `campion-bench --cost-type
f64`, on the pairwise and compiler tracks. The loads before the runs were
124–173, so these figures too were **measured under load**.

| Track | Configuration | Proved | PAR2 (s) | Nodes | CPU (s) |
|---|---|---:|---:|---:|---:|
| pairwise | `pbqp.dfs_bab_wdeg_edac_lap` | 42/43 | 3.91 | 1,037,203 | 22.7 |
| pairwise | `pbqp.dfs_bab_wdeg_edac` | 42/43 | 3.77 | 1,049,548 | 24.0 |
| compiler | `pbqp.dfs_bab_wdeg_edac_lap` | 19/30 | 45.02 | 16,252,542 | 136.0 |
| compiler | `pbqp.dfs_bab_wdeg_edac` | 19/30 | 45.10 | 17,880,308 | 130.2 |

Both prove the same 61 instances, and their PAR2 scores, 24.47 s and 24.44 s,
differ by 0.1%. That is a tie, and a tie goes to the configuration with fewer
features, so `pbqp.dfs_bab_wdeg_edac` stays the default on `f64` costs. The
bound still raises the root, but on 8 of the 11 compiler instances it leaves
open, the search went on although its reported lower bound equalled the cost
of its best solution. On `f64` costs a bound prunes only when it exceeds the
best cost by a relative 1e-9, so that rounding cannot prune an optimum, and a
bound that is merely equal leaves the search to go on. With 62 CPU seconds
each, both still proved the same instances, 63 of 73. Solve with integer costs
where the costs allow it.

### Limits

- **The win rests on the compiler track.** Without it, all but one of the six
  contenders prove everything, `pbqp.dfs_bab_wdeg_edac` wins, and this
  configuration is fourth, 0.10 s behind.
- **The bound was designed on those five graphs**, so proving them says little
  about unseen graphs. On the other 25 compiler instances it changes nothing.
- **All timings were taken under load**, in one round.
- **Load can cost its slowest proof.** `sqlite3GenerateConstraintChecks` needs
  about 15 CPU seconds. Reruns at loads of 151–218 missed it at 60 s, which
  leaves 29 of 30.

To reproduce the ranking of the two on integer costs:

```sh
just pbqp-study run target/release/campion-bench target/pbqp-study \
  pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_lap
just pbqp-study summarize target/pbqp-study pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_lap
```

`campion-bench MANIFEST --solver ID --cost-type f64` runs one manifest with
`f64` costs. The output is evidence, so it is not committed.
