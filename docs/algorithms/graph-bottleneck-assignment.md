# Bottleneck assignment

Maturity: preview. The function is `campion_graph::assignment::bottleneck_assignment`,
reached through the facade as `campion::graph::assignment::bottleneck_assignment`, and its
id in run records is `graph.bottleneck_assignment`. Python reaches it as
`campion.graph.bottleneck_assignment`, and C++ as `campion::graph::bottleneck_assignment`.

## What it does

An assignment is a matching of a bipartite graph that covers every node of its smaller
side, as for [minimum-cost assignment](graph-assignment.md). Its bottleneck is its largest
pair cost, and this solver finds an assignment whose bottleneck is least. That suits
problems where the slowest worker, the longest link or the worst pairing matters rather
than the total.

`assignment::bottleneck_assignment` takes a `Graph`, its `Sides` and a cost per edge, and
returns an `AssignmentOutcome`, `Optimal` or `Infeasible`. An optimal outcome holds a
`BottleneckAssignment`:

- `edges`: the chosen edges, in ascending id order;
- `bottleneck`: the largest cost of `edges`;
- `violator`: the certificate that no assignment does better, which
  [Checking a result](#checking-a-result) describes.

The input means what it means for minimum-cost assignment. Rectangular input is allowed,
and on a tie the left side counts as the smaller side. An infinite cost forbids its pair,
a self-loop is inert, and parallel edges stay distinct. Costs may be negative, and any
`Cost` type serves. If no assignment covers the smaller side, the outcome is `Infeasible`
with a Hall violator that `Instance::check_violator` accepts: nodes of the smaller side
with fewer neighbours than members. With no node on the smaller side the result is
optimal, with no pairs and a bottleneck of zero.

## The algorithm

A threshold t shows the pairs that cost at most t. A complete assignment exists among
them for every t from the optimal bottleneck up, and for none below it, so the optimum is
the least threshold at which a maximum matching covers the smaller side.

The search first finds a maximum matching of every finite pair by
[Hopcroft-Karp](graph-hopcroft-karp.md), which decides feasibility. It then
binary-searches the sorted distinct finite costs. Each probe hides or shows pairs with a
`Mask` and calls `MatchingWorkspace::repair` on the matching of the previous probe. After
a higher threshold, the repair keeps the pairs still shown and searches only for what the
hidden ones cost. After a lower one, it augments from a matching that is already large.
With m edges and n nodes, the search runs O(log m) probes, each O(m) to set the mask plus
at most the O(m√n) of Hopcroft-Karp, after an O(m log m) sort.

The cost of the search is close to that of one maximum matching when probes change
little, and it never sums a cost. It is a free function with no workspace, because nothing
calls it in a loop yet.

## Results

The bottleneck is a function of the input, unchanged by permuting the edges, though
another order can choose other edges. A repeated call returns the same result. Only
comparisons touch the costs, so the result is exact with `f64` too.

Entry builds an `assignment::Instance`, so it refuses what the least-cost solver refuses:
a wrong number of costs, NaN or negative infinity, sides that do not fit, and costs past
the [range](graph-assignment.md#range-and-errors) of that solver, as `AssignmentError`. No cost is
summed here, but one instance then serves both solvers and their checkers.

The algorithm runs to completion, so a time limit does not stop it and the runner refuses
a node limit. Through the runner its outcome is optimal or infeasible, its recorded cost
is the bottleneck, its certificate the chosen edge ids, and its `statistics.nodes` is
zero. The run record has no place for the violator.

## Checking a result

`Instance::check_bottleneck` reads the raw input and shares nothing with the search. It
takes the edges and the violator, and returns the bottleneck when both parts hold:

1. The edges are a complete assignment, so the bottleneck, their largest cost, is
   reached.
2. The violator is a set of distinct nodes of the smaller side with fewer neighbours than
   members along the pairs that cost less than the bottleneck. By Hall's theorem no
   complete assignment uses only those pairs, so none has a smaller bottleneck.

The search reads the violator from the last probe that failed, which shows exactly the
pairs below the bottleneck. It is the set of nodes that alternating paths reach from a
free node, which `MatchingWorkspace::hall_set` returns. If no probe failed, the bottleneck
is the least cost, and any single node of the smaller side is a violator. With no node on
the smaller side, the edges and the violator must both be empty.

The tests compare the bottleneck with `brute_force::bottleneck_assignment_cost`, which
tries every way to give the nodes of the smaller side distinct partners, on small
generated multigraphs with self-loops, forbidden pairs, ties and negative costs, square
and rectangular. Every result there passes the checker, and every infeasible outcome
passes `check_violator`. Other tests check that permuting the edges keeps the bottleneck,
and that the checker refuses incomplete claims, a claim that a cheaper assignment beats
and violators that prove too little.

## Command line

```sh
cargo run --release -p campion-cli -- graph bottleneck-assignment crates/campion-graph/tests/fixtures/bottleneck-asn.dimacs
```

```text
status: Optimal
cost: 3
assignment: 2 3
```

`campion graph bottleneck-assignment` reads a DIMACS `p asn` file, which may be
compressed as `.gz`, `.xz` or `.zst`, as `campion graph assignment` does. An `n` line
puts a node on the left side, and a cost of `9223372036854775807` is infinite. The `cost`
line holds the bottleneck, and the `assignment` line the chosen edge ids, counted from
zero in file order. In this file the least-cost assignment, edges 0 and 1, costs 5 in
total with a largest cost of 5, while edges 2 and 3 cost 6 with a largest cost of 3.

`--json` prints the run record instead of the summary. An infeasible instance prints
`status: Infeasible` and exits with code 3. Costs past the range, and a file that cannot
be read, print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::assignment::{AssignmentOutcome, Instance, bottleneck_assignment};
use campion_graph::{EdgeId, Graph, Sides};

// The least-cost assignment, edges 0 and 1, costs 5 with a largest cost of 5.
let graph = Graph::from_edges(4, &[0, 1, 0, 1], &[2, 3, 3, 2])?;
let sides = Sides::new(&graph, vec![false, false, true, true])?;
let costs = [0_i64, 5, 3, 3];

let AssignmentOutcome::Optimal(found) = bottleneck_assignment(&graph, &sides, &costs)? else {
    panic!("the graph has a perfect matching");
};
assert_eq!(found.edges, [EdgeId::new(2), EdgeId::new(3)]);
assert_eq!(found.bottleneck, 3);

let instance = Instance::new(&graph, &sides, &costs)?;
assert_eq!(instance.check_bottleneck(&found.edges, &found.violator), Ok(3));
```

## Python

`campion.graph.bottleneck_assignment` takes the graph, sides and costs of
[`minimum_assignment`](graph-assignment.md#python), which also says how they are read:

```python
from campion import graph

bipartite = graph.Graph(4, [0, 1, 0, 1], [2, 3, 3, 2])

found = graph.bottleneck_assignment(bipartite, [False, False, True, True], [0, 5, 3, 3])
print(found.bottleneck, found.edges, found.violator)
```

```text
3 [2 3] [1]
```

An optimal result is a `BottleneckAssignment`, with the fields of Rust's. `edges` and the
certificate `violator` are read-only `int64` arrays, and `bottleneck` an `int` or a
`float`. They match Rust's exactly. An infeasible result is a `HallViolator`, as for
`minimum_assignment`, and it refuses what that function refuses. Python has no checker, so
to check a result, use `Instance::check_bottleneck`.

## C++

`bottleneck_assignment` takes a `Graph`, `is_right` and a cost per edge, as
[`minimum_assignment`](graph-assignment.md#c) does, refuses with the same
`AssignmentError` values, and returns an `Int64BottleneckAssignment` for an `int64_t` span
or a `Float64BottleneckAssignment` for a `double` span. Its `status()` is an
`AssignmentStatus`, and `edges()`, `bottleneck()` and `violator()` are Rust's fields, with
ids as `uint32_t`. After `Infeasible`, `edges()` is empty, `bottleneck()` is zero and
`violator()` is a Hall violator over every finite pair. This is the instance of the Rust
example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64BottleneckAssignment.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 4> sources{0, 1, 0, 1};
const std::array<uint32_t, 4> targets{2, 3, 3, 2};
const std::array<bool, 4> is_right{false, false, true, true};
const std::array<int64_t, 4> costs{0, 5, 3, 3};

auto bipartite = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::bottleneck_assignment(*bipartite, is_right, costs).ok().value();
// found->edges() holds 2 and 3, found->bottleneck() is 3, and found->violator()
// holds node 1, which has no pair below 3.
```

## Measured results

`benchmarks/graph-bottleneck-assignment.toml` holds three generated bipartite graphs with
uniform costs from 0 to 1,000,000, of 8 × 8, 1010 × 1000 and 2000 × 2000 nodes, and the
geometric 2000 × 2000 entry of `graph-assignment.toml`. The first optimum comes from the
oracle, and the others are regression values from the solver's checked results. The
manifest's test solves each entry again and confirms the recorded edges with the checker
and the new violator. `just crosscheck` compares each bottleneck with a threshold search
over SciPy's `maximum_bipartite_matching`.

The figures below come from that manifest, which has a 60-second time limit. They were
measured at commit `e87f4d8e` on an Apple M1 Max with 10 logical cores and 64 GiB of
memory, running macOS, while other work kept the load average at about 550. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/graph-bottleneck-assignment.toml > target/graph-bottleneck-assignment.jsonl
```

| Instance | Left × right | Edges | Bottleneck | Microseconds |
|---|---:|---:|---:|---:|
| `bottleneck-8-1.dimacs` | 8 × 8 | 30 | 862541 | 109.583 |
| `bottleneck-1010-1.dimacs` | 1,010 × 1,000 | 12,000 | 529361 | 3,186.958 |
| `bottleneck-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | 584635 | 7,557.125 |
| `bottleneck-geometric-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | 692588 | 8,066.292 |

All four runs finished with an optimal outcome and no contradiction.

## References

- R. S. Garfinkel, An improved algorithm for the bottleneck assignment problem,
  Operations Research 19(7), 1971.
- R. Burkard, M. Dell'Amico and S. Martello, Assignment Problems, SIAM, 2009, chapter 6,
  on the threshold algorithm and its binary search.
- J. E. Hopcroft and R. M. Karp, An n^5/2 algorithm for maximum matchings in bipartite
  graphs, SIAM Journal on Computing 2(4), 1973.
