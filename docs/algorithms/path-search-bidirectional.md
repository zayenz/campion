# Bidirectional Dijkstra

Maturity: on its way to preview. The module is `campion_path_search::bidirectional`,
reached through the facade as `campion::path_search::bidirectional`, and its id in run
records is `path-search.bidirectional`. A later task records its benchmark results and
adds its registry entry, so `algorithms.toml` does not list it yet. Python and C++ do not
reach it yet.

## What it does

Bidirectional Dijkstra finds a shortest path between two nodes of a `Digraph` or a `Graph`
with `i64` weights that are not negative, by searching from both ends at once. A
`BidirectionalWorkspace` takes a `single_source::Instance`, which holds the graph, the
weights and the source, and a target. It answers with the distance that Dijkstra's algorithm
gives, or `None` if the target is unreachable, and a shortest path of edge ids.
`contraction_hierarchy::check_query` confirms an answer against a checked Dijkstra solve.

An infinite weight makes its edge absent. A query from a node to itself has distance zero and
an empty path. Self-loops never shorten a path, and of parallel edges the lightest serves. A
query refuses a negative weight and then a target the graph lacks, and a refused query keeps
the workspace's previous answer.

## The algorithm

One Dijkstra search runs forward from the source and another backward from the target, along
the arcs into each node, each with a 4-ary heap and lazy deletion. Each step settles a node of
the side whose least distance is smaller, the forward side on ties. Whenever a node's distance
on one side improves and the other side has reached it, the sum of its two distances is a
candidate, and the least candidate is the best so far. The search stops once the two least
distances add up to no less than the best, or one side runs out of nodes, and the best is then
the distance. This is the stopping rule of Goldberg and Harrelson. It takes O((n + m) log m)
time in the worst case.

The path joins the forward search's path from the source to the best node and the backward
search's path from there to the target, so its weight is the distance. The two halves share no
node but the best one, even with zero weights, so the path is simple: a node on both halves
would have had both its labels set before the best node's last one, and its sum, the distance
too, would have become the best, which only a strictly smaller sum replaces.

The contraction hierarchy's query is bidirectional too, but searches only towards nodes of
higher rank, so each side may stop on its own. Here every node is open to both sides, which
is why the stopping rule adds the two least distances.

## Ties and determinism

The step order is fixed, heaps break ties by node id, and the best node changes only for a
strictly better sum, so a repeated query returns the same path. Among tied shortest paths the
one returned can differ from Dijkstra's, but the distance is the same.

## The workspace

The workspace resets only the nodes its last query reached, so a query that stops early costs
no more than the part of the graph it searched. Once it has answered a query, a query on a
graph with no more nodes and no more arcs allocates nothing.

## Why `i64` only, and the range

A query adds the distances of its two searches, so it groups the additions of a path
differently from Dijkstra, which adds in path order. On `f64` rounding could make a distance
differ from Dijkstra's, and from its own path's sum, so an answer could fail its own check.
On `i64` every sum is exact. The instance applies the range rule of
[Dijkstra's page](path-search-dijkstra.md): with W the largest finite weight and k 4n rounded
up to a power of two, kW must be below `i64::MAX`. Each side drops any tentative distance
above L = kW / 2, which no shortest distance exceeds, so two distances sum to at most kW.

## Checking

A distance between two nodes has no compact certificate, so `check_query` is a cross-check.
It runs Dijkstra's algorithm from the source, checks that result, and compares the claimed
distance. It then confirms that the path is a simple path of finite-weight edges from the
source to the target whose weights, added in path order, give the distance. On `i64` a passed
check proves the answer.

## Testing

Tests compare every distance with Dijkstra's on generated grid digraphs, random digraphs and
undirected graphs, every pair on small graphs and sampled pairs on larger ones, and pass each
answer through `check_query`. A property test covers small digraphs with zero, parallel and
infinite edges and self-loops, and another shows that permuting the edges leaves every
distance unchanged. A counting allocator shows that a warm workspace does not allocate.

## Command line

```sh
cargo run --release -p campion-cli -- path-search point-to-point crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3
```

```text
status: Optimal
cost: 3
assignment: 0 3
```

`campion path-search point-to-point` reads a DIMACS `p sp` file and answers one query by
bidirectional Dijkstra, its default `--algorithm`. `--source` defaults to the first node and
`--target` to the last, both counted from one, and the run record's solver configuration
holds both. The cost is the distance and the assignment lists the path's edge ids, counted
from zero in file order. An unreachable target is `Infeasible`, as is the default target
here, node 4, which nothing reaches. A target the file does not have, a negative weight and
weights out of range are errors.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::contraction_hierarchy::check_query;
use campion_path_search::single_source::Instance;

// The direct arc 0 → 2 is heavier than the way through node 1.
let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;

let mut workspace = BidirectionalWorkspace::new();
workspace.query(&instance, NodeId::new(2))?;
assert_eq!(workspace.distance(), Some(2));
assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);
assert_eq!(check_query(&instance, NodeId::new(2), workspace.distance(), workspace.path()), Ok(()));
```

## Measured results

`benchmarks/path-search-bidirectional.toml` holds the three generated grids of the
contraction hierarchy's manifest, 4 × 4, 30 × 30 and 100 × 100 nodes whose arcs run both
ways, with weights from 1 to 1000, and the same optima. Each run queries from the first node
to the last. The manifest test checks every result with `check_query` and compares it with the
brute-force oracle where the oracle fits. Where it does not, the test asserts that the path
has more edges than the fewest possible, which a search counting arcs would miss. Measured
figures come with the promotion of the point-to-point algorithms.

## References

- I. Pohl, Bi-directional search, Machine Intelligence 6, 1971.
- A. V. Goldberg and C. Harrelson, Computing the shortest path: A* search meets graph theory,
  SODA 2005.
