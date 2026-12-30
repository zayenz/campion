# PBQP depth-first branch and bound

Maturity: preview. The module is `campion_pbqp::exact`, reached through the
facade as `campion::pbqp::exact`, and its id in run records is `pbqp.dfs_bab`,
the configuration `exact::Config::DFS_BAB`.

## What it does

`exact::solve` seeds an upper bound with the RN heuristic `pbqp.rn_llvm`, or
with a warm start the caller gives. It then searches depth first. At each
search node it propagates infinite costs, the reductions R0, RE and RI, and
soft arc consistency (AC*), which raises the lower bound. It prunes a node
whose lower bound reaches the upper bound. Otherwise it picks a node by LLVM's
rule and branches in two: assign the first option in value order, then remove
it. The incumbent's option comes first, then the option with the lowest bound.

A finished search proves its answer: the outcome is optimal, or infeasible.
If `Limits` stop it early, the outcome is feasible with the best solution so
far, or unknown if it has none. Once propagation at the root has finished
stable, an `i64` result's dual witness is the root's lower bound with its
certificate. `Certificate::check` verifies the bound over the options the
certificate keeps. It takes the domain restrictions as given. For example,
if a node costs 0 or 5, a bound of 5 can pass the check when the first option
is excluded. A global bound needs a justification for the exclusions. For
independent verification, check the OPB model and proof with VeriPB.
Search can raise the final bound above the root bound. A limit that stops the solve before the root has
propagated, or a root that fails, leaves it without one; `exact::root_bound`
computes the root bound and certificate without searching. A run record keeps
the root bound as its witness, `{ "root_bound": N }`. Asked to, it also keeps
the certificate, `{ "root_bound": N, "certificate": { ... } }`, in a JSON form
that reads back into a `Certificate` for `Certificate::check`. The manifest
option `record_certificate = true` of `campion-bench`, the flag
`--record-certificate` of `campion pbqp solve` and the adapters'
`record_certificate(true)` all ask for it. The certificate is as large as the
instance, so it is off by default. The search is deterministic: without
a time limit, a run gives the same result every time. A time limit can stop it
at a different node on each run, and so with a different partial result.

`Inputs` takes assumptions, decisions that hold for the whole solve, and a warm
start. The RN seed runs on the options that the assumptions leave, so its
solution satisfies them, and what it proves there ends only the seed: the
search still proves the result. `exact::solve_observed` also reports each
improving solution and each rise of the lower bound to an `exact::Observer`,
which can stop the solve. An `f64` solve is optimal under floating-point
arithmetic and is never certified; solve with `i64` when the result must be
exact, or with `i128` when the summed costs exceed `i64`, which is exact and
writes proofs but has no root certificate. A `Lex<K>` solve compares priority
vectors lexicographically, and so does a `HeapLex` solve, whose number of
priorities the file decides. The instance builder bounds each component by 2⁴⁷,
and the search keeps each trailing component of the costs it forms within 2⁵⁹:
a solve is exact, or stops with `SolveError::ComponentRange` once soft arc
consistency drifts a trailing component past that range. It has no root
certificate, VAC or LAP clique bound. Its proof folds each cost into one
integer and logs the search in folded numbers, checking each order fact that a
step rests on and stopping with `ProofError::FoldReach` where the fold does not
keep it; a stopped solve's proof concludes the fold of the root's bound.
`HeapLex` has no proofs. The alternating root DAC passes apply their relative
rule to the first component where c₀ changed.

## When to use it

For new work, use the default exact solver of the cost type,
[`pbqp.dfs_bab_wdeg_edac_lap`](pbqp-dfs-bab-wdeg-edac-lap.md) or
[`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md), which prove more
instances. This configuration keeps its id and behaviour so that earlier run
records stay valid. Use the RN heuristic when a good solution is enough, or
when the search would take too long. The search time grows quickly on
instances whose AC* bound is weak; see the instances excluded below.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm dfs-bab crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

Without `--algorithm` the command runs `pbqp.dfs_bab_wdeg_edac` instead.

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

The command sets no time limit, so it runs until the search finishes.

## Bindings

Python runs it with `campion.pbqp.solve(graph, config="dfs_bab", ...)`, which
takes `time_limit`, `assumptions` of `Assign` and `Remove`, `warm_start`, and
the callbacks `on_solution(cost, assignment)` and `on_bound(bound)`. The solve
releases the GIL and takes it back for each callback, and an exception in a
callback stops the solve and propagates from `solve`.

C++ runs it with `pbqp::solve(graph, Config::DfsBab, time_limit)`, or with
`pbqp::solve_exact(graph, time_limit, assumptions, warm_start, on_solution,
on_bound)`, whose callbacks are closures that run on the calling thread. An
exception that leaves a C++ closure aborts the program. The overload that
takes an `ExactConfig` first runs it as `ExactConfig::DfsBab`.

Both report the lower bound in the result, but not the certificate.

## Measured results

These figures come from `benchmarks/pbqp-dfs-bab.toml`, 19 generated
instances, and `benchmarks/pbqp-public.toml`, 5 public instances from toulbar2
and pbqp-papa. Both have a 60-second time limit. They were measured at commit
`b1aac862` on an Apple M1 Max with 10 logical cores and 64 GiB of memory,
running macOS. To reproduce them, run each manifest from a clean checkout. The
output is evidence, so it is not committed.

```sh
just bench benchmarks/pbqp-dfs-bab.toml > target/pbqp-dfs-bab.jsonl
just bench benchmarks/pbqp-public.toml > target/pbqp-public.jsonl
```

| Instance | Optimum | Search nodes | Seconds |
|---|---:|---:|---:|
| `regalloc-10-1` | 2 | 239 | 0.0006 |
| `regalloc-10-2` | -102 | 17 | 0.0002 |
| `regalloc-10-3` | -49 | 150 | 0.0005 |
| `regalloc-10-4` | 8 | 146 | 0.0007 |
| `regalloc-12-1` | -159 | 121 | 0.0005 |
| `regalloc-12-2` | 21 | 317 | 0.0012 |
| `uniform-12-1` | -267 | 1 | 0.0001 |
| `uniform-12-2` | -1023 | 1 | 0.0001 |
| `uniform-16-1` | -789 | 21 | 0.0003 |
| `uniform-16-2` | -1644 | 27 | 0.0003 |
| `uniform-20-1` | -1337 | 40 | 0.0005 |
| `uniform-20-2` | -1732 | 9 | 0.0003 |
| `grid-4x3-1` | 97 | 11 | 0.0002 |
| `grid-4x3-2` | 87 | 35 | 0.0003 |
| `grid-4x4-1` | 126 | 9 | 0.0002 |
| `isel-12-1` | 145 | 9 | 0.0001 |
| `isel-12-2` | 136 | 11 | 0.0001 |
| `isel-16-1` | 179 | 41 | 0.0003 |
| `isel-16-2` | 193 | 89 | 0.0005 |
| `CELAR6-SUB0` | 159 | 5,739 | 0.470 |
| `CELAR7-SUB0` | 10310 | 10,291 | 0.921 |
| `warehouse` | 328 | 7 | 0.0002 |
| `smallLibfirmGraph` | 0 | 1 | 0.0003 |
| `problematic` | 0 | 1 | 0.0003 |

All 24 runs proved the known optimum, with a lower bound equal to the cost,
and no line reports a contradiction. The generated optima come from the
brute-force solver, and the public ones are those that both this solver and
toulbar2 proved. `uniform-20-1`, which takes the brute-force solver 3 seconds,
takes this solver under a millisecond.

## Gap to toulbar2

This section records the gap for `pbqp.dfs_bab`. The default-configuration
study closed most of it in search nodes; the
[page of `pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md#gap-to-toulbar2)
has the gap that remains.

`just crosscheck-toulbar2` solves the same 24 instances with toulbar2 and
compares the optima, which agree on all of them. It needs the `toulbar2`
dependency group. These are its solve times at commit `b1aac862`, on the
machine above, with a 60-second limit:

| Instance | campion | toulbar2 | Optimum |
|---|---:|---:|---:|
| The 19 generated instances | 0.001 s or less each | 0.001 s or less each | |
| `CELAR6-SUB0` | 0.474 s | 0.022 s | 159 |
| `CELAR7-SUB0` | 0.939 s | 0.024 s | 10310 |
| `warehouse` | under 0.001 s | under 0.001 s | 328 |
| `smallLibfirmGraph` | under 0.001 s | 0.001 s | 0 |
| `problematic` | under 0.001 s | 0.001 s | 0 |

On the two CELAR subproblems this solver is about 20 and 40 times slower than
toulbar2. Three instances from the same sources are left out of the manifest
because this solver does not prove them within 60 seconds, measured at
`b1aac862`:

| Instance | toulbar2 | Optimum | campion at 60 s |
|---|---:|---:|---|
| `CELAR6-SUB1` | 3.4 s | 2669 | not proved |
| `cap131` | under 4 s | 7934385 | best cost 8538108 |
| `example` | under 4 s | 27 | not proved |

### Why the gap exists

The gap lies in how many nodes the search visits, not in how fast it visits
them. These measurements are from campion commit `86de3e0` and pytoulbar2
1.4.0.1, on the machine above with a 60-second limit. Each toulbar2
configuration was set through `pytoulbar2.pytb2.option`.

**The lower bound accounts for most of it.** toulbar2 enforces EDAC by
default, a stronger soft consistency than this solver's AC*. AC* moves edge
costs into node costs but cannot move cost from one node to another; EDAC
can, so cost collects at a node and raises the lower bound. These are
toulbar2's node counts in plain depth-first search, with HBFS, weighted-degree
ordering, last-conflict, DEE, variable elimination and domain halving all off:

| Instance | toulbar2, AC* | toulbar2, EDAC | this solver, AC* |
|---|---:|---:|---:|
| `CELAR6-SUB0` | 1,106,628 | 154 | 5,739 |
| `CELAR7-SUB0` | 23,650 | 424 | 10,291 |
| `example` | 170,791 | 256 | not proved |
| `cap131` | not proved | 139 | not proved |

This solver's AC* is sound: on `cap131` its root lower bound, 6,240,697,
equals toulbar2's AC* bound exactly.

**Search heuristics matter most when the bound is weak.** With AC*, toulbar2's
other defaults (HBFS, weighted-degree and last-conflict node ordering, DEE and
variable elimination) prove `CELAR6-SUB1` in 3.4 seconds, which plain EDAC
search does not do within 60 seconds.

**The node ordering suits register allocation only.** LLVM's rule ranks
nodes by the cost of option 0, the spill option, which means nothing on
CELAR. With `Selection::MaxDegree` instead, the solver proves `example` in
1.3 seconds, where LLVM's rule does not finish in 60.

**Per-node cost is a smaller factor.** At the same consistency, toulbar2
spends about 19–24 µs per node and this solver 45–95 µs, depending on the
ordering. The two solvers may count nodes differently, so this is
approximate.

Stronger bounds (FDAC, EDAC, VAC, LAP clique bound), weighted-degree and
last-conflict ordering, hybrid best-first search, restarts, root passes and
portfolio features are documented in [PBQP exact solver
techniques](pbqp-exact-techniques.md). The [page of
`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) records the gap to
toulbar2 that remains, and `just pbqp-study` compares the benchmark
configurations.
