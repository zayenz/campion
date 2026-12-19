# Maximum clique

Maturity: preview. The module is `campion_clique::max_clique`, reached through the facade
as `campion::clique::max_clique`, and its id in run records is `clique.max_clique`. Python
reaches it as `campion.clique.max_clique`, and C++ as `campion::clique::max_clique`.

## What it does

`max_clique::solve` takes a `campion_graph::Graph` and `campion_core::Limits` and returns a
`Report` whose solution is a maximum clique: its nodes in ascending order, with their
number as the cost, which the solver maximises. Self-loops and parallel edges are inert.
A finished solve is `Optimal`.

## The algorithm

A branch and bound with greedy colouring bounds over bitsets, in the style of MCS and
BBMC, as the rustdoc of `max_clique` describes in full:

1. The greedy clique of `campion_graph::colouring::greedy_clique` is the first incumbent,
   and the colours of a DSATUR colouring bound the largest clique from above. When the two
   meet, the incumbent is optimal and no search is needed.
2. A clique of more than k nodes lies in the k-core, so nodes whose core number is below
   the incumbent's size are dropped. The rest are numbered in the reverse of a
   smallest-last order, as in MCS and BBMC, and copied into a `BitGraph`. That order
   removes the nodes one at a time, each time a node with the fewest neighbours left and
   the lowest id among equals, as Prosser's minimum-width order does, and the search
   numbers the last node removed first.
3. At each search node the candidates, the nodes joined to the whole current clique, are
   coloured greedily as BBMC does. A candidate of colour c and the candidates before it
   hold no clique of more than c nodes.
4. Candidates are taken from the highest colour down. Each joins the clique, the search
   continues among its neighbours, and then it leaves the candidates. A branch stops at the
   first candidate whose colour, added to the clique's size, cannot beat the incumbent.

The recolouring step of MCS (Re-NUMBER) is left out: on the challenge instances as a whole
it costs more time than it saves, as [MCS recolouring](#mcs-recolouring) below reports.

## Limits

Each search node is one step. Before it, the solver stops if `Limits` are reached, and
then counts it in `statistics.nodes`. A stopped solve is `Feasible` with the best clique so
far. The greedy clique is always there, so the outcome is never `Unknown`. The
solve is deterministic, so a node limit of N stops after exactly N search nodes at the same
point on every run; a time limit may stop it at a different point. A graph that the
initial bound settles visits no search node and is optimal under any limit.

A stopped solve's bound is the number of colours of the initial DSATUR colouring, an upper
bound on every clique, and its witness is that `campion_graph::colouring::Colouring`: a
proper colouring with k colours proves that no clique has more than k nodes. The solver has
computed it before the search, so the bound costs nothing extra. An optimal solve that the
colouring settles has the colouring as its witness too, and one that the search finishes
has none. The run record keeps the witness as each node's colour.

## The bound without a search

`max_clique::bound` takes a `Graph` and returns the same bound and colouring without
searching, as a `campion_core::Bound` whose witness is the `Colouring`. It suits a caller
that prunes an outer search by the largest clique a graph could hold, or screens instances
before solving them. It costs one DSATUR colouring, O(n log n + m) time for n nodes and m
edges, and it bounds the clique number from above: no clique has more nodes than the
colouring has colours.

## Proof logging

With the `proof` feature of `campion-clique`, `campion_clique::proof::solve` runs the same
search and also writes the OPB model of the graph and a VeriPB proof of the result,
following Gocht, McCreesh and Nordström. Only maximum clique has proofs: the other two
problems return `ProofError::Unsupported`. The model has a variable `x{v}` per node, a
constraint per non-adjacent pair and the objective minus the clique size, so a clique of k
nodes appears as `-k`. A finished solve concludes `BOUNDS -k : id -k`, which proves it
optimal. A stopped solve concludes `BOUNDS -c : id -k`, where c is the number of colours of
the [initial colouring](#limits), so the proof certifies the bound that the solver reports.
The rustdoc of `proof` gives the model and the proof steps.

Proof logging is opt-in because it is slow: Gocht et al. report mean slowdowns of 28.6 to
298.9 times. The facade does not turn the feature on, so depend on `campion-clique` with
`features = ["proof"]`, or pass `--opb` and `--proof` on the command line, below.
`just veripb` installs the pinned VeriPB and checks the crate's proofs with it.

## Checking a result

`campion_clique::Instance` implements `campion_core::SolutionChecker`. For
`Problem::MaxClique` the checker confirms from the graph alone that the nodes are distinct,
in range and pairwise adjacent, and that the cost is their number. It shares no code with
the solver. `campion_graph::colouring::Instance::check_colouring` confirms the colouring
witness of a bound from the graph alone, and the bound is then its colour count.

## The oracle

`campion_clique::brute_force` tries every set of nodes of graphs of at most 32 nodes. Its
registry entry is `clique.brute_force`. Tests compare the solver with it on G(n, p) graphs
of 1 to 16 nodes at edge densities from 0 to 100%, check that node limits stop the search
at the same point on every run, and check, as a property test, that renaming the nodes
keeps the optimum. The proof tests check the model and the proof steps, and the VeriPB
tests, which `just veripb` runs, check that VeriPB accepts the proofs of finished and
stopped solves.

## Command line

```sh
cargo run --release -p campion-cli -- clique solve crates/campion-clique/tests/fixtures/two-triangles.dimacs
```

```text
status: Optimal
cost: 3
assignment: 0 1 2
```

The command reads DIMACS `p edge` and `p col` files and PACE `.gr` files by their `p`
line, compressed or not, and the assignment counts nodes from zero. Branch and bound is
the default. Use `--algorithm brute-force` for the exhaustive oracle on graphs of
at most 32 nodes. Earlier versions defaulted to brute force, so an invocation that relied
on that default now needs `--algorithm brute-force`.

`--time-limit SECONDS` stops the solve with the best clique so far, and
`--opb model.opb --proof proof.pbp` writes the model and the proof. `--json` prints the run
record instead.

## Rust

Depend on `campion-clique`, or on the facade, whose default `clique` feature includes it.

```rust
use campion_clique::max_clique::solve;
use campion_clique::{Instance, Problem};
use campion_core::{Limits, Outcome, SolutionChecker};
use campion_graph::{Graph, NodeId};

// A triangle 0, 1, 2 with a pendant node 3 on node 2.
let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
let report = solve(&graph, Limits::default());

let Outcome::Optimal { solution: clique, .. } = report.outcome else { unreachable!() };
assert_eq!(clique.assignment(), &[NodeId::new(0), NodeId::new(1), NodeId::new(2)]);
assert_eq!(Instance::new(&graph, Problem::MaxClique).check(&clique), Ok(()));
```

## Python

`campion.clique.max_clique` takes a `campion.graph.Graph` directly. This is the instance of
the Rust example:

```python
from campion import clique, graph

# A triangle 0, 1, 2 with a pendant node 3 on node 2.
triangle = graph.Graph(4, [0, 1, 2, 2], [1, 2, 0, 3])

result = clique.max_clique(triangle)
print(result.status, result.nodes)
```

```text
Status.Optimal [0 1 2]
```

The result's `nodes` are a read-only `int64` array of node ids in ascending order, counting
from zero, and match Rust's exactly. The keyword arguments `time_limit`, in seconds, and
`node_limit` are the `Limits` above: a stopped solve is `Status.Feasible` with the best
clique so far, and `statistics.nodes` counts the search nodes. A negative, NaN or infinite
time limit raises `ValueError`, and a negative node limit `OverflowError`. Python writes no
proofs, and has no checker. The solve releases the GIL and runs until it finishes or a limit
stops it.

## C++

`campion::clique::max_clique` takes the `Graph` of `campion/graph` directly, with an
optional time limit in seconds and an optional node limit. This is the instance of the Rust
example:

```cpp
#include <campion/clique/Outcome.hpp>
#include <campion/clique/free_functions.hpp>
#include <campion/graph/Graph.hpp>

namespace clique = campion::clique;
namespace graph = campion::graph;

// A triangle 0, 1, 2 with a pendant node 3 on node 2.
const std::array<uint32_t, 4> sources{0, 1, 2, 2};
const std::array<uint32_t, 4> targets{1, 2, 0, 3};

auto triangle = graph::Graph::create(4, sources, targets).ok().value();
auto outcome = clique::max_clique(*triangle, std::nullopt, std::nullopt).ok().value();
// outcome->status() is Status::Optimal, and outcome->nodes() holds 0, 1 and 2.
```

The outcome's `nodes()` are `uint32_t` node ids in ascending order, counting from zero, and
match Rust's exactly; the span stays valid while the outcome lives. The time limit and the
node limit are the `Limits` above, with `std::nullopt` for none: a stopped solve has the
status `Status::Feasible` with the best clique so far, and `statistics().nodes` counts the
search nodes and `statistics().elapsed` the seconds. A solve is never infeasible or
unknown.

Each refusal is an error result rather than an exception, a `clique::SolveError`:
`InvalidTimeLimit` for a negative, NaN or infinite time limit, and `Panic` for a bug. C++
writes no proofs, and has no checker, so to check a result, use the Rust one.

## Measured results

These figures come from `benchmarks/clique-max-clique.toml`, 31 DIMACS instances with
known clique numbers and a 60-second time limit. They were measured on `32725e0` with
the smallest-last order applied, on an Apple M1 Max with 10
logical cores and 64 GiB of memory, running macOS, from one run of each instance. Other
work kept the machine very heavily loaded, with load averages of 417 before the run and
453 after it. At load averages near 20, a test build of the same search took under 1.4
seconds for `p_hat300-3`, against 10.2 here. The search node counts do not depend on the
load. To reproduce them, run this from a clean checkout. The output is evidence, so it is
not committed.

```sh
just bench benchmarks/clique-max-clique.toml > target/clique-max-clique.jsonl
```

| Instance | Clique number | Search nodes | Seconds |
|---|---:|---:|---:|
| `brock200_1` | 21 | 301,690 | 2.74 |
| `brock200_2` | 12 | 3,777 | 0.007 |
| `brock200_3` | 15 | 13,404 | 0.233 |
| `brock200_4` | 17 | 53,307 | 0.502 |
| `c-fat200-1` | 12 | 4 | 0.021 |
| `c-fat200-2` | 24 | 0 | 0.0003 |
| `c-fat200-5` | 58 | 27 | 0.002 |
| `c-fat500-1` | 14 | 0 | 0.0005 |
| `c-fat500-10` | 126 | 0 | 0.022 |
| `hamming6-2` | 32 | 0 | 0.0002 |
| `hamming6-4` | 4 | 109 | 0.0002 |
| `hamming8-2` | 128 | 0 | 0.003 |
| `hamming8-4` | 16 | 18,105 | 0.136 |
| `johnson8-2-4` | 4 | 24 | under 0.0001 |
| `johnson8-4-4` | 14 | 168 | 0.053 |
| `johnson16-2-4` | 8 | 365,683 | 0.826 |
| `keller4` | 11 | 11,587 | 0.024 |
| `MANN_a9` | 16 | 60 | 0.027 |
| `MANN_a27` | 126 | 37,904 | 2.09 |
| `p_hat300-1` | 8 | 1,552 | 0.025 |
| `p_hat300-2` | 25 | 3,298 | 0.014 |
| `p_hat300-3` | 36 | 486,873 | 10.2 |
| `p_hat500-1` | 9 | 9,404 | 0.151 |
| `san200_0.7_1` | 30 | 2,541 | 0.091 |
| `san200_0.7_2` | 18 | 438 | 0.004 |
| `san200_0.9_1` | 70 | 71 | 0.005 |
| `san200_0.9_2` | 60 | 25,992 | 0.783 |
| `san200_0.9_3` | 44 | 12,183 | 0.335 |
| `san400_0.5_1` | 13 | 2,931 | 0.145 |
| `san400_0.7_1` | 40 | 662,718 | 20.4 |
| `sanr200_0.7` | 18 | 175,485 | 2.23 |

All 31 runs finished `Optimal` with the known clique number and no contradiction. A run
with no search nodes was settled by the initial colouring bound.

The node counts are close to those of BBMC with a minimum-width order in Table 4 of
Prosser's study, which reports thousands of nodes: 301,690 against 301 thousand for
`brock200_1`, 486,873 against 488 thousand for `p_hat300-3` and 662,718 against 662
thousand for `san400_0.7_1`. The degeneracy order that the search used before needed
1,771,026 nodes on `brock200_1` and 17,239,590 on `san200_0.9_2`, which now takes 25,992.
It did better on a few instances, such as `san400_0.7_1` with 234,049 nodes.

The reference subset is `brock200_2`, `c-fat200-1`, `hamming6-4`, `johnson8-4-4`,
`keller4`, `MANN_a9`, `p_hat300-1` and `san200_0.7_2`: one instance of each generator
family, each finished `Optimal` in under half a second.

### Challenge instances

`benchmarks/clique-max-clique-challenge.toml` holds five more DIMACS instances with known
clique numbers and the same 60-second limit, on which the solver stops at the limit. Until
the search numbered its nodes by a smallest-last order, the set held `MANN_a27`,
`p_hat300-3` and `san200_0.9_1` to `san200_0.9_3`. Those now finish in at most 486,873
search nodes, so they moved to the manifest above.

The current five were chosen by search nodes, which do not depend on the machine's load.
BBMC with a minimum-width order needs 132.8, 178.5, 101.6 and 216.5 million nodes for
`brock400_1`, `brock400_2`, `brock400_3` and `p_hat700-3` in Table 4 of Prosser's study,
and does not finish `san400_0.9_1`. A test build of this solver had not finished
`brock400_1` or `san400_0.9_1` after 60 million nodes. A 60-second run on an idle machine
searches at most about 90 million nodes.

These figures were measured at the same commit and on the same machine as the table above,
from one run of each instance, with load averages of about 467 before and after the run.
At load averages of 17 to 35, the test build searched `brock400_1` at about 460,000 nodes
a second, nearly four times the rate here.

```sh
just bench benchmarks/clique-max-clique-challenge.toml > target/clique-max-clique-challenge.jsonl
```

| Instance | Clique number | Status | Size found | Upper bound | Search nodes | Seconds |
|---|---:|---|---:|---:|---:|---:|
| `brock400_1` | 27 | Feasible | 24 | 92 | 7,143,763 | 60.0 |
| `brock400_2` | 29 | Feasible | 24 | 93 | 7,565,611 | 60.0 |
| `brock400_3` | 31 | Feasible | 24 | 94 | 6,542,142 | 60.0 |
| `p_hat700-3` | 62 | Feasible | 56 | 139 | 2,601,098 | 60.0 |
| `san400_0.9_1` | 100 | Feasible | 53 | 136 | 5,937,122 | 60.0 |

No line reports a contradiction, and the solver stopped below the optimum on all five. A
stopped solve's bound is that of the [initial colouring](#limits), which the search does not
tighten.

## Where search and proof time go

These measurements were taken before any change to the colouring. They show how much of a
proof-logged solve the proof takes, how often a proof repeats the derivation of a colour
class, what the search spends on copying sets of candidates, and whether the recolouring
step of MCS pays for itself.

The runs used the default release profile, rustc 1.98.1 and the machine of the tables above.
They were built from `f42d2f4` with an uncommitted measurement program added, which solves a
graph with an optional node limit and writes the proof to a file, to a pipe or nowhere. The
recolouring and buffer-reuse builds below also carry uncommitted changes to the solver. Other
work kept the machine at one-minute load averages of 260 to 690 throughout. Under that load
wall time says little, so the primary figures are search nodes, which do not depend on the
load, and instructions retired as `/usr/bin/time -l` reports them. CPU cycles and user CPU
time are secondary. A cost per search node is the difference between runs stopped after N and 2N
nodes, divided by N, which cancels reading and setup; it is the median of three such pairs.

### Proof logging on G(500, 0.5)

The graph is `campion_clique::generators::gnp(500, 50, 500)`. An earlier measurement on a
G(500, 0.5) graph took 1.9 seconds without a proof and 13.6 with one, wrote a proof of 688 MB
and needed 71 seconds of VeriPB. Its seed was not recorded and the search order has changed
since, so the figures here replace those rather than repeat them. The search visits 950,772
nodes and proves the clique number 13.

| Run | Instructions | User CPU seconds | Wall seconds |
|---|---:|---:|---:|
| Solve without a proof | 11.8 billion | 1.35 | 7.1 to 8.8 |
| Solve, proof formatted and discarded | 90.7 billion | 9.2 | 72.7 to 94.8 |
| Solve, proof written to a file | 92.7 billion | 9.2, and 0.6 system | 82.8 |
| VeriPB 3.0.2 checks the proof | 421 billion | 58.2 | 424.6 |

The first two rows are the median of three runs, the others are one run each. Formatting
the proof costs 6.7 times the instructions of the search itself, and writing it to disk
adds 2 billion instructions and 0.6 seconds of system time. VeriPB accepts the proof
(`VERIFIED BOUNDS -13 <= obj <= -13`) with 36 times the instructions of the search and a
peak of 509 MB of memory. In an xctrace Time Profiler run of the solve that formats the
proof, the proof log takes 84% of the samples: 63% go to building the derivation of each
colour class's at-most-one, 9.7% to summing them into a prune's bound, 7.0% to mapping a
prune's candidates back to graph nodes and writing its `pol` line, and 4.2% to the clause
of a closed search node.

The proof has 444 MB in 2,852,315 lines. Each prune writes one `pol` line, 950,766 lines
and 87% of the bytes, which sums the at-most-one of every colour class left. Each closed
search node writes one `rup` line, 8% of the bytes, and one `del` line, 5%.

### Repeated colour classes

A class of one node enters a prune's sum as a literal axiom and a class of two nodes as its
non-edge, so neither has a derivation that a cache could share. A class of k nodes from 3
up is derived from its k(k − 1)/2 non-edges, and the same class always gets the same
derivation text. A script read each proof as it was written and counted the derivations of
classes of three or more nodes by their text. For the five challenge instances, the solve
ran for 30 seconds and wrote its proof to a pipe that the script read, so these cover only
the start of each search, and where it stops depends on the wall clock; read the shares
rather than the counts there.

| Graph | Search nodes | Classes of 3 or more nodes | Distinct | Repeated | Proof bytes in repeats | Saved by a cache |
|---|---:|---:|---:|---:|---:|---:|
| G(500, 0.5), seed 500 | 950,772 | 5,840,861 | 3,323,340 | 43.1% | 26.2% | 20.5% |
| G(500, 0.5), seed 501 | 942,096 | 5,742,946 | 3,286,757 | 42.8% | 26.1% | 20.5% |
| G(500, 0.5), seed 502 | 951,073 | 5,855,768 | 3,402,358 | 41.9% | 25.4% | 20.0% |
| `brock400_1`, 30 s | 142,778 | 880,171 | 16,774 | 98.1% | 54.6% | 39.1% |
| `brock400_2`, 30 s | 110,736 | 755,395 | 19,506 | 97.4% | 56.9% | 41.0% |
| `brock400_3`, 30 s | 83,290 | 511,605 | 12,139 | 97.6% | 54.0% | 38.6% |
| `p_hat700-3`, 30 s | 30,025 | 799,725 | 46,172 | 94.2% | 73.5% | 56.0% |
| `san400_0.9_1`, 30 s | 38,889 | 435,974 | 153 | 100.0% | 53.2% | 39.5% |

No prune repeats a class within its own line, since the classes of one colouring are
disjoint, so every repeat comes from an earlier prune. A class repeats at most 294 times in
the seed-500 proof and up to 38,823 times on `san400_0.9_1`. The last column assumes a cache
that derives each class once and refers to it later by its constraint id, at the cost of
the id's digits and a ` + `; it would shrink the G(500, 0.5) proofs by a fifth and the early
challenge proofs by 39 to 56%.

### Copies per search node

`colour_classes` copies the candidates once and the uncoloured candidates once per colour,
and the list of coloured candidates grows by reallocation. `expand` copies the candidates
once for each child. A counting build gives these per search node, over a whole solve of
G(500, 0.5) and the first million nodes of three challenge instances:

| Graph | Words per set | Candidates | Colours | Allocations |
|---|---:|---:|---:|---:|
| G(500, 0.5), seed 500 | 8 | 29.1 | 8.95 | 15.2 |
| `brock400_1` | 7 | 38.7 | 16.0 | 22.8 |
| `p_hat700-3` | 11 | 121.3 | 48.0 | 56.3 |
| `san400_0.9_1` | 7 | 78.2 | 36.0 | 43.9 |

A set has at most the number of words shown, one bit per node that the search keeps. In
xctrace Time Profiler runs of a build with line tables, where `colour_classes` is kept out
of line (its instructions stay within 2% of the normal build), the self samples of a solve
without a proof split as follows. Allocation and copying counts samples in `malloc`, `free`, `memmove` and the
allocator's own calls, attributed to the function that called them; reading and setup
covers reading the file, the colouring bound and the search order.

| Graph | Samples | Colouring | Allocation and copying in `colour_classes` | Allocation and copying in `expand` | Other search | Reading and setup |
|---|---:|---:|---:|---:|---:|---:|
| G(500, 0.5), whole solve | 1,387 | 47.2% | 33.8% | 7.8% | 5.8% | 5.4% |
| `brock400_1`, 2M nodes | 4,427 | 43.3% | 42.2% | 8.0% | 3.4% | 3.1% |
| `p_hat700-3`, 2M nodes | 10,987 | 49.3% | 44.8% | 1.0% | 1.1% | 3.8% |
| `san400_0.9_1`, 2M nodes | 7,375 | 51.9% | 37.3% | 5.7% | 2.6% | 2.4% |

Other search includes the time-limit check before each node, which reads the clock and
takes 0.6 to 2.5% of the samples. To price the copies directly, an uncommitted build reused
the sets and the list across search nodes instead of allocating them. It visits the same
nodes in the same order and needs 55 to 61% fewer instructions per search node:

| Graph | Instructions per node | With reused buffers | Cycles per node | With reused buffers |
|---|---:|---:|---:|---:|
| G(500, 0.5), seed 500 | 11,687 | 4,594 | 3,103 | 1,559 |
| `brock400_1` | 20,343 | 8,147 | 5,080 | 2,358 |
| `p_hat700-3` | 48,046 | 21,541 | 12,095 | 5,804 |
| `san400_0.9_1` | 31,075 | 14,059 | 8,035 | 3,774 |

The solver keeps its per-node copies for now: reusing buffers is separate work from the
choice of colouring.

### MCS recolouring

An uncommitted build added one Re-NUMBER pass from MCS to BBMC's colouring. At a search
node, let t be the number of colours that the prune removes, the incumbent's size less the
clique's. The build colours one colour at a time as before, but before a candidate takes a
colour above t, it tries to move it into one of colours 1 to t: into the first that holds
none of its neighbours, or into the first that holds exactly one, w, when w can move into a
later colour up to t that holds none of w's neighbours. A candidate that moves leaves its
neighbours free for the colour being built. The build lists colours 1 to t first, each in
ascending node order, then the others in the order they were coloured, with no empty
colour.

Every prune that this changes still comes from a colouring the proof can log: each colour
is a set of pairwise non-adjacent candidates, the colours are numbered from 1 without gaps
and each is listed in one piece, which is all that the at-most-one derivations of a prune
need. With the change, the crate's tests, which compare the solver with the brute-force
oracle, passed, and so did `just veripb`, whose VeriPB 3.0.2 checks accept the proofs of
finished and stopped solves. VeriPB also accepted the proofs of `san200_0.9_2` solved to
the end in 4,850 search nodes and stopped after 1,000.

The pass costs work at every search node, since it tests each candidate above t against up
to t colours:

| Graph | Instructions per node | With recolouring | Cycles per node | With recolouring |
|---|---:|---:|---:|---:|
| `brock400_1` | 20,343 | 28,967 | 5,080 | 8,413 |
| `p_hat700-3` | 48,046 | 86,957 | 12,095 | 24,299 |
| `san400_0.9_1` | 31,075 | 86,235 | 8,035 | 20,190 |

A first build that allocated a set per colour while listing the colours cost 32 to 45%
more per node than this one; the figures here come from the build without those
allocations.

On the five former challenge instances, which now finish, recolouring cuts the search
nodes by 45% and the instructions by 11%. Each figure is the median of three runs,
with the two builds taking turns, at load averages of 584 to 631; the instructions include
reading and checking the instance file.

| Instance | Search nodes | With recolouring | Instructions | With recolouring | User CPU seconds | With recolouring |
|---|---:|---:|---:|---:|---:|---:|
| `MANN_a27` | 37,904 | 8,925 | 5.40 billion | 3.85 billion | 0.58 | 0.37 |
| `p_hat300-3` | 486,873 | 292,178 | 13.6 billion | 13.3 billion | 1.53 | 1.67 |
| `san200_0.9_1` | 71 | 71 | 0.45 billion | 0.46 billion | 0.06 | 0.07 |
| `san200_0.9_2` | 25,992 | 4,850 | 1.24 billion | 0.78 billion | 0.14 | 0.10 |
| `san200_0.9_3` | 12,183 | 3,347 | 0.72 billion | 0.58 billion | 0.08 | 0.08 |
| Total | 563,023 | 309,371 | 21.4 billion | 19.0 billion | 2.39 | 2.29 |

The decision rests on the [challenge instances](#challenge-instances). Each ran once to the
end or to a cap of 250 million search nodes, under a four-hour limit that no run reached, at
load averages of 260 to 650; the runs of the two builds overlapped. A capped run is
unfinished and counts at the cap.

| Instance | Status | Search nodes | With recolouring | Instructions, billions | With recolouring | User CPU seconds | With recolouring |
|---|---|---:|---:|---:|---:|---:|---:|
| `brock400_1` | Optimal | 132,762,137 | 72,709,185 | 2,810 | 2,485 | 319 | 307 |
| `brock400_2` | Optimal | 178,500,864 | 98,071,439 | 3,553 | 2,985 | 403 | 378 |
| `brock400_3` | Optimal | 101,550,234 | 55,939,409 | 2,053 | 1,801 | 233 | 224 |
| `p_hat700-3` | Optimal | 213,001,058 | 119,945,135 | 10,628 | 11,847 | 1,179 | 1,380 |
| `san400_0.9_1` | Capped, sizes 55 and 57 | 250,000,000 | 250,000,000 | 8,808 | 26,592 | 975 | 2,684 |
| Total | | 875,814,293 | 596,665,168 | 27,853 | 45,709 | 3,110 | 4,972 |

Recolouring finds the same clique numbers on the four instances that finish, with 44 to 45%
fewer search nodes. On the three `brock400` instances that saves 12 to 16% of the
instructions and 4 to 6% of the user CPU time, but on `p_hat700-3` the larger cost per node
outweighs the nodes saved: 11% more instructions and 17% more user CPU time. Neither build
finishes `san400_0.9_1`, and recolouring spends three times the instructions of the base on
its 250 million nodes, for a clique of 57 instead of 55 against the optimum of 100.

On the 31 instances of `benchmarks/clique-max-clique.toml`, run once each with the
60-second limit, recolouring needs fewer or as many search nodes on every instance, 1.42
million in all against 2.19 million, and 49.4 billion instructions against 57.9 billion.

The solver keeps BBMC's colouring without Re-NUMBER. On the challenge instances
recolouring cuts the search nodes by 32% in all but raises the instructions by 64% and the
user CPU time by 60%; without the capped `san400_0.9_1` it still raises the instructions by
0.4% and the user CPU time by 7%. Recolouring wins on the short searches of the reference
manifest, on the former challenge instances and on `brock400_1` to `brock400_3`, but on
`p_hat700-3` and `san400_0.9_1` its cost per node outweighs the nodes it saves.

## References

- P. Prosser, Exact algorithms for maximum clique: a computational study,
  <https://arxiv.org/abs/1207.4616>, 2012.
- P. San Segundo, D. Rodríguez-Losada and A. Jiménez, An exact bit-parallel algorithm for
  the maximum clique problem, Computers & Operations Research 38(2), 2011.
- E. Tomita, Y. Sutani, T. Higashi, S. Takahashi and M. Wakatsuki, A simple and faster
  branch-and-bound algorithm for finding a maximum clique, WALCOM 2010.
- E. Tomita and T. Seki, An efficient branch-and-bound algorithm for finding a maximum
  clique, DMTCS 2003.
- S. Gocht, C. McCreesh and J. Nordström, Certifying solvers for clique and maximum common
  (connected) subgraph problems, CP 2020.
- D. S. Johnson and M. A. Trick (eds.), Cliques, Coloring, and Satisfiability, DIMACS
  Series 26, AMS, 1996.
