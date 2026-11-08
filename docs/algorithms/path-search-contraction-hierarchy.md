# Contraction hierarchies

Maturity: on its way to preview. The module is `campion_path_search::contraction_hierarchy`,
which is its final path, and its id in run records is `path-search.contraction_hierarchy`. A
later task records its benchmark results and adds its registry entry, so `algorithms.toml`
does not list it yet. The facade reaches it as `campion::path_search::contraction_hierarchy`
with the `path-search` feature. It has no Python or C++ interface yet.

## What it does

A contraction hierarchy answers many shortest-path queries between two nodes of one directed
graph faster than a search per query. `ContractionHierarchy::build` preprocesses a `Digraph`
and its `i64` weights, which must not be negative, once. A `QueryWorkspace` then answers each
query with the distance, or `None` if the target is unreachable, and a shortest path of
original edge ids. `check_query` confirms an answer against a checked Dijkstra solve.

The hierarchy is static: it owns its data, and new weights need a new build. An infinite
weight makes its edge absent. The build drops self-loops, and of parallel edges it keeps the
lightest, the lower edge id on ties. It refuses a negative weight, and a query refuses a node
the graph lacks with `UnknownNode`.

## Preprocessing

The build follows Geisberger, Sanders, Schultes and Delling. It contracts the nodes one at a
time on a private overlay of the graph, because a `Digraph` is immutable. Contracting a node x
removes it from the overlay. For each pair of an arc u → x and an arc x → v it then adds a
shortcut u → v of their summed weight, unless a witness search finds a path from u to v that
avoids x and is no longer. Where an arc u → v already exists, the shortcut replaces it only if
it is strictly lighter. A node's rank is its place in the order.

- **Order.** The node of least priority comes first, ties to the lower node id. A node's
  priority is its edge difference, the shortcuts its contraction would add less its arcs on
  the overlay, plus the number of its neighbours already contracted, which spreads the
  contractions over the graph. Priorities are integers. Contracting a node prices its
  neighbours again. Other priorities can grow stale, so a node taken from the heap is priced
  again and contracted only if it still has the least priority; otherwise it goes back with
  its new one.
- **Witness search.** Dijkstra's algorithm on the overlay from u, which never enters x. It
  gives up on paths longer than the heaviest shortcut it could replace, after settling 500
  nodes, or once every candidate head has settled. A search that gives up adds a shortcut that
  may not be needed, which costs query time but never correctness.

Each arc of the result, original or shortcut, is stored at its end of lower rank: in the
upward list of its tail if the head ranks higher, otherwise in the downward list of its head.

## Query and unpacking

A query searches upward from the source and backward from the target through the downward
lists, one step of each in turn. A shortest path has a node of highest rank, which both
searches reach. A side stops once its least distance is no smaller than the best sum found so
far. The other side goes on, and once both have stopped the best sum is the distance.

Unpacking replaces each shortcut by the two arcs it came from, with an explicit stack, which
gives a walk of original edges of the distance's weight. With zero weights that walk can
repeat a node, so a repeated node erases the loop since its first visit, which weighs zero
because the walk is a shortest one. The path is then simple.

Once a `QueryWorkspace` has answered a query on a hierarchy, a query on that hierarchy or a
smaller one allocates nothing.

## Ties and determinism

The build uses no hashing, its witness limit is a fixed constant, its heaps break ties by node
id, and every list keeps insertion order, which follows edge ids and the order of contraction.
So equal graphs and weights give equal hierarchies. A query is deterministic too: the sides
alternate in a fixed order, and the meeting node changes only for a strictly better sum. Among
tied shortest paths the one returned can differ from Dijkstra's, but the distance is the same.

## Why `i64` only

A shortcut stores the sum of two weights, and a query adds the distances of its two searches,
so the hierarchy groups the additions of a path differently from Dijkstra, which adds in path
order. On `i64` every sum is exact. On `f64` rounding could make a distance differ from
Dijkstra's, and from its own path's sum in path order, so an answer could fail its own check.
Callers with integer-valued `f64` weights can convert them.

## Range

The build applies the rule of [Dijkstra's page](path-search-dijkstra.md): with W the largest
finite weight and k 4n rounded up to a power of two, kW must be below `i64::MAX`, or the build
returns `PathError::Overflow`. With L = kW / 2, no shortest distance exceeds L, so the build
drops any candidate shortcut above L, and searches drop any tentative distance above it. Every
arc then weighs at most L and every sum at most kW. The module documentation gives the full
argument.

## Checking

A distance between two nodes has no compact certificate, so `check_query` is a cross-check.
It runs Dijkstra's algorithm from the source, checks that result, and compares the claimed
distance. It then confirms that the path is a simple path of finite-weight edges from the
source to the target whose weights, added in path order, give the distance. On `i64` a passed
check proves the answer. It takes the time of a Dijkstra solve.

## Testing

Tests compare every query distance with Dijkstra's on generated grids whose arcs run both
ways and on random digraphs, every pair on small graphs and sampled pairs on larger ones, and
pass each answer through `check_query`. A property test covers small digraphs with zero,
parallel and infinite edges and self-loops. Other tests build twice and compare, check that a
warm workspace does not allocate, and feed `check_query` plausible wrong answers.

## Command line

```sh
cargo run --release -p campion-cli -- path-search hierarchy crates/campion-path-search/tests/fixtures/tiny-sp.dimacs --target 3
```

```text
status: Optimal
cost: 3
assignment: 0 3
```

`campion path-search hierarchy` reads a DIMACS `p sp` file, builds the hierarchy and answers
one query. `--source` defaults to the first node and `--target` to the last, both counted from
one. The cost is the distance and the assignment lists the path's edge ids, counted from zero
in file order. An unreachable target is `Infeasible`, as is the default target here, node 4,
which nothing reaches. The elapsed time in the record includes the build, so a single query
from the command line is slower than plain Dijkstra; the hierarchy pays off over many
queries.

## Rust

```rust
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace, check_query};
use campion_path_search::single_source::Instance;

// A path 0 → 1 → 2 → 3 with a heavier arc from 0 straight to 3.
let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
let weights = [1, 1, 1, 5];
let hierarchy = ContractionHierarchy::build(&graph, &weights)?;

let mut workspace = QueryWorkspace::new();
workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3))?;
assert_eq!(workspace.distance(), Some(3));
assert_eq!(workspace.path(), [EdgeId::new(0), EdgeId::new(1), EdgeId::new(2)]);

let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
assert_eq!(check_query(&instance, NodeId::new(3), workspace.distance(), workspace.path()), Ok(()));
```

## Benchmarks

`benchmarks/path-search-contraction-hierarchy.toml` holds three generated grids of 4 × 4,
30 × 30 and 100 × 100 nodes whose arcs run both ways, with weights from 1 to 1000. Each run
queries from the first node to the last, and its elapsed time includes the build. The manifest
test checks every result with `check_query` and compares it with the brute-force oracle where
the oracle fits. Where it does not, the test asserts that the path has more edges than the
fewest possible, which a search counting arcs would miss. It also asserts that the two smaller
hierarchies have shortcuts. Results are not committed. The task that promotes the path algorithms
records their figures here. To run them:

```sh
just bench benchmarks/path-search-contraction-hierarchy.toml > target/path-search-contraction-hierarchy.jsonl
```

The divan microbenchmark in `crates/campion-path-search/benches/contraction_hierarchy.rs`
times the same 1,000 seeded pairs on a 317 × 317 grid, 100,489 nodes with arcs both ways and
weights from 1 to 1000, through the hierarchy and through Dijkstra's algorithm stopped when it
settles the target. It first confirms that the two agree on every pair.

```sh
cargo bench -p campion-path-search
```

| Measurement | Samples | Median | Mean |
| --- | --- | --- | --- |
| Query through the hierarchy | 1,000 | 237.9 µs | 222.7 µs |
| Query by Dijkstra stopped at the target | 1,000 | 7.82 ms | 7.847 ms |
| Build of the hierarchy | 5 | 38.51 s | 38.52 s |

Each query sample is one pair, so every pair is timed once. A query through the hierarchy is
about 33 times faster than Dijkstra's algorithm stopped at the target, so the build pays for
itself after roughly 5,100 queries. These figures come from one run of
`cargo bench -p campion-path-search` on an Apple M1 Max with 64 GB of memory, macOS, rustc
1.98.1, in the bench profile, on this change applied to commit `e0f708c`. They are a guide,
not a recorded result; the promoting task measures again.

## References

- R. Geisberger, P. Sanders, D. Schultes and D. Delling, Contraction hierarchies: faster and
  simpler hierarchical routing in road networks, WEA 2008, LNCS 5038.
- The [`fast_paths`](https://github.com/easbar/fast_paths) crate by A. Ebner, MIT OR
  Apache-2.0, was read for its parameters. No code was copied.
