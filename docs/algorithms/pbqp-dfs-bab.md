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
far, or unknown if it has none. Once propagation at the root has finished, an
`i64` result also carries a certificate of the root's lower bound, which
`Certificate::check` confirms from the instance alone; a limit that stops the
solve before then leaves it without one. The search is deterministic: without
a time limit, a run gives the same result every time. A time limit can stop it
at a different node on each run, and so with a different partial result.

`Inputs` takes assumptions, decisions that hold for the whole solve, and a warm
start. `exact::solve_observed` also reports each improving solution and each
rise of the lower bound to an `exact::Observer`, which can stop the solve. An
`f64` solve is optimal under floating-point arithmetic and is never certified;
solve with `i64` when the result must be exact.

## When to use it

For new work, use [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md), the
default exact solver, which proves more instances. This configuration keeps
its id and behaviour so that earlier run records stay valid. Use the RN
heuristic when a good solution is enough, or when the search would take too
long. The search time grows quickly on instances whose AC* bound is weak;
see the instances excluded below.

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

Weighted-degree and last-conflict ordering is now available as the
benchmark configuration `pbqp.dfs_bab_wdeg`, FDAC as `pbqp.dfs_bab_fdac` and
EDAC as `pbqp.dfs_bab_edac`, all described below. The default-configuration
study adds the benchmark ids `pbqp.dfs_bab_ratio`, `pbqp.dfs_bab_max_degree`,
`pbqp.dfs_bab_wdeg_fdac`, `pbqp.dfs_bab_wdeg_edac`,
`pbqp.dfs_bab_wdeg_fdac_rii` and `pbqp.dfs_bab_wdeg_edac_rii`, named by the
rule in the rustdoc of `exact::Config::id`, and hybrid best-first search adds
`pbqp.hbfs_wdeg_edac`. On both tracks it chose
`pbqp.dfs_bab_wdeg_edac`, now registered at preview and the default exact
solver. [Its page](pbqp-dfs-bab-wdeg-edac.md) has its measured results and
the gap to toulbar2 as rerun by the study;
`.zdev/pbqp/background/toulbar2-gap.md` §5 has every configuration's
figures, and `just pbqp-study` repeats it.

## Weighted-degree ordering

`exact::Config::DFS_BAB_WDEG`, with the id `pbqp.dfs_bab_wdeg` in run
records, is `pbqp.dfs_bab` with a different node ordering. After a branch
fails, it branches next on the node of the failed decision, for as long as
that node is undecided (last-conflict). Otherwise it picks the node with the
fewest live options per unit of weight on its live edges (dom/wdeg). Each edge
starts at weight 1 and gains 1 whenever propagation fails on it. The rustdoc
of `exact::Order::WeightedDegree` states how failures are blamed and how ties
and new edges are handled.

It is a benchmark id for comparing orderings, not a registered algorithm, so
the command line and the bindings do not offer it. Its manifests list the same
instances as those of `pbqp.dfs_bab`:

```sh
just bench benchmarks/pbqp-dfs-bab-wdeg.toml > target/pbqp-dfs-bab-wdeg.jsonl
just bench benchmarks/pbqp-gap-wdeg.toml > target/pbqp-gap-wdeg.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-dfs-bab-wdeg.toml benchmarks/pbqp-gap-wdeg.toml
```

`benchmarks/pbqp-gap.toml` runs `pbqp.dfs_bab` on the same eight gap
instances, so the two orderings compare instance by instance.

## FDAC

`exact::Config::DFS_BAB_FDAC`, with the id `pbqp.dfs_bab_fdac` in run records,
is `pbqp.dfs_bab` with a stronger lower bound. Each search node enforces FDAC
(`exact::Consistency::Fdac`) in place of AC*. AC* moves edge costs into node
costs; FDAC also moves a node's costs through its edges into earlier nodes,
in ascending node id, so cost collects at a node and unary projection moves
it into the lower bound. On two nodes with costs `[0, 1]` and `[1, 0]`, joined
by an edge that costs 1 when they differ, AC* leaves the bound at 0 and FDAC
raises it to the optimum, 1. The rustdoc of `exact::Consistency::Fdac` states
the node order, how edges created during search take part, and the rule that
ends propagation on `f64` costs, where the result can be slightly weaker
than on `i64`.

It is a benchmark id for comparing bounds, not a registered algorithm, so the
command line and the bindings do not offer it. Its manifests list the same
instances as those of `pbqp.dfs_bab`:

```sh
just bench benchmarks/pbqp-dfs-bab-fdac.toml > target/pbqp-dfs-bab-fdac.jsonl
just bench benchmarks/pbqp-gap-fdac.toml > target/pbqp-gap-fdac.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-dfs-bab-fdac.toml benchmarks/pbqp-gap-fdac.toml
just toulbar2-reference benchmarks/pbqp-gap.toml --lc-level 3 --configuration bare
```

The last command measures toulbar2's plain depth-first search with FDAC*, the
closest toulbar2 configuration.

## EDAC

`exact::Config::DFS_BAB_EDAC`, with the id `pbqp.dfs_bab_edac` in run records,
is `pbqp.dfs_bab` with EDAC (`exact::Consistency::Edac`) in place of AC*. EDAC
is FDAC plus existential arc consistency: every node keeps one option of zero
cost that has a full support on all its edges at once. When a node has no
such option, propagation repairs it. It moves cost from the neighbours' unary
costs through the edges into the node until every option has a full support
on every edge. Each option that lacked one then costs more than zero, and
unary projection moves the least of those costs into the lower bound. Take
three nodes x₀, x₁ and y, where each x has costs `[0, 1]` and y has `[0, 0]`.
The edge from x₀ to y costs 1 when both choose option 0, and the edge from x₁
costs 1 when x₁ chooses 0 and y chooses 1. Every assignment costs at least 1,
but FDAC leaves the bound at 0. EDAC repairs y and raises the bound to 1.

Repairs are bounded by a budget, as in toulbar2. `pbqp.dfs_bab_edac` allows
10,000 existential repairs per propagation run: the run at the root and the
run after each decision. A check that finds a supported option writes nothing
and is not counted. When a run would pass the budget, it stops making repairs
but still finishes FDAC, so the node keeps at least the FDAC bound. The next
run starts with the full budget again. toulbar2 instead counts rounds of its
whole propagation loop and, after 10,000, uses FDAC for the rest of the solve,
so node counts can differ. The rustdoc of `exact::Consistency::Edac` states
the counted unit, the reset and the behaviour on `f64` costs.

It is a benchmark id for comparing bounds, not a registered algorithm, so the
command line and the bindings do not offer it. Its manifests list the same
instances as those of `pbqp.dfs_bab`:

```sh
just bench benchmarks/pbqp-dfs-bab-edac.toml > target/pbqp-dfs-bab-edac.jsonl
just bench benchmarks/pbqp-gap-edac.toml > target/pbqp-gap-edac.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-dfs-bab-edac.toml benchmarks/pbqp-gap-edac.toml
just toulbar2-reference benchmarks/pbqp-gap.toml --lc-level 4 --configuration bare
```

The last command measures toulbar2's plain depth-first search with EDAC*, the
closest toulbar2 configuration.

## Hybrid best-first search

`exact::Config::HBFS_WDEG_EDAC`, with the id `pbqp.hbfs_wdeg_edac` in run
records, is `pbqp.dfs_bab_wdeg_edac` searched by hybrid best-first search
(`exact::Strategy::Hbfs`; Allouche et al. 2015) in place of plain depth-first
search. The search dives depth first, as `pbqp.dfs_bab_wdeg_edac` does, but
each dive may backtrack at most Z times. When it would backtrack once more,
it leaves every branch still open for a list of open nodes, each kept as its
path of decisions and the lower bound of its region. It then jumps to the open
node with the least bound, rebuilds it by replaying its path from the root,
and dives again below it. Z adapts so that the replayed decisions stay
between 5 % and 10 % of the search nodes.

Every region not yet closed is either in the open list, on the stack of the
current dive or abandoned at a limit, so the minimum of the incumbent cost and
the bounds of those regions is a lower bound on the whole problem. The open
list keeps this bound close to its least open bound, so the search reports a
rising global lower bound while it runs, where the bound of depth-first search
rises only as the open regions of its earliest branches close. It is reported
only when it rises. dom/wdeg weights carry across jumps. The rustdoc of `exact::Strategy::Hbfs` states the node
order, what counts as a backtrack, the Z rule and how the lower bound is
computed. Proof mode logs it like depth-first search: a node that a dive
leaves open keeps its clauses until every branch below it is closed, and the
proof of a stopped solve concludes the lower bound that the search reports.

It is a benchmark id for comparing search strategies, not a registered
algorithm. The command line offers it as `--algorithm hbfs-wdeg-edac`, so
that `just proof-check` can run it, and the bindings do not. Its manifests
list the same instances as `benchmarks/pbqp-gap.toml`, `pbqp-mid.toml` and
`pbqp-compiler.toml`:

```sh
just bench benchmarks/pbqp-gap-hbfs.toml > target/pbqp-gap-hbfs.jsonl
just bench benchmarks/pbqp-mid-hbfs.toml > target/pbqp-mid-hbfs.jsonl
just bench benchmarks/pbqp-compiler-hbfs.toml > target/pbqp-compiler-hbfs.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-hbfs.toml benchmarks/pbqp-mid-hbfs.toml benchmarks/pbqp-compiler-hbfs.toml
```

The cross-check reports an instance either solver leaves unproved within the
limit as UNPROVEN, and exits non-zero while any does.

## Parallel hybrid best-first search

`exact::Config::PHBFS_WDEG_EDAC`, with the id `pbqp.phbfs_wdeg_edac` in run
records, runs the search of `pbqp.hbfs_wdeg_edac` on `Inputs::threads`
workers that share one open list (`exact::Strategy::ParallelHbfs`; Beldjilali
et al. 2022). A master on the calling thread owns the open list and never
searches. It leases the open node of least bound to each idle worker. The
worker rebuilds the node by replay from its own root, dives below it with at
most Z backtracks, and sends back the branches still open and the incumbent
cost it ended under. Each worker adapts its own Z. The workers share only the
incumbent and the limits.

A lease is outstanding until the master merges what its worker sent back, and
the merge queues the returned branches in the same step. So the master knows
every region is closed once nothing is queued and no lease is out. A region
cannot be in flight between a worker and the open list. The global lower
bound is the least of the incumbent cost, the bounds of the queued regions,
the bounds of the leased regions until they return, and the incumbent costs
that returned regions were explored under. The master reports it when it
rises, as sequential HBFS does. On a limit or a stop request, the master
leases nothing more and waits for every outstanding lease. A stopped worker
returns its stack as open branches, so the final bound covers it.

The solve uses `threads + 1` OS threads, since the master mostly sleeps while
it waits for messages. Every worker propagates the root once, and each root
counts as a search node, so node counts include `threads − 1` extra roots. A
node limit holds for all the workers together and may overshoot by at most
`threads − 1` nodes. With one thread the search repeats `pbqp.hbfs_wdeg_edac`
node for node. Above one thread, the order in which messages arrive varies
from run to run, and so do the search nodes, the solutions found and the
reported bounds. A proved optimum's cost and a proof of infeasibility do not
vary. Proof mode refuses the configuration, even on one thread, and a
portfolio refuses it as a worker.

It is a benchmark id, not a registered algorithm: neither the command line
nor the bindings offer it. Its manifests list the instances of
`benchmarks/pbqp-gap.toml` and `pbqp-compiler.toml` at 1, 2, 4 and 8 threads:

```sh
for track in gap compiler; do
  for threads in 1 2 4 8; do
    just bench benchmarks/pbqp-$track-phbfs-$threads.toml > target/pbqp-$track-phbfs-$threads.jsonl
  done
done
just crosscheck-toulbar2 benchmarks/pbqp-gap-phbfs-{1,2,4,8}.toml benchmarks/pbqp-compiler-phbfs-{1,2,4,8}.toml
```

## Deterministic parallel hybrid best-first search

`exact::Config::DHBFS_WDEG_EDAC`, with the id `pbqp.dhbfs_wdeg_edac` in run
records, runs the search of `pbqp.hbfs_wdeg_edac` in parallel with a result
that does not depend on the thread count (`exact::Strategy::DeterministicHbfs
{ tasks }`, with 8 tasks). The search runs in bulk-synchronous rounds. Each
round leases the open nodes of least bound, at most one per task, and the
tasks run on up to `Inputs::threads` worker threads. Task i of a round always
uses lane i: a dom/wdeg ordering and a Z that pass from one round to the next.
Each task explores at most 1000 search nodes under the incumbent that its
round started with. At the barrier the master takes the tasks in index order,
whichever finished first. It offers each task's solution to the incumbent,
whose ties go to the lexicographically smaller assignment, and then merges
the open branches that the task sent back.

A task depends only on its lease, its lane, its node budget and its round's
incumbent. It rebuilds its node by replay from the root, which gives the same
state whatever its thread ran before. Its worker resets its private incumbent
to the round's, and the lane drops what it learned about edges that reductions
created, since their numbering is local to one thread's graph. So for a given
number of tasks, every run on any number of threads visits the same nodes and
finds the same solutions, and reports the same bounds, node count and
certificate. The master checks the limits and the observer's stop only
between rounds, and splits the nodes left over a round's tasks. A node limit
is therefore never passed, and the result under it does not vary either. A
time limit decides only after which round the run ends, and it can let a run
go on for up to one round past it. The root counts as one node of the first
round. Proof mode refuses the configuration, and a portfolio refuses it as a
worker.

It is registered as experimental in `algorithms.toml`, and neither the
command line nor the bindings offer it. Its manifests list the instances of
`benchmarks/pbqp-gap.toml` and `pbqp-compiler.toml` at 8 threads:

```sh
just bench benchmarks/pbqp-gap-dhbfs-8.toml > target/pbqp-gap-dhbfs-8.jsonl
just bench benchmarks/pbqp-compiler-dhbfs-8.toml > target/pbqp-compiler-dhbfs-8.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-dhbfs-8.toml benchmarks/pbqp-compiler-dhbfs-8.toml
```

## Restarts

`exact::Config::DFS_BAB_WDEG_EDAC_LUBY`, with the id
`pbqp.dfs_bab_wdeg_edac_luby` in run records, is `pbqp.dfs_bab_wdeg_edac`
restarted from the root on the Luby schedule (`exact::Strategy::LubyDfs`;
Luby, Sinclair & Zuckerman 1993). The i-th run ends once 100 × luby(i) of
its search nodes have failed, where luby is 1, 1, 2, 1, 1, 2, 4, … Counting
failed search nodes rather than time keeps runs deterministic. A restart
keeps the incumbent, which the value order tries first, and the dom/wdeg
weights and last conflict, so each run starts from what the earlier ones
learned. It drops everything else: each run covers the whole tree, and the
run that exhausts it proves the result on its own.

Proof mode logs each run like depth-first search. At a restart the proof
deletes the steps of the abandoned run's open nodes and keeps its solutions,
and the proof of a stopped solve concludes the root's lower bound.

It is a benchmark id for measuring restarts, not a registered algorithm. The
command line offers it as `--algorithm dfs-bab-wdeg-edac-luby`, so that
`just proof-check` can run it, and the bindings do not. Its manifests list
the same instances as `benchmarks/pbqp-gap.toml`, `pbqp-mid.toml` and
`pbqp-compiler.toml`:

```sh
just bench benchmarks/pbqp-gap-luby.toml > target/pbqp-gap-luby.jsonl
just bench benchmarks/pbqp-mid-luby.toml > target/pbqp-mid-luby.jsonl
just bench benchmarks/pbqp-compiler-luby.toml > target/pbqp-compiler-luby.jsonl
```

To measure how much restarts and hybrid best-first search depend on the
ordering, five more benchmark ids repeat EDAC search under LLVM's rule and
max degree: `pbqp.dfs_bab_max_degree_edac`, `pbqp.dfs_bab_edac_luby`,
`pbqp.dfs_bab_max_degree_edac_luby`, `pbqp.hbfs_edac` and
`pbqp.hbfs_max_degree_edac`. Run them with `just pbqp-study`; no manifest
names them.

## Alternating DAC orders at the root

`exact::Config::DFS_BAB_WDEG_EDAC_ALT` and `DFS_BAB_WDEG_FDAC_ALT`, with the
ids `pbqp.dfs_bab_wdeg_edac_alt` and `pbqp.dfs_bab_wdeg_fdac_alt` in run
records, are `pbqp.dfs_bab_wdeg_edac` and `pbqp.dfs_bab_wdeg_fdac` with a
stronger root (`exact::RootDac::Alternating`). Directional arc consistency
moves cost toward the earlier node of each edge, so its fixpoint depends on
the node order. After the root reaches its fixpoint, the solver propagates
again with the order reversed, then with the original order, and repeats
these rounds while a round raises the lower bound by more than 0.5%. Every
order's fixpoint is a valid lower bound, and the search below the root
keeps the original order on the reparameterised instance.

toulbar2 does the same before every search (`Solver::preprocessing`, which
calls `WCSP::setDACOrder` with the reversed and the original elimination
order), and no option turns it off. This is the main reason toulbar2's
plain-EDAC root is stronger than `pbqp.dfs_bab_wdeg_edac`'s. On the 14
instances of the persistency study with a nonzero root bound,
`pbqp.dfs_bab_wdeg_edac_alt`'s root equals or passes toulbar2's on six and
is at most 1.6% below it on the rest; the rest of the difference comes
from the order of cost moves within one propagation.

Proof mode logs the extra propagation like any other, so the proof needs
no new rules. `pbqp.dfs_bab_wdeg_edac_alt` is registered at preview. It
was measured against the default and not promoted: it proves the same
instances, but its median pairwise PAR2 is 1.07% higher.
[Its page](pbqp-dfs-bab-wdeg-edac-alt.md) has its measured results.
`pbqp.dfs_bab_wdeg_fdac_alt` is a benchmark id, not a registered algorithm.
Their gap manifests list the same instances as `benchmarks/pbqp-gap.toml`:

```sh
just bench benchmarks/pbqp-gap-edac-alt.toml > target/pbqp-gap-edac-alt.jsonl
just bench benchmarks/pbqp-gap-fdac-alt.toml > target/pbqp-gap-fdac-alt.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-edac-alt.toml benchmarks/pbqp-gap-fdac-alt.toml
```

## Dead-end elimination

`exact::Config::DFS_BAB_WDEG_EDAC_DEE` and `DFS_BAB_WDEG_EDAC_DEE_SNS`, with
the ids `pbqp.dfs_bab_wdeg_edac_dee` and `pbqp.dfs_bab_wdeg_edac_dee_sns` in
run records, are `pbqp.dfs_bab_wdeg_edac` with dead-end elimination
(`exact::Dee`; de Givry, Prestwich & O'Sullivan 2013). It removes an option b
of a node when another option a, its witness, is no worse in every completion
that could still beat the upper bound. On the reparametrised costs, a check of
a over b sums, over the node's edges, the most that a costs more than b with a
partner option that b can take below the top. If that sum plus a's unary cost
is at most b's unary cost, b goes, and so does every other option whose unary
cost is at least the most a can cost with any completion. The comparisons are
exact, with no tolerance. Dead-end elimination moves no cost, so the
certificate of a bound is unchanged.

`pbqp.dfs_bab_wdeg_edac_dee` checks each node's restricted pairs (DEEr, toulbar2's
DEE=1): the lowest option of least unary cost against the highest option of
greatest unary cost, both ways, repeated while a check removes an option. A
node is checked again when it or a neighbour changes: it loses an option,
cost moves between it and an edge, or an edge at it appears or goes. A rise
of the lower bound or a fall of the top wakes nothing. It runs as the last
propagation class, at the root and
after every decision. `pbqp.dfs_bab_wdeg_edac_dee_sns` also checks every pair
of every node once at the root, soft neighbourhood substitutability (toulbar2's
DEE=2), and only restricted pairs afterwards. toulbar2 repeats its root pass
until nothing changes; this one stops after one pass for each node. The text
form reaches the setting on any configuration as `dee=off`, `dee=restricted`
or `dee=sns`, for example `pbqp.dfs_bab_wdeg_edac_alt(dee=restricted)`.

Dead-end elimination keeps an optimum but not every optimal assignment, and a
removal does not survive a later decision that removes its witness. That is
still complete: each region of the search keeps its own minimum. On `f64`
costs a removal can lose at most the rounding error of the reparametrised
costs. toulbar2 takes its EAC support value as the witness; Campion keeps none
per node and takes the option of least unary cost, so node counts can differ
from toulbar2's. Proof mode logs each removal as a dominance step, a `red`
step under `strengthening_to_core` whose witness moves the node to the
witness option and each node that RI folded into it to its best response.
It refuses DEE with restarts, under HBFS, or with RII or RM, with
`ProofError::DeadEndElimination`.

Measured on 15 November 2026 at the uncommitted change on c96043e, on the M1
Max with the one-minute load between 600 and 700, so the times and PAR2 are
pending a quiet machine. All three ids prove the same 42 of the 43 pairwise
instances and the same 25 of the 30 compiler instances, with the same
results. On the instances all three prove:

| Track | Configuration | Nodes | Instructions retired |
|---|---|---:|---:|
| pairwise | `pbqp.dfs_bab_wdeg_edac` | 186,051 | 67.2 G |
| pairwise | `pbqp.dfs_bab_wdeg_edac_dee` | 184,719 | 71.7 G |
| pairwise | `pbqp.dfs_bab_wdeg_edac_dee_sns` | 181,388 | 68.3 G |
| compiler | each of the three | 25 | 50.6 G |

Dead-end elimination helps on the gap instances and grids, where it removes
up to 59% of the nodes (cap131: 580, 314 and 240 nodes; 1.86, 1.50 and 0.84 G
instructions). It costs up to 24% more instructions on the generated register
allocation instances, which hold most of the pairwise nodes. The compiler
instances that are proved are proved at the root, where it removes nothing
that matters. On the five that none proves, 20,000 nodes each cost 2.6% more
instructions with restricted pairs and 6.0% more with the root pass. The root
bound rises on 5 of the 73 instances (uniform-40-1 from −4944 to −4787) and
never falls.

Its manifests list the same instances as `benchmarks/pbqp-gap.toml`,
`pbqp-mid.toml` and `pbqp-compiler.toml`; `benchmarks/pbqp_study.py` derives
those of `pbqp.dfs_bab_wdeg_edac_dee_sns`:

```sh
just bench benchmarks/pbqp-gap-dee.toml > target/pbqp-gap-dee.jsonl
just bench benchmarks/pbqp-mid-dee.toml > target/pbqp-mid-dee.jsonl
just bench benchmarks/pbqp-compiler-dee.toml > target/pbqp-compiler-dee.jsonl
just pbqp-study run target/release/campion-bench target/pbqp-dee pbqp.dfs_bab_wdeg_edac pbqp.dfs_bab_wdeg_edac_dee pbqp.dfs_bab_wdeg_edac_dee_sns
just crosscheck-toulbar2 benchmarks/pbqp-gap-dee.toml benchmarks/pbqp-mid-dee.toml benchmarks/pbqp-compiler-dee.toml
```

## Virtual arc consistency

`exact::Config::DFS_BAB_WDEG_VAC_ROOT`, with the id `pbqp.dfs_bab_wdeg_vac_root`
in run records, is `pbqp.dfs_bab_wdeg_edac` with VACε at the root
(`exact::Vac::ROOT`; Cooper, de Givry, Sanchez, Schiex, Zytnicki & Werner 2010).
After the root reaches its EDAC fixpoint, VAC looks at the hard instance Bool_θ
that forbids every cost of at least θ. If arc consistency wipes out a node
there, it traces the wipe-out back to the costs that caused it and moves a
fraction of them towards that node, which raises the lower bound by up to θ
without changing the cost of any assignment. It tries up to 20 power-of-two
thresholds from the highest down, then 1. At each it stops after 5
consecutive gains each smaller than θ, or after 1,000 gains. EDAC then runs
to its fixpoint again, and VAC follows it, until a stage moves no cost or at
most 32 times. Below the root the search runs EDAC alone.

VAC moves fractions of costs. To keep them integral the solve rebuilds the
instance once with every cost multiplied by a scale K, 1000 by default, and
searches that. ε, the smallest step VAC takes, is then 1/K in the caller's
scale. Solution costs come from the original instance, and a scaled bound b
reports as ⌈b/K⌉ plus the offset. That rounding is sound because every
assignment of the scaled instance costs a multiple of K. The certificate
records K, and `Certificate::check` reads the original instance. EDAC is
unchanged by the scale, so the root bound is never below that of
`pbqp.dfs_bab_wdeg_edac`. The text form reaches the setting on any depth-first
configuration as `vac=off`, `vac=root:K`, or `vac=depth:D:K` for the depth
limit below, for example `pbqp.dfs_bab_wdeg_edac(vac=root:16)`.

The solve refuses VAC with `SolveError::ScaledCostRange` when a scaled cost,
or a sum of them, leaves the range the instance builder accepts, with
`SolveError::VacNeedsIntegerCosts` on `f64` costs, and with
`SolveError::UnsupportedVac` under HBFS and its parallel forms. Restarts
keep it.

Proof mode covers VAC. The proof works in the scaled space: it multiplies
the normalisation step by K, and each step that uses the incumbent adds K
times the last solution's bound, so it prunes at the scaled cutoff, with no
division in search. Only the root's lower bound is divided: the step adds
each literal axiom times the literal's reparametrised cost modulo K, which
makes every coefficient a multiple of K, and then divides by K, which proves
⌈c₀/K⌉. VeriPB's integers have no size limit, so every K that the solve
accepts gives a proof it can check. Proof mode refuses VAC together with RII
or RM with `ProofError::VirtualArcConsistency`, since the division does not
cover RII's triple literals.

Measured on 23 November 2026 at the uncommitted change on e92656a, on the M1
Max with the one-minute load between 31 and 154, so the times are pending a
quiet machine. It proves the same 8 gap, 16 mid-sized and 25 compiler
instances as `pbqp.dfs_bab_wdeg_edac`, with the same results. The root bound
rises on 13 of the 54 instances and never falls: on the grids, the uniform
and isel instances, cap131, example and CELAR7-SUB0 (from 0 to 10,004, against
10,001 for toulbar2 with VAC). Where it rises the tree shrinks, up to 88% on
example (915 to 110 nodes), except on CELAR7-SUB0, which takes 516 nodes
against 320. It adds nothing on CELAR6, the register allocation instances and
the compiler instances, which hold most of the nodes, so the totals barely
move. `.zdev/pbqp/background/propagation-and-bounds.md` §6 has the figures.

Its manifests list the same instances as `benchmarks/pbqp-gap.toml`,
`pbqp-mid.toml` and `pbqp-compiler.toml`:

```sh
just bench benchmarks/pbqp-gap-vac-root.toml > target/pbqp-gap-vac-root.jsonl
just bench benchmarks/pbqp-mid-vac-root.toml > target/pbqp-mid-vac-root.jsonl
just bench benchmarks/pbqp-compiler-vac-root.toml > target/pbqp-compiler-vac-root.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-vac-root.toml benchmarks/pbqp-mid-vac-root.toml benchmarks/pbqp-compiler-vac-root.toml
just toulbar2-reference benchmarks/pbqp-gap-vac-root.toml --configuration vac
```

### To a depth limit

`exact::Config::DFS_BAB_WDEG_VAC`, with the id `pbqp.dfs_bab_wdeg_vac`, also
runs VAC at the search nodes down to a depth limit (`exact::Vac::DEFAULT`,
depth 2 with K = 1000). The depth of a search node is the number of
decisions on its path after the assumptions, so the root is at depth 0 and
depth 0 is `pbqp.dfs_bab_wdeg_vac_root`. Under binary branching each
assignment and each removal counts, so depth 2 runs VAC at no more than 7
search nodes per run. A search node within the limit, once EDAC leaves it
stable, runs the same stages as the root. VAC moves costs only through the
kernel's trailed operations, so backtracking undoes them exactly, and the
search prunes when ⌈c₀/K⌉ reaches the incumbent, as at the root. Search nodes
below the limit run EDAC alone on the scaled instance. toulbar2's `vac`
option counts from 1, so depth D matches toulbar2's `vac` at D + 1. The text
form writes the limit as `vac=depth:D:K` with D at least 1, for example
`pbqp.dfs_bab_wdeg_edac(vac=depth:4:1000)`.

Measured on 23 November 2026 at the uncommitted change on df14ca9, on the M1
Max with the one-minute load between 10 and 160, so the times were measured
under load. Depths 2, 4 and 8 prove all 24 gap and mid-sized instances and
depth 16 one fewer; depth 2 has the lowest PAR2 score, about 14% below depth 4,
so it is the default. Deeper limits shrink some trees but cost more per
node. At depth 2 it proves the same 8 gap, 16 mid-sized and 25 compiler
instances as `pbqp.dfs_bab_wdeg_edac` and `pbqp.dfs_bab_wdeg_vac_root`, with
the same results and toulbar2 agreeing, and the same root bounds as
`pbqp.dfs_bab_wdeg_vac_root`. It cuts the gap set's nodes from 172,466
under root VAC to 143,799, almost all on CELAR6-SUB1, where root VAC changed
nothing, and shrinks the grid and example trees further (grid-9x9-1 183 to
95 nodes, example 110 to 71). Some register allocation instances grow, and
the times of all three configurations are equal within the load noise.
`.zdev/pbqp/background/propagation-and-bounds.md` §6 has the figures.

Its manifests list the same instances again:

```sh
just bench benchmarks/pbqp-gap-vac.toml > target/pbqp-gap-vac.jsonl
just bench benchmarks/pbqp-mid-vac.toml > target/pbqp-mid-vac.jsonl
just bench benchmarks/pbqp-compiler-vac.toml > target/pbqp-compiler-vac.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-vac.toml benchmarks/pbqp-mid-vac.toml benchmarks/pbqp-compiler-vac.toml
```

## LAP clique bound

`exact::Config::DFS_BAB_WDEG_EDAC_LAP`, with the id
`pbqp.dfs_bab_wdeg_edac_lap` in run records, is `pbqp.dfs_bab_wdeg_edac`
with the LAP clique bound (`Config::lap`, `lap=on` in portfolio text). Soft
arc consistencies cannot raise the bound on a register-allocation colouring
core: k nodes that interfere pairwise and share fewer than k registers must
spill, but every pair of them alone can be coloured. The bound counts that
spill by solving, per clique, a minimum-cost assignment of its nodes to its
registers or to spill. The command line runs it with `--algorithm
dfs-bab-wdeg-edac-lap`; the bindings do not offer it.

**Resources.** The bound reads cliques and registers from the instance's ∞
entries, summed over the edges of each node pair, not from register names.
Options joined by an ∞ entry that is the only ∞ in its row and its column
form fragments, by union-find. Within a clique, a fragment's live options
form a capacity-one resource when they lie at distinct nodes, number at
least two and are pairwise ∞. Every other option is unbounded spill for its
clique, whatever its ∞ entries: an ∞ pattern that fits no resource drops
constraints, which only weakens the bound.

**Cliques.** Once, at the stable root after EDAC and any root VAC, the
search builds one greedy clique per live node of the ∞ graph, grown through
the node's live ∞ neighbours by descending ∞ degree, then ascending id. It
then repeatedly takes the candidate, restricted to the nodes not yet taken,
with the largest positive gain, until none gains. The gain is the clique's
LAP value less its nodes' least residual unary costs. The cliques are
node-disjoint and stay fixed for the search. Below the root an eliminated
node keeps only its spill at cost 0.

**The bound.** A clique of k nodes and R resources is a k × (R + k)
assignment over the residual unary costs that the Δ state leaves: resource
columns, then a private spill column per node holding its least spill
residual. The slot, the sum of the cliques' LAP values, adds to c₀. It is a
lower bound because the cliques are node-disjoint, each resource's options
are pairwise ∞, and Δ leaves every residual cost non-negative. The slot
moves no cost. It is recomputed at the root and at every search node whose
propagation ends stable, after VAC. Each clique is re-solved from its last
result with the `campion-graph` assignment workspace, and its duals are
normalised to a feasible point, so the bound never rests on the re-solve. If
c₀ plus the slot reaches the pruning top, the node fails. Otherwise each
clique's forced-pair costs remove the options that the bound prices at the
top, the node propagates again, and c₀ plus the slot becomes the floor of
its branches. A Luby restart returns to the root's floor.

The root certificate holds each clique's nodes, resources and integral
duals, and `Certificate::check` confirms them from the instance. HBFS and
its parallel forms refuse the bound (`SolveError::UnsupportedCliqueBound`),
and so does proof mode (`ProofError::CliqueBound`). Its proof would need
clique at-most-one constraints derived from binary clauses that
tuple-encoded pairs lack, and the duals of each forced-pair removal, which
the forced-cost routine does not give.

**Measured.** On the compiler track at 60 s (`pbqp-compiler-lap.toml`, 24
November 2026, measured under load), the bound proves all 30 instances,
where `pbqp.dfs_bab_wdeg_edac` proves 25. It raises the roots of the other
five from 12, 24, 25, 151 and 23 to 21.00157, 78.00062, 59.04024, 1006.33942
and 26 (`pbqp-roots-lap.toml`), and proves them in 1, 1, 59, 3,809 and 408
nodes. The largest, sqlite3GenerateConstraintChecks, takes 9.6 s; there an
evaluation of its three cliques averages 23 µs, a forced-pair pass 112 µs,
the slot 5% of the run and the root selection 0.66 s. Where no clique gains,
as on all eight instances of `pbqp-gap-lap.toml`, the slot is empty and the
search is node for node that of `pbqp.dfs_bab_wdeg_edac`. Section 11 of
`.zdev/pbqp/background/toulbar2-gap.md` has the full results.

## Improving substitutions

`exact::Config::DFS_BAB_WDEG_EDAC_SUBST`, with the id
`pbqp.dfs_bab_wdeg_edac_subst` in run records, is `pbqp.dfs_bab_wdeg_edac`
with improving-substitution pruning at the root (`Config::subst`, `subst=on`
in portfolio text; Shekhovtsov, Swoboda & Savchynskyy, arXiv 1508.07902). The
command line runs it with `--algorithm dfs-bab-wdeg-edac-subst`; the bindings
do not offer it. Dead-end elimination removes an option that one witness
option of the same node dominates. This pass removes options that no single
witness dominates: it proves one map of all nodes at once.

**The map.** The pass works on the residual problem R of the stable root: the
nodes that no reduction eliminated, their live options and their
reparametrised costs. A test labelling y takes, per node, the incumbent's
option where it is live, otherwise the option of least reparametrised unary
cost, the lowest on a tie. Each node splits its live options into a kept set
K ∋ y and a substituted set Y, and the map p sends every option of Y to y
(the paper's class P^{2,y}). p is strictly improving when it lowers the cost
of every assignment it changes; then no optimum of R uses an option of Y, and
the pass removes Y.

**The difference problem.** g has R's nodes, options and edges, with g(x) =
R(x) − R(p(x)). The reduced problem ḡ of the paper's Def 6.1 is zero on
K × K, takes the least of g over the kept side on K × Y and Y × K, and the
least of that sum and g on Y × Y; every entry is at most g's, so a bound on ḡ
bounds g. ḡ becomes an instance of its own, and a separate search state runs
the search's soft arc consistency on it, then on i64 VACε scaled by 1000.
Starting from K = {y}, each round moves to K every option of Y that an
assignment of zero reparametrised cost could use, the arc-consistent closure
of the zero options and pairs (the paper's active options, Def 5.1). If Y has
no active option and the bound B is negative, it moves the options whose
reparametrised cost is at most −B instead. When no option moves, every
assignment that p changes costs more on ḡ than 0, so p is strictly improving.
VAC alone would not do: it ensures the closure is non-empty, not that every
option of zero cost lies in it. VACε does not give the relative-interior dual
that the paper's maximality result needs, so the pass may keep options that
the paper's method removes.

**Infinite costs and rounding.** A finite pair whose image under p is ∞ would
send a feasible assignment to an infeasible one, so before each round the
pass moves both its substituted options to K. On i64 every difference of two
non-negative costs is exact, a saturating sum Δ + Δ is capped by g, and the
bound test forms no other sum. On f64 the pass runs with EDAC only and
without a certificate, and its comparisons round as dead-end elimination's
do.

**When, and what it keeps.** It runs once, at the stable root after EDAC, any
check of every pair of options and any VAC, then propagates to the fixpoint,
before the LAP clique bound. It checks the time and node budget before each
round and removes nothing once the budget is spent. It keeps every assignment
of least cost within the current domains. Its removals are not logical consequences, as dead-end
elimination's are not.

**The certificate.** On i64 the pass builds a crate-internal certificate: the
root certificate before the pass, the nodes of R, y, Y and the difference
state's own certificate. Its check reads only the instance. It rebuilds R from
the base certificate's reparametrisation, accepting an eliminated region only
when it is a tree attached to R at one node or not attached at all, checks
the closure of Y, rebuilds ḡ and confirms independently, in i128, that it is
at most g, then checks the dual: with it, every substituted option either
costs more than 0, or the bound is non-negative and the option lies outside
the closure. Tests check it; it is not part of the public results.

**Refusals.** HBFS and its parallel forms refuse the pass with
`SolveError::UnsupportedSubstitution`, and proof mode with
`ProofError::Substitution`, before writing anything. No `red` proof was
written. One would need extension variables for the images of the
simultaneous map, since a VeriPB witness maps a literal only to a literal or
a constant; best-response constants for the regions RI folded into a node,
which here depend on the image of a neighbour's option; and the difference
dual as a `pol` over the difference problem's marginals.

**Measured.** On 24 November 2026 (measured under load), against
`pbqp.dfs_bab_wdeg_edac_dee` on the same manifests at 60 s, the pass removes
288, 126 and 3,518 options beyond the EDAC root on the gap, mid and compiler
tracks, where dead-end elimination removes 206, 43 and 8,235. On the
instances both prove, the search takes 173,031 nodes against 165,730 on the
gap track, 166,269 against 183,263 on the mid track and 25 against 25 on the
compiler track. The pass takes at most 164 ms (CELAR6-SUB1) on the gap
track, 5 ms on the mid track and 528 ms (sqlite3GenerateConstraintChecks) on
the compiler track. Its duals are weaker than converged TRW-S: on three
ProteinDesign instances it removes 0, 51 and 22 options, where Shekhovtsov's
part_opt removes 315, 372 and 9 beyond the root. On ProteinFolding 2BE6 it
spends the whole budget in 218 rounds and removes nothing. Section 6 of
`.zdev/pbqp/background/persistency-measure.md` has the full results.

```sh
just bench benchmarks/pbqp-gap-subst.toml > target/pbqp-gap-subst.jsonl
just bench benchmarks/pbqp-mid-subst.toml > target/pbqp-mid-subst.jsonl
just bench benchmarks/pbqp-compiler-subst.toml > target/pbqp-compiler-subst.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-subst.toml benchmarks/pbqp-mid-subst.toml benchmarks/pbqp-compiler-subst.toml
```

## Bucket elimination at the root

`exact::Config::DFS_BAB_WDEG_EDAC_BE`, with the id `pbqp.dfs_bab_wdeg_edac_be`
in run records, is `pbqp.dfs_bab_wdeg_edac` that solves a narrow root by
bucket elimination instead of searching it (`Config::bucket_elimination`,
`be=on` in portfolio text; Dechter 1999, Bertelè and Brioschi 1972). The
command line runs it with `--algorithm dfs-bab-wdeg-edac-be`; the bindings do
not offer it.

**The problem.** At the stable root, after EDAC, any check of every pair of
options, any VAC, improving substitutions and the LAP clique bound, the pass
reads the residual problem R: the nodes that no reduction eliminated, their
live options and their reparametrised costs. The least cost of R plus the
root's lower bound c₀ is the least cost of the instance within the root's
domains, and the reductions' back-propagation extends an optimum of R to the
whole instance. Nodes with one live option are conditioned out first.

**The order and the gate.** The pass takes campion-graph's min-fill
elimination order of R's interaction graph, ties to the lowest node. The bag
of a node is the node and its neighbours later in the order; the rest of the
bag is its separator, and the message the node sends holds one cost per
combination of its separator's options. The width measure is μ = max over
nodes of Σ log₂ d over the separator. The pass runs only when every message
holds at most 2²⁰ costs and the bag tuples it visits, Σ over nodes of the
product of the bag's domain sizes, number at most 2²⁴. The gate computes both
exactly, in saturating u64, from R's shape before it copies any cost. At 8
bytes a cost, the largest message takes 8 MiB. A branching node has at least
two options, so the messages together hold at most 2²³ costs, 64 MiB, kept
until the pass recovers the solution.

**Elimination and recovery.** Each node, in order, adds the tables in its
bucket and minimises out its own option; the message goes to the bucket of the
earliest node of its scope, or to the scalar when the scope is empty. The
scalar is the least cost of R. Recovery runs in the reverse order and takes, at
each node, the option of least bucket cost given the later choices, the lowest
on a tie (D18), adding the same terms in the same order. On i64 every live
reparametrised cost is non-negative, so a saturating sum never turns ∞
finite. The reported cost is the checker's price of the recovered solution.
On f64 sums and minima round, and the result is not certified.

**What the search does.** A narrow root ends the search at once: an optimum
of R below the incumbent becomes a leaf, otherwise the root fails, and the
search counts one node. A root above the threshold, or one where no node
branches, searches as `pbqp.dfs_bab_wdeg_edac` does, with the same events,
nodes and results. The pass checks the time limit and any observer stop
before each bucket and every 2¹⁶ tuples; if one fires, it drops its tables and
the search goes on as the default would, so the limit then stops it at its
next check. The pass counts no search nodes of its own. The root is the
first, so a node limit of one is reached before the pass starts: it stops at
its first check and the solve matches the default. A limit of two or more
lets it finish, so it can prove an optimum that the default would not reach
within the limit. Restarts begin at the stable root
again without rerunning the pass.

**The certificate.** On i64 the certificate stays the root's Δ-certificate of
c₀. It bounds every assignment within the root's domains, but it does not
prove that the eliminated optimum is least: that rests on the exactness of
the elimination, which nothing outside the solver checks.

**Refusals.** HBFS and its parallel forms refuse the pass with
`SolveError::UnsupportedBucketElimination`, and proof mode with
`ProofError::BucketElimination`, before writing anything. A VeriPB proof
would derive, per bucket, one lower bound per message entry over the
separator's literals, and that derivation was not completed.

**Measured.** On 24 November 2026 (measured under load), against
`pbqp.dfs_bab_wdeg_edac` on the same manifests at 60 s, the pass ran on 2 of
the 8 gap instances (warehouse, example), 8 of the 16 mid instances and none
of the 30 compiler instances. On the rest the root does not branch (2, 2 and
25 instances) or R is too wide (4, 6 and 5). The default proves each of the
ten narrow instances too, in at most 2,366 nodes and 0.037 s (regalloc-20-1);
the pass proves them at the root, in 0.031 s against 0.020 s on the gap track
and 0.163 s against 0.055 s on the mid track, and its elimination takes at
most 51 ms. Both prove the same 49 instances with the same optima, which
toulbar2 confirms; neither proves the other five compiler instances. μ ranges
from 3.6 to 317.6 bits, median 23.8; CELAR6-SUB1, the slowest gap instance,
has 49.1. The gate takes at most 75 ms (sqlite3GenerateConstraintChecks.0),
11 ms on BZ2_compressBlock.2 and under 3 ms elsewhere.

```sh
just bench benchmarks/pbqp-gap-be.toml > target/pbqp-gap-be.jsonl
just bench benchmarks/pbqp-mid-be.toml > target/pbqp-mid-be.jsonl
just bench benchmarks/pbqp-compiler-be.toml > target/pbqp-compiler-be.jsonl
just bench benchmarks/pbqp-gap-wdeg-edac.toml > target/pbqp-gap-wdeg-edac.jsonl
just bench benchmarks/pbqp-mid-wdeg-edac.toml > target/pbqp-mid-wdeg-edac.jsonl
just bench benchmarks/pbqp-compiler-wdeg-edac.toml > target/pbqp-compiler-wdeg-edac.jsonl
just crosscheck-toulbar2 benchmarks/pbqp-gap-be.toml benchmarks/pbqp-mid-be.toml benchmarks/pbqp-compiler-be.toml
```

## Local-search seed and primal workers

`exact::Config::DFS_BAB_WDEG_EDAC_LS`, with the id
`pbqp.dfs_bab_wdeg_edac_ls` in run records, is `pbqp.dfs_bab_wdeg_edac`
with a local-search seed (`exact::LocalSearchSeed`). Before the root, RN's
solution is improved by descent (`pbqp.ls_descent`) within 10,000 moves,
with its generator seeded with 0. Each improving solution that satisfies
the assumptions goes to the incumbent, so branch and bound starts with the
cheapest as its cutoff. The seed stops early if the solve must stop, and it
does not run when RN settles the instance or a warm start is given. In
portfolio text the setting is `ls=descent:MOVES`, `ls=tabu:MOVES` or
`ls=none`. Proof mode logs each seed solution with `soli`, like RN's, and
VeriPB accepts the proofs.

A portfolio can also list primal workers: `pbqp.ls_descent`,
`pbqp.ls_tabu`, `pbqp.lns` and `pbqp.fusion`, each taking only `seed=N` and
`threads=T`. They run until the solve stops and share the incumbent. They
offer each solution they find, and they adopt the incumbent's solution when
it is new: descent at each restart, LNS before each repair, and fusion into
its pool before each fusion. They never prove anything, so a list that would
select a primal worker first is refused, and the solve ends when its last
exact worker finishes. The repairs of LNS and fusion count towards the
summed node limit; local-search moves do not. `exact::Portfolio::primal`,
the benchmark id `pbqp.portfolio_primal`, is `pbqp.dfs_bab_wdeg_edac` with
`pbqp.lns`, `pbqp.ls_descent` and `pbqp.fusion`.

Both are benchmark ids and are registered at experimental. The command line
offers the seeded configuration as `--algorithm dfs-bab-wdeg-edac-ls`, so
that `just proof-check` can run it. The bindings offer neither. Their
manifests list the instances of `benchmarks/pbqp-gap.toml` and
`pbqp-compiler.toml`:

```sh
just bench benchmarks/pbqp-gap-ls-seed.toml > target/pbqp-gap-ls-seed.jsonl
just bench benchmarks/pbqp-compiler-ls-seed.toml > target/pbqp-compiler-ls-seed.jsonl
just bench benchmarks/pbqp-gap-portfolio-primal-4.toml > target/pbqp-gap-portfolio-primal-4.jsonl
just bench benchmarks/pbqp-compiler-portfolio-primal-4.toml > target/pbqp-compiler-portfolio-primal-4.jsonl
```

In the first measurements, taken under heavy load, the seed cut the gap
set's nodes from 173,107 to 130,210 and found a cheaper solution on one
unproved compiler entry. It also added a descent of about 0.6 s to a compiler
entry that RN already solves. The primal portfolio could finish later than
its exact worker, because the primal workers' set-up cannot be interrupted.
The figures and the method are in "Measured primal workers (pbqp-076)" in
`.zdev/pbqp/background/primal-and-proofs.md`.

## Shared closed regions

A portfolio can share the regions that its workers close
(`exact::Portfolio::with_shared_regions`, the prefix `share=on;` in
portfolio text, as in `share=on; pbqp.dfs_bab_wdeg_edac, pbqp.hbfs_wdeg_edac`).
`exact::Portfolio::default`, the benchmark id `pbqp.portfolio`, shares; a
list built with `Portfolio::new` or parsed without the prefix does not, and
the prefix prints only when sharing is on. A DFS or Luby worker without
dead-end elimination or improving substitutions publishes each `Assign`
branch on its root's right spine that closes with nothing abandoned below
it: the node, the option and the incumbent's cost as the guard. Since the
worker pruned only with bounds at least the incumbent's and offered every
solution first, no solution with that option costs less than the guard.
Every DFS, Luby and HBFS worker of the solve then removes that option as a
restriction of its state when it next propagates below its root or
restarts, provided the guard is at least the bound it prunes with. The state
imposes its restrictions again after every undo and replay, and refuses a
bound above the least guard. A removed region holds nothing cheaper than the
incumbent, so proofs and lower bounds hold as for pruned regions. Parallel
HBFS, deterministic parallel HBFS and proof mode share nothing, and a
portfolio of one thread never makes a board.
