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

The recolouring step of MCS (Re-NUMBER) is left out.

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
