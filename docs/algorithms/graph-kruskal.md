# Kruskal's minimum spanning forest

Maturity: on its way to preview. The module is `campion_graph::spanning`, which
is its final path, and its id in run records is `graph.kruskal`. A later task
records its benchmark results and adds its registry entry, so `algorithms.toml`
does not list it yet. The facade reaches it as `campion::graph::spanning` with
the `graph` feature, which is not a default feature. It has no Python or C++
interface yet.

## What it does

`spanning::minimum_spanning_forest` takes a `Graph` and a slice of weights,
indexed by edge id, and returns a `Forest`: the chosen `edges` in ascending id
order, and their total `weight`. It works with any `Cost` type, such as `i64` or
`f64`, and one graph can serve many weightings.

A spanning forest has one spanning tree per connected component, so a
disconnected graph is an ordinary input. Isolated nodes add no edges.

- An infinite weight forbids its edge, so the edge is absent. Removing it can
  split a component in two. For `i64` the infinite weight is `i64::MAX`.
- A self-loop is inert and never joins a forest, whatever its weight.
- Parallel edges are kept as separate edges, and the cheapest one wins.

The algorithm sorts the usable edges and adds each one that joins two separate
trees, which takes O(m log m) time for m edges. Choosing edges only compares
weights, so no rounding or overflow can change the choice.

## Ties

Edges are ordered by (cost, edge id), and this order is a public guarantee. Ids
are distinct, so the order is strict and the forest it gives is unique. The same
input gives the same edges on every call, and
[Filter-Kruskal](graph-filter-kruskal.md) and [Prim](graph-prim.md) return those
edges too. In `f64`, `0.0` and `-0.0` compare as equal,
so they tie and go by edge id.

Edge ids follow input order, so permuting the input can change which of several
tied edges wins. The forest's weight does not change, except that an `f64` total
can differ by rounding, because it is summed in edge id order.

## Errors

- `ForestError::WeightCount`: the slice does not have one weight per edge.
- `ForestError::InvalidWeight`: an edge's weight is NaN or negative infinity.
- `ForestError::Overflow`: the forest's total does not fit in the cost type.

`Cost::plus` saturates, so the total is summed in two parts: the non-negative
weights, and the magnitudes of the negative ones. A part that reaches the
magnitude of infinity is an overflow, even if the other part would cancel it. In
`i64`, a part may reach at most `i64::MAX - 1`. A forest that holds `i64::MIN`
or `i64::MIN + 1` is therefore an overflow, and the lowest total accepted is
`i64::MIN + 2`. Only the forest is summed, so a heavy edge outside it causes no
error.

A disconnected or empty graph is not an error. A spanning forest always exists,
even if it has no edges and a weight of zero. The algorithm runs to completion,
so it ignores `Limits`, and the outcome through the runner is always optimal,
never infeasible. Its `statistics.nodes` is zero, because it does not search.

## Checking a result

`spanning::Instance` borrows a graph and its weights and implements
`campion_core::SolutionChecker`, with a list of edge ids as the assignment. The
forest is its own certificate, so the checker needs nothing else from the
algorithm. It rejects a claim with `spanning::Violation` if an edge is unknown
or infinite, if the edges close a cycle, if they do not join the ends of every
finite edge, or if a swap would lower the total. `check` also rejects a claim
whose cost is wrong.

Minimality uses comparison only. The checker builds no forest of its own, and it
accepts any minimum forest, not only the one the tie rule picks. It sums in edge
id order, however the claim is ordered, so an `f64` total from Kruskal matches
exactly.

## The oracle

`campion_graph::brute_force::minimum_spanning_forest` tries every set of the
right size among the usable edges, and tests compare Kruskal with it. It is
registered as `graph.brute_force` at the experimental level, and it agrees with
Kruskal on whole forests, ties included.

Above `MAX_EDGES`, which is 24 usable edges, it returns `TooManyEdges` without
searching. It also sums all usable edges on entry, so it returns an overflow
error for a heavy edge that Kruskal would ignore. It ignores `Limits`. Its `f64`
total is summed in another order, so it can differ from Kruskal's by rounding.
Its statistics count no nodes either.

`campion_graph::runner::BruteForce` is its adapter. The command line and
`campion-bench` do not offer it.

## When to use it

Campion has no measured ranking of its spanning algorithms yet, so this advice
comes from published studies, which disagree on sparse graphs. The task that
promotes these algorithms records Campion's own figures.

| Algorithm | Choose it when |
|---|---|
| Kruskal | The graph is very sparse, up to about 8n edges for n nodes, or you want the plainest algorithm. It is the command line's default. |
| [Filter-Kruskal](graph-filter-kruskal.md) | You have no reason to prefer another. Its authors found it good at every density, losing to Prim only on rather dense graphs. |
| [Prim](graph-prim.md) | The graph is dense or small. It sorts nothing, so it also suits weights that change between calls. |
| [Dense Prim](graph-prim.md#dense-form) | The graph is complete or nearly so and you have a cost matrix, so you need no `Graph`. |

All but dense Prim return the same forest, so the choice affects only the time.
Use the oracle in tests and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph spanning-forest crates/campion-graph/tests/fixtures/tiny-edge.dimacs
```

```text
status: Optimal
cost: -2
assignment: 1 3
```

`campion graph spanning-forest` reads a DIMACS `p edge` file, which may be
compressed as `.gz`, `.xz` or `.zst`, and solves it with `i64` costs. An edge
with no cost has cost 1. The file needs an extension, but any extension will do.
The `assignment` line lists the forest's edge ids, which count from zero in file
order. Here node 2 has only a self-loop, so it stays alone, and the edge of cost
`9223372036854775807` is infinite, so it is absent.

`--algorithm` chooses `kruskal`, which is the default, `filter-kruskal` or `prim`.
`--json` prints the run record instead of the summary, and `--help` lists the
exit codes. An instance that cannot be read, or a total that overflows, prints
an error and exits with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with
its `graph` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::spanning::{Instance, minimum_spanning_forest};
use campion_graph::{EdgeId, Graph};

let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
let weights = [4, 1, 2];

let forest = minimum_spanning_forest(&triangle, &weights)?;
assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
assert_eq!(forest.weight, 3);

let claimed = Solution::new(forest.edges, forest.weight).unwrap();
assert_eq!(Instance::new(&triangle, &weights)?.check(&claimed), Ok(()));
```

## Benchmarks

`benchmarks/graph-kruskal.toml` holds three generated graphs with 10, 1,000 and
50,000 nodes and a 60-second time limit. To run it:

```sh
just bench benchmarks/graph-kruskal.toml
```

No measured figures exist yet, because a recorded run must name a clean commit
that already holds the algorithm. The task that promotes Kruskal records them.

The first entry's optimum comes from the oracle. The other two are too large for
it, so their optima are Kruskal's own results, accepted by its checker.
Agreement with those two catches regressions but does not validate Kruskal.
