# Johnson all-pairs shortest paths

Maturity: preview. The module is `campion_path_search::johnson`, reached through the facade
as `campion::path_search::johnson`, and its id in run records is `path-search.johnson`.
Python reaches it as `campion.path_search.johnson`, and C++ as
`campion::path_search::johnson`.

## What it does

Johnson's algorithm finds the shortest paths between every pair of nodes of a graph whose
weights may be negative, or a cycle of negative total weight as a witness. It suits sparse
graphs. It shares the instance, the result, the range rule, the checks and the command with
[Floyd-Warshall](path-search-floyd-warshall.md), whose page describes them:
`johnson::shortest_paths` takes an `all_pairs::Instance` and returns an
`all_pairs::ShortestPathsOutcome` with row-major n × n matrices of distances and parent edges,
or a `NegativeCycle`, or an `all_pairs::AllPairsError`. A graph with no node gives empty
matrices.

1. Bellman-Ford from a virtual source with an arc of weight zero to every node gives each
   node v a potential p(v), at most zero, or a negative cycle. Every node starts at zero
   rather than the graph gaining a node, and the passes then run as on
   [Bellman-Ford's page](path-search-bellman-ford.md). A cycle is checked with its start as
   the source.
2. Each arc from u to v of weight w gets the reweighted weight w + p(u) − p(v), which is not
   negative. Every path from s to t changes by p(s) − p(t), the same for all of them, so the
   shortest paths stay the same. If every potential is zero, as when no weight is negative,
   the weights stay as they are. An undirected edge of negative weight is a negative cycle,
   so an undirected graph never needs reweighting.
3. [Dijkstra's algorithm](path-search-dijkstra.md) runs from each node on the reweighted
   weights, reusing one `DijkstraWorkspace`, and its parents become that node's row.
4. The distances come from the original weights, added along the parents from the source in
   path order, rather than by subtracting the potentials again, and every row is checked.

That takes O(nm) time for Bellman-Ford and O(n(n + m) log m) for the searches, for n nodes
and m edges, besides the two n² matrices. On a sparse graph that is well below
Floyd-Warshall's O(n³). The solve runs to completion, so a time limit does not stop it and
the runner refuses a node limit.

## Ties and determinism

On `i64` the distances, and whether there is a negative cycle, are a function of the input:
permuting the edges leaves them unchanged. The parents follow Dijkstra's order on the
reweighted weights, so among tied paths they can differ from Floyd-Warshall's, and the cycle
follows Bellman-Ford's edge order. A repeated call returns the same result.

## Range

The all-pairs rule of [Floyd-Warshall's page](path-search-floyd-warshall.md#range) asks kW
and k²W to stay finite, with W, k and L as defined there. Steps 1 and 4 and the check use the
original weights, which the first part covers: the potentials stay between −L and zero,
because Bellman-Ford stops below −L, and a sum along parents has at most n − 1 weights. A
reweighted weight is then at most W + L ≤ kW, once rounded on `f64` too, because p(u) is at
most zero and −p(v) at most L. The second part makes these weights pass the single-source
rule with kW in place of W, which covers step 3.

## Exactness

On `i64` each step is exact: the reweighted weights are not negative, Dijkstra's parents trace
shortest paths, every check passes, and the solve never returns `Rounding`.

On `f64` the result holds what Floyd-Warshall's page says: a returned distance is the least
sum in path order in the arithmetic of `f64`, and rounding can hide a negative cycle. A
reweighted weight is computed as (p(u) + w) − p(v), which is at least zero exactly when
p(u) + w, rounded, is at least p(v). That is what the quiet last pass of step 1 confirmed for
every arc, so Dijkstra never meets a negative weight; the solve still checks and returns
`Rounding` rather than run it on one. The parents can fail the check of step 4, and a cycle of
step 1 can fail its own, and the solve returns `Rounding` then too. With arcs (0, 1, 0.1),
(1, 2, 0.4) and (2, 1, −0.4), the potentials are 0, −0.4 and 0, Dijkstra reaches node 1 by the
first arc, and the arc back from node 2 then undercuts its distance of 0.1 by rounding, so the
check fails.

With integer weights and k²W at most 2⁵³, every sum is exact, so everything said for `i64`
holds, except for the sum of the distances, which is exact when the sum of their magnitudes is
at most 2⁵³.

## Testing

Tests compare Johnson with the oracle run from every node, with Floyd-Warshall and with
repeated Bellman-Ford on small digraphs and graphs with weights from −2 to 3, and with
repeated Dijkstra on fractional weights that are not negative, which it must reproduce
exactly.

## Command line

```sh
cargo run --release -p campion-cli -- path-search all-pairs crates/campion-path-search/tests/fixtures/negative-sp.dimacs
```

```text
status: Feasible
summary: 1
assignment: 0 -1 1 inf inf 0 inf inf inf -2 0 inf 1 0 2 0
```

Johnson is the default of `campion path-search all-pairs`, and `--algorithm johnson` names it.
Floyd-Warshall's page describes the command.

## Rust

```rust
use campion_graph::Digraph;
use campion_path_search::all_pairs::{Instance, ShortestPathsOutcome};
use campion_path_search::johnson::shortest_paths;

// An arc back from node 1 to node 2 closes a cycle of weight -1.
let graph = Digraph::from_edges(3, &[0, 0, 2, 1], &[1, 2, 1, 2])?;
let weights = [4, 1, -2, 1];
let instance = Instance::directed(&graph, &weights)?;

let ShortestPathsOutcome::Infeasible { cycle } = shortest_paths(&instance)? else {
    panic!("the cycle through nodes 1 and 2 is negative");
};
assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
```

## Python

`campion.path_search.johnson` takes a `campion.graph.Digraph` or `Graph` directly, with a
weight per edge. This is the instance of the Rust example, and then the same graph with the
cycle made positive, with `float64` weights:

```python
from campion import graph, path_search

# An arc back from node 1 to node 2 closes a cycle of weight -1.
digraph = graph.Digraph(3, [0, 0, 2, 1], [1, 2, 1, 2])

cycle = path_search.johnson(digraph, [4, 1, -2, 1])
print(cycle.start, cycle.edges)

print(path_search.johnson(digraph, [4.0, 1.0, -2.0, 3.0]).distances)
```

```text
1 [3 2]
[[ 0. -1.  1.]
 [inf  0.  3.]
 [inf -2.  0.]]
```

It accepts what [Floyd-Warshall](path-search-floyd-warshall.md#python) accepts, and its
results and errors are the same: an `AllPairsShortestPaths` of read-only n × n arrays or a
`NegativeCycle`, `ValueError` for what Rust refuses and for `Rounding`, and `MemoryError`
for `TooLarge`. The results match Rust's exactly. The solve releases the GIL and runs to
completion.

## C++

`campion::path_search::johnson` takes the `Digraph` or `Graph` of `campion/graph` directly,
with a weight per edge. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/Int64AllPairsOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// An arc back from node 1 to node 2 closes a cycle of weight -1.
const std::array<uint32_t, 4> sources{0, 0, 2, 1};
const std::array<uint32_t, 4> targets{1, 2, 1, 2};
const std::array<int64_t, 4> weights{4, 1, -2, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto cycle = path_search::johnson(*digraph, weights).ok().value();
// cycle->status() is PathStatus::NegativeCycle, cycle->cycle_start() is 1, and
// cycle->cycle_edges() holds 3 and 2.
```

It accepts what [Floyd-Warshall](path-search-floyd-warshall.md#c) accepts, and its results
and errors are the same: an all-pairs outcome of n × n spans or a negative cycle, and a
`PathError` for what Rust refuses, `Rounding` and `TooLarge` included. The results match
Rust's exactly. The solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-johnson.toml`, which has a 60-second time
limit. They were measured at commit `e1adbaf5` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-johnson.toml > target/path-search-johnson.jsonl
```

| Instance | Nodes | Arcs | All-pairs sum | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-potentials-10-20-2.dimacs` | 10 | 29 | 71066 | 58.875 |
| `rooted-gnm-potentials-300-1200-2.dimacs` | 300 | 1,499 | 105908689 | 16,618.083 |
| `rooted-gnm-potentials-1000-4000-2.dimacs` | 1,000 | 4,999 | 1464986681 | 214,488.084 |

All three runs finished with an optimal outcome and no contradiction. The first entry's
known value comes from the oracle. The other two are too large for it, so their known
values are the solver's own results accepted by its checker. Every known value is a
regression value, because the cost is a summary.

`benchmarks/path-search-johnson.toml` holds three generated sparse digraphs from `rooted_gnm`
with four extra arcs per node, or two on the smallest, with weights from 0 to 1000 shifted by
potentials as in the Bellman-Ford manifest. Many weights are negative, so Dijkstra alone
refuses them and Johnson must reweight, but no cycle is negative. The manifest test checks
every result, asserts negative weights and distances, and compares the two smaller instances
with Floyd-Warshall.

## References

- D. B. Johnson, Efficient algorithms for shortest paths in sparse networks, Journal of the
  ACM 24, 1977.
