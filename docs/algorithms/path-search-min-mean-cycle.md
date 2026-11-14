# Minimum mean cycle

Maturity: preview. The module is `campion_path_search::min_mean_cycle`, reached through the
facade as `campion::path_search::min_mean_cycle`, and its id in run records is
`path-search.min_mean_cycle`. Python reaches it as `campion.path_search.min_mean_cycle`, and
C++ as `campion::path_search::min_mean_cycle`.

## What it does

The mean of a cycle is its total weight over its number of arcs. Howard's policy iteration
finds a cycle of least mean in a weighted `Digraph`, with potentials that prove no cycle has
a lower mean. A digraph with no cycle has no mean to minimise, and the solve returns a
topological order instead. Scheduling uses the least mean for cyclic throughput bounds.

`min_mean_cycle::Instance::new` takes a `Digraph` and an `i64` weight per edge. Weights are
integers so that the mean is an exact rational. An infinite weight, `i64::MAX`, makes its
edge absent, as everywhere in the crate, a self-loop of finite weight is a cycle of one arc,
and parallel edges are kept. Only directed graphs are taken: in an undirected graph an edge
there and back is already a cycle, so the least mean is that of the lightest edge.

`min_mean_cycle::solve` returns a `MinMeanCycleOutcome`:

- `Optimal(MeanCycle)` holds the `mean`, the `cycle` as a `single_source::Cycle` of a
  `start` node and the `edges` in order back to it, and the `potentials`, one per node.
- `Infeasible { order }` holds every node once, in an order in which every edge of finite
  weight runs from an earlier node to a later one.

The mean is a `Mean`, the cycle's own weight p over its number of arcs q, read with
`weight()` and `arcs()`. Means compare and equal as rationals, so 2 / 4 equals 1 / 2. The
library keeps it exact. The run record cannot, as [Command line](#command-line) explains.

The mean is a function of the input: permuting the edges leaves it unchanged. The cycle and
the potentials can change with the edge order. A repeated call returns the same result. The
solve runs to completion, so it takes no limits.

## The algorithm

Every cycle lies inside one strongly connected component of the edges of finite weight, so
`campion_graph::scc` splits them, and each component with a cycle, of two nodes or more or
with a self-loop, is solved by itself. The least of their means wins.

Howard's policy iteration, as LEMON's `HowardMmc` implements it, chooses one arc out of each
node, its policy, starting from the lightest. The policy's arcs form cycles with trees that
lead into them. Each iteration takes the policy cycle of least mean p / q, with a node on it
as the root, and gives each node its distance to the root under the weights qw − p: along the
policy where it leads to the root, and otherwise along a breadth-first tree of the
component's arcs, which becomes the policy. It then lowers the distance and changes the
policy of any node with an arc to a shorter distance. When no node has one, the distances
certify p / q within the component.

Each iteration takes O(n + m) time for n nodes and m edges. The number of iterations has no
good bound in theory, but is small in practice, which is why Dasdan et al. found it the
fastest of the cycle mean algorithms they compared.

The components' distances are then combined into potentials for the least mean p / q. A
component's own mean p_c / q_c is at least p / q, so its distances scaled by q / q_c and
rounded down certify p / q inside it: rounding down keeps an inequality whose terms differ
by an integer. The components are numbered in a topological order of their condensation, so
each then takes an offset, at most zero, that satisfies the arcs into it from earlier ones.

## Checking a result

The certificate is integral although the mean is not. Under the potentials d, every arc from
u to v of finite weight w has d(v) ≤ d(u) + qw − p, a reduced weight that is not negative.
Around any cycle these add up to q times its weight minus p times its length, at least zero,
so no cycle has a mean below p / q.

`Instance::check_mean_cycle` confirms a `MeanCycle` from the input alone. It requires, in
this order:

1. A cycle that `single_source::Instance::check_cycle` accepts: at least one edge and at
   most n, from a start that is a node, each edge of finite weight and leaving the node where
   the one before it ends, the last back into the start.
2. A cycle whose weight over its length equals the claimed mean, as rationals.
3. A potential per node.
4. Every edge of finite weight with a reduced weight that is not negative, for the claimed
   mean's p and q.

It computes the reduced weights in `i128`, so it is exact for any claim. A claim is refused
with `min_mean_cycle::Violation`. The potentials belong to the claimed mean's own terms: a
mean of 2 / 6 needs potentials for the weights 6w − 2, not those of 1 / 3.

`Instance::check_acyclic` confirms an order: each node once, and every edge of finite weight
from an earlier node to a later one, so that a self-loop of finite weight is refused.

## Range

The weights qw − p are the original weights scaled by up to n. `Instance::new` applies the
[range rule](path-search-bellman-ford.md#range) of the single-source problems to them, with
2nW in place of W: with k = 4n rounded up to a power of two and W the largest magnitude of a
finite weight, 2knW must stay below `i64::MAX`. It refuses weights that break the rule as
`PathError::Overflow`. With two nodes the largest magnitude accepted is 2⁵⁸ − 1, where the
single-source rule accepts 2⁶⁰ − 1.

That keeps every sum of a solve below 8n²W ≤ 2knW in magnitude. A cycle's weight is at most
nW and its length at most n, so a scaled weight is at most 2nW. A distance is a sum along at
most n − 1 arcs, and one improvement step adds at most another n, so it stays below 4n²W.
Scaled to another mean, a component's potentials span at most 4n²W, and the offsets along a
chain of components add those spans and one scaled weight per arc between them, so every
potential is at least −6n²W. The scaling and the comparisons of means use `i128`.

## The oracle

`campion_path_search::brute_force::minimum_cycle_mean` is Karp's algorithm, which shares
nothing with Howard's. Let D_k(v) be the least weight of a walk of exactly k arcs that ends
at v, starting anywhere. The least mean is the least, over the nodes with a walk of n arcs,
of the greatest (D_n(v) − D_k(v)) / (n − k) over the k below n. It returns `None` when the
digraph has no cycle. It computes the rows twice, once to reach D_n and once to compare, so
it takes O(nm) time and O(n) space.

Tests compare Howard's mean with Karp's on generated digraphs of up to seven nodes with
weights from −3 to 5, infinite edges, self-loops, parallel arcs and several strongly
connected components, and on larger random digraphs of 60 nodes. Every result passes its
check, and permuting the edges leaves the mean unchanged.

## Command line

```sh
cargo run --release -p campion-cli -- path-search min-mean-cycle crates/campion-path-search/tests/fixtures/negative-cycle-sp.dimacs
```

```text
status: Optimal
cost: -0.500000
assignment: 1 2
```

`campion path-search min-mean-cycle` reads a DIMACS `p sp` file, which may be compressed as
`.gz`, `.xz` or `.zst`, and `--json` prints the run record. The assignment is the cycle's
edge ids, counting from zero in file order.

The run record holds the mean with `digits` 6: its cost is the mean rounded half-to-even to
six decimal digits, round(mean × 10⁶) as an `i64`. A cycle of 128 arcs and weight 1 has mean
1/128 = 0.0078125, recorded as 7812, and with weight 3 the mean 3/128 = 0.0234375 is
recorded as 23438. A mean whose scaled form does not fit in an `i64` is an error. A digraph
with no cycle, such as `crates/campion-path-search/tests/fixtures/dag-sp.dimacs`, prints
`status: Infeasible` and exits with code 3, because the run record has no place for the
order. Weights out of range print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::Digraph;
use campion_path_search::min_mean_cycle::{Instance, MinMeanCycleOutcome, solve};

// Nodes 0 and 1 form a cycle of mean 3 / 2, and node 2 a self-loop of mean 2.
let graph = Digraph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 2, 2])?;
let instance = Instance::new(&graph, &[1, 2, 0, 2])?;

match solve(&instance) {
    MinMeanCycleOutcome::Optimal(found) => {
        assert_eq!((found.mean.weight(), found.mean.arcs()), (3, 2));
        assert_eq!(instance.check_mean_cycle(&found), Ok(()));
    }
    MinMeanCycleOutcome::Infeasible { order } => {
        assert_eq!(instance.check_acyclic(&order), Ok(()));
    }
}
```

## Python

`campion.path_search.min_mean_cycle` takes a `campion.graph.Digraph` and a weight per edge.
This is the instance of the Rust example, and then the chain of the module's example:

```python
from campion import graph, path_search

# Nodes 0 and 1 form a cycle of mean 3 / 2, and node 2 a self-loop of mean 2.
digraph = graph.Digraph(3, [0, 1, 1, 2], [1, 0, 2, 2])

found = path_search.min_mean_cycle(digraph, [1, 2, 0, 2])
print(found.mean, found.start, found.edges, found.potentials)

chain = graph.Digraph(3, [0, 1], [1, 2])
print(path_search.min_mean_cycle(chain, [1, 2]).nodes)
```

```text
3/2 0 [0 1] [ 0 -1 -4]
[0 1 2]
```

Weights must be `int64` in the machine's byte order, and nothing is cast implicitly, so a
list of integers works and floats raise `TypeError`, as does a `Graph`. `graph.INF` makes an
edge absent. A `MeanCycle` holds the mean as a `fractions.Fraction`, the cycle's own
`weight` and `arcs`, its `start` and `edges` in cycle order, and the `potentials` of the
[certificate](#checking-a-result), all as in Rust: the arrays are read-only `int64`. A
digraph with no cycle gives a `TopologicalOrder` whose `nodes` are the order. Python has no
checker, so to check a result, use the Rust one. Everything that Rust refuses raises
`ValueError`. The solve releases the GIL and runs to completion.

## C++

`campion::path_search::min_mean_cycle` takes the `Digraph` of `campion/graph` directly, with
a weight per edge. This is the instance of the Rust example, and then the chain of the
module's example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/MeanCycleOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// Nodes 0 and 1 form a cycle of mean 3 / 2, and node 2 a self-loop of mean 2.
const std::array<uint32_t, 4> sources{0, 1, 1, 2};
const std::array<uint32_t, 4> targets{1, 0, 2, 2};
const std::array<int64_t, 4> weights{1, 2, 0, 2};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto found = path_search::min_mean_cycle(*digraph, weights).ok().value();
// found->status() is CycleStatus::Optimal, found->weight() is 3 and found->arcs() 2,
// found->cycle_start() is 0, found->cycle_edges() holds 0 and 1, and
// found->potentials() 0, -1 and -4.

const std::array<uint32_t, 2> chain_sources{0, 1};
const std::array<uint32_t, 2> chain_targets{1, 2};
const std::array<int64_t, 2> chain_weights{1, 2};
auto chain = graph::Digraph::create(3, chain_sources, chain_targets).ok().value();
auto order = path_search::min_mean_cycle(*chain, chain_weights).ok().value();
// order->status() is CycleStatus::Infeasible, and order->order() holds 0, 1 and 2.
```

Weights are `int64_t` only, as in Rust, and a `Graph` is not accepted. `graph::INF` makes an
edge absent. No call keeps a span. The outcome's `status()` is a `CycleStatus`. After
`Optimal`, the mean is `weight()` over `arcs()`, the cycle's own weight and number of edges,
exact as in Rust, `cycle_start()` and `cycle_edges()` are the cycle in order, and
`potentials()` the [certificate](#checking-a-result). After `Infeasible`, only `order()`
has meaning: Rust's topological order. The spans stay valid while the outcome lives. C++
has no checker, so to check a result, use the Rust one.

Each refusal is an error result rather than an exception, a `path_search::PathError`:
`WeightCount` when the weight span does not have one weight per edge, `Overflow` for
weights out of the [range](#range), and `Panic` for a bug. The solve runs to completion.

## Measured results

These figures come from `benchmarks/path-search-min-mean-cycle.toml`, which has a 60-second time
limit. They were measured at commit `b9596edf` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-min-mean-cycle.toml > target/path-search-min-mean-cycle.jsonl
```

| Instance | Nodes | Arcs | Least mean | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-signed-10-2.dimacs` | 10 | 29 | -870 | 65.5 |
| `rooted-gnm-signed-2000-2.dimacs` | 2,000 | 9,999 | -867.777778 | 3,186.208 |
| `rooted-gnm-signed-20000-2.dimacs` | 20,000 | 99,999 | -866.571429 | 69,514.042 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known optimum from Karp's algorithm.

`benchmarks/path-search-min-mean-cycle.toml` holds three generated digraphs from
`rooted_gnm`, a random tree from node 0 with extra random arcs, of 10, 2,000 and 20,000
nodes, with weights from −1000 to 1000. Each has several strongly connected components.
Their known optima come from Karp's algorithm, rounded half-to-even to six decimal digits as
the run record holds them.

## References

- Y. Cochet-Terrasson, G. Cohen, S. Gaubert, M. McGettrick and J.-P. Quadrat, Numerical
  computation of spectral elements in max-plus algebra, IFAC Conference on System Structure
  and Control, 1998.
- A. Dasdan, S. S. Irani and R. K. Gupta, Efficient algorithms for optimum cycle mean and
  optimum cost to time ratio problems, Design Automation Conference, 1999.
- R. M. Karp, A characterization of the minimum cycle mean in a digraph, Discrete
  Mathematics 23, 1978.
