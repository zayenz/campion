# Chinese postman

Maturity: preview. The module is `campion_flow::chinese_postman`, reached through the facade as
`campion::flow::chinese_postman`, and its id in run records is `flow.chinese_postman`. Python
reaches it as `campion.flow.chinese_postman`, and C++ as `campion::flow::chinese_postman`.

## What it does

The Chinese postman problem asks for a shortest closed walk that traverses every edge of a
graph at least once, as a postman must walk every street of a district and return. On a
digraph every edge must be traversed in its direction. `chinese_postman::solve` takes an
`Instance`, a `Digraph` or a `Graph` with an `i64` weight per edge, and returns a
`PostmanOutcome`: an optimal `Tour`, or a `ClosedSet` that proves no closed walk covers every
edge. `Instance::directed` and `Instance::undirected` refuse a negative weight.

A tour's walk is a sequence of `ArcId`s. Arc `2e` traverses edge `e` from its first end to its
second, and arc `2e + 1` back, so a walk names its parallel edges and its directions. Parallel
edges and self-loops must be traversed like any other edge. Nodes without edges play no part,
and a graph without edges has the empty walk.

## The algorithm

Traversing each edge some whole number of times, at least once, gives a closed walk exactly
when the edges are connected and every node is balanced. An Euler circuit of the edges taken
that many times, by Hierholzer's algorithm, is then the walk. So the solve adds to the edges,
once each, the cheapest extra traversals that balance the nodes:

1. It checks that the edges are connected: on a graph all in one component, and on a digraph
   all in one strongly connected component. Otherwise the outcome is infeasible.
2. On a digraph, a node with more edges in than out must leave by extra traversals, and a
   node with more edges out than in must be entered. The extra traversals are a minimum-cost
   flow from the first nodes to the second, on the digraph's edges with infinite capacity and
   their weights as costs, which [successive shortest paths](flow-ssp.md) solves. On a strongly
   connected digraph the flow is feasible, and with no negative cost it is bounded.
3. On a graph, every node needs even degree. Dijkstra's algorithm from each node of odd degree,
   from `campion-path-search`, gives the distance between every two of them, and
   `campion_graph::matching::minimum_weight_perfect_matching` on the complete graph of the odd
   nodes chooses which to pair. Each edge on the path of a pair is traversed once more.
4. Hierholzer's algorithm walks the edges, each as many times as it is traversed, from the first
   end of edge 0.

For t nodes of odd degree and m edges, a graph takes O(t m log m) time for the searches, plus
the matching on t nodes and t(t − 1)/2 edges. A digraph takes the time of successive shortest
paths. The walk takes time in proportion to its length.

## Outcomes and certificates

- **Optimal.** A `Tour` holds the walk, its weight and a `Certificate`. On a digraph that is
  the `OptimalFlow` of extra traversals with its potentials. On a graph it is a `Pairing`: the
  odd nodes, the shortest paths from each of them, and the lightest perfect matching of their
  complete graph, with its duals.
- **Infeasible.** A `ClosedSet` is a set of nodes that no edge leaves, with edges both at the
  set and away from it. On a graph an edge leaves the set when it has one end inside and one
  outside. A closed walk over every edge would visit both sides, and so would have to leave the
  set. The set is what the first end of edge 0 reaches, if that misses an edge, and on a
  digraph otherwise the nodes that cannot reach that end. Two balanced cycles of a digraph that
  share no node need no extra traversals, but are still infeasible.

The optimal weight is a function of the input, so permuting the edges leaves the outcome and
the weight unchanged. The walk and the certificate can change.

## Checking a result

`Instance::check_tour` confirms a tour from the instance alone, and returns its weight:

1. The walk is closed, each arc starts where the one before it ends, it takes every edge at
   least once, it takes only forward arcs on a digraph, and it weighs the tour's weight.
2. On a digraph, `Network::check_optimal` of `campion_flow::network` proves the flow a
   minimum-cost flow of the extra traversal network, which the check builds again.
3. On a graph, the path check of `campion_path_search::single_source` proves the paths from
   each odd node shortest, and `WeightedInstance::check_minimum_perfect` of
   `campion_graph::matching` proves the matching a lightest perfect matching of the complete
   graph on the odd nodes, weighted by those distances.
4. The walk weighs the total of the edges plus the optimum of step 2 or 3. Every closed walk
   over the edges pays at least that, because its extra traversals balance the nodes: on a
   digraph they form a flow of the network, and on a graph they hold a path between the odd
   nodes of each pair of some perfect matching.

Every sum is exact, so this is a proof. `Instance::check_infeasible` confirms a closed set.
Both checks share with the solve only the definitions of the network and the odd nodes. The
solve does not run them itself, and tests check every result.

## Range

`solve` refuses weights that could overflow its arithmetic with `chinese_postman::Overflow`.
On a digraph the flow network has the range rule of `campion_flow::network`. On a graph the
path search has the range rule of `campion_path_search::single_source`, and the matching that of
`campion_graph::matching`, applied to the distances between odd nodes, which can reach n − 1
times the largest weight. A walk whose weight is not a finite `i64` is refused too, and so is a
weight of `i64::MAX`, the infinity of `campion_core::Cost`.

## The oracle

Tests compare the solve with a brute-force oracle on small generated graphs and digraphs with
parallel edges, self-loops and disconnected parts, and on small digraphs that a cycle through
every node makes strongly connected. The oracle tries every number of extra traversals per
edge: at most one on a graph, because removing two keeps every degree's parity, and at most D
on a digraph, the total by which edges in exceed edges out, because some optimal flow is D paths
of one unit. They agree on the outcome and the weight, every walk is confirmed from the input
by the test itself, and every result passes its check. A property test permutes the edges.

## Command line

```sh
cargo run --release -p campion-cli -- flow chinese-postman crates/campion-flow/tests/fixtures/postman-graph.dimacs
```

```text
status: Optimal
cost: 14
assignment: 0 2 6 7 4
```

`campion flow chinese-postman` reads a DIMACS `p edge` file as a graph and a `p sp` file as a
digraph, and tells them apart by the `p` line, whatever the extension. Files may be compressed
as `.gz`, `.xz` or `.zst`. The `assignment` line gives the walk as arc ids, `2e` for edge `e`
in file order from its first end to its second and `2e + 1` back, and the `cost` line its
weight. Here the walk is the triangle with the edge to node 4 there and back.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes. Edges
that are not connected exit with code 3. A file that cannot be read, a negative weight and
weights out of range print an error and exit with code 1. `statistics.nodes` is zero, because
the solve counts no search nodes. The run record has no place for the certificate or the closed
set, which the library returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the `flow`
feature.

```rust
use campion_flow::chinese_postman::{Instance, PostmanOutcome, solve};
use campion_graph::Digraph;

// Two edges from node 0 to node 1 and one back: the edge back is traversed twice.
let graph = Digraph::from_edges(2, &[0, 0, 1], &[1, 1, 0])?;
let instance = Instance::directed(graph, vec![1, 1, 5])?;

let PostmanOutcome::Optimal(tour) = solve(&instance)? else { panic!("strongly connected") };
assert_eq!(tour.weight, 12);
assert_eq!(instance.check_tour(&tour), Ok(12));
```

## Python

`campion.flow.chinese_postman` takes a `campion.graph.Graph` or `Digraph` directly, with an
`int64` weight per edge:

```python
from campion import flow, graph

# Two edges from node 0 to node 1 and one back: the edge back is traversed twice.
tour = flow.chinese_postman(graph.Digraph(2, [0, 0, 1], [1, 1, 0]), [1, 1, 5])
print(tour.walk, tour.weight)

# Undirected, a path of two edges is walked there and back.
print(flow.chinese_postman(graph.Graph(3, [0, 1], [1, 2]), [2, 3]).weight)
```

```text
[0 4 2 4] 12
10
```

A `Tour` holds the `walk`, a read-only `int64` array of arc ids, and its `weight`. A graph
whose edges are not connected gives a `ClosedSet`, whose `inside` is `True` for each node of
the set. They match Rust's exactly. The tour's certificate stays in Rust, so to check a
result, use the Rust check.

A wrong number of weights, a negative weight and weights out of [Range](#range) raise
`ValueError`. Another dtype raises `TypeError`, as does a `graph` of neither kind. The solve
releases the GIL and runs to completion.

## C++

`campion::flow::chinese_postman` takes the `Graph` or `Digraph` of `campion/graph` directly,
with an `int64_t` weight per edge:

```cpp
#include <campion/flow/PostmanOutcome.hpp>
#include <campion/flow/free_functions.hpp>
#include <campion/graph/Digraph.hpp>

namespace flow = campion::flow;
namespace graph = campion::graph;

// Two edges from node 0 to node 1 and one back: the edge back is traversed twice.
const std::vector<uint32_t> sources{0, 0, 1};
const std::vector<uint32_t> targets{1, 1, 0};
const std::vector<int64_t> weights{1, 1, 5};

auto digraph = graph::Digraph::create(2, sources, targets).ok().value();
auto tour = flow::chinese_postman(*digraph, weights).ok().value();
// tour->status() is FlowStatus::Optimal, tour->walk() holds 0, 4, 2 and 4, and
// tour->weight() is 12.
```

After `Optimal`, `walk()` holds the arc ids of the walk and `weight()` its weight. After
`Infeasible`, only `inside()` has meaning, `true` for each node of the closed set. They match
Rust's exactly, and the tour's certificate stays in Rust. A wrong number of weights, a negative
weight and weights out of [Range](#range) are the errors `WeightCount`, `NegativeWeight` and
`Overflow` of `flow::FlowError`, and `Panic` is a bug. The solve runs to completion.

## Measured results

These figures come from `benchmarks/flow-chinese-postman.toml`, which has a 60-second time
limit. They were measured at commit `cfe15427` on an Apple M1 Max with 10 logical cores and 64
GiB of memory, running macOS. Every instance was solved to optimality, matching its known
value, a regression value from the solver's own earlier run. The time is that of the solve
alone, from one run of each instance. To reproduce them, run this from a clean checkout. The
output is evidence, so it is not committed.

```sh
just bench benchmarks/flow-chinese-postman.toml > target/flow-chinese-postman.jsonl
```

| Instance | Tour cost | Microseconds |
|---|---:|---:|
| `postman-ring-6x4-1.dimacs` | 2209 | 244.917 |
| `postman-ring-50x4-1.dimacs` | 20532 | 4,546.167 |
| `postman-rooted-gnm-30-150-1.dimacs` | 10039 | 116.625 |
| `postman-rooted-gnm-300-3000-1.dimacs` | 184350 | 9,377.417 |

## Benchmarks

`benchmarks/flow-chinese-postman.toml` holds two rings of cliques of four nodes, 24 and 200
nodes, whose cliques leave most nodes of odd degree, and two `rooted_gnm` digraphs of 30 and 300
nodes, whose random arcs leave most nodes unbalanced. Every instance is feasible. The manifest
test solves each instance again and proves its optimum with `check_tour`. Results are not
committed.

## References

- M.-K. Kwan, Graphic programming using odd or even points, Chinese Mathematics 1, 1962.
- J. Edmonds and E. L. Johnson, Matching, Euler tours and the Chinese postman, Mathematical
  Programming 5, 1973.
- C. Hierholzer, Über die Möglichkeit, einen Linienzug ohne Wiederholung und ohne
  Unterbrechung zu umfahren, Mathematische Annalen 6, 1873.
