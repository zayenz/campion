# Minimum ratio cycle

Maturity: preview. The module is `campion_path_search::min_ratio_cycle`, reached through the
facade as `campion::path_search::min_ratio_cycle`, and its id in run records is
`path-search.min_ratio_cycle`. Python reaches it as `campion.path_search.min_ratio_cycle`, and
C++ as `campion::path_search::min_ratio_cycle`.

## What it does

Each edge has a weight and a transit time, and the ratio of a cycle is its total weight over
its total time. Howard's policy iteration finds a cycle of least ratio in a `Digraph`, with
potentials that prove no cycle has a lower ratio. A digraph with no cycle has no ratio to
minimise, and the solve returns a topological order instead. With every time one, the ratio
is the [minimum mean](path-search-min-mean-cycle.md). Scheduling uses the least ratio for
cyclic throughput bounds.

`min_ratio_cycle::Instance::new` takes a `Digraph`, an `i64` weight per edge and an `i64`
time per edge. Times may not be negative, and every cycle must take a positive total time,
or it has no ratio: a cycle of edges of finite weight whose times add up to zero is refused
as `RatioError::ZeroTimeCycle`, which holds that cycle. An infinite weight, `i64::MAX`,
makes its edge absent, as everywhere in the crate, so its time does not matter. A self-loop
of finite weight is a cycle of one arc, and parallel edges are kept. Only directed graphs
are taken, as for the mean.

`min_ratio_cycle::solve` returns a `MinRatioCycleOutcome`:

- `Optimal(RatioCycle)` holds the `ratio`, the `cycle` as a `single_source::Cycle` of a
  `start` node and the `edges` in order back to it, and the `potentials`, one per node.
- `Infeasible { order }` holds every node once, in an order in which every edge of finite
  weight runs from an earlier node to a later one.

The ratio is a `Ratio`, the cycle's own weight p over its time q, read with `weight()` and
`time()`. Ratios compare and equal as rationals, so 2 / 4 equals 1 / 2. The library keeps
it exact, and the run record rounds it, as for the mean.

The ratio is a function of the input: permuting the edges leaves it unchanged. The cycle and
the potentials can change with the edge order. A repeated call returns the same result. The
solve runs to completion, so it takes no limits.

## The algorithm

[The algorithm of the minimum mean cycle](path-search-min-mean-cycle.md#the-algorithm), with
each edge's time in place of one; the two share one implementation. The policy cycle of least
ratio p / q gives each arc of weight w and time t the weight q·w − p·t, which is zero in total
around that cycle. When no node can lower its distance under those weights, the distances
certify p / q inside the component.

The components' distances are then combined as for the mean. A component's own ratio
p_c / q_c is at least p / q, so its distances scaled by q / q_c and rounded down certify
p / q inside it. That step needs times that are not negative: q·w − p·t is then at least
q / q_c times q_c·w − p_c·t.

The check for a cycle of zero total time runs before the solve: a self-loop of finite weight
and time zero, or else a cycle that `campion_graph::scc` finds among the edges of finite
weight and time zero.

## Checking a result

Under the potentials d, every arc from u to v of finite weight w and time t has
d(v) ≤ d(u) + q·w − p·t, a reduced weight that is not negative. Around any cycle these add up
to q times its weight minus p times its time, at least zero, so no cycle has a ratio below
p / q.

`Instance::check_ratio_cycle` confirms a `RatioCycle` from the input alone. It requires, in
this order:

1. A cycle that `single_source::Instance::check_cycle` accepts: at least one edge and at
   most n, from a start that is a node, each edge of finite weight and leaving the node where
   the one before it ends, the last back into the start.
2. A cycle whose weight over its time equals the claimed ratio, as rationals.
3. A potential per node.
4. Every edge of finite weight with a reduced weight that is not negative, for the claimed
   ratio's p and q.

It computes the reduced weights in `i128`, so it is exact for any claim. A claim is refused
with `min_ratio_cycle::Violation`. The potentials belong to the claimed ratio's own terms.
`Instance::check_acyclic` confirms an order, as for the mean.

## Range

Let W be the largest magnitude of a finite weight, T the largest time of an edge of finite
weight, or one if that is zero, and k be 4n rounded up to a power of two. `Instance::new`
applies the [range rule](path-search-bellman-ford.md#range) of the single-source problems
with 4n²WT² in place of W: 4kn²WT² must stay below `i64::MAX`. It refuses weights and times
that break the rule as `RatioError::Path(PathError::Overflow)`. With two nodes and every time
one the largest magnitude accepted is 2⁵⁶ − 1, and with weight one the largest time is
2²⁸ − 1. With 20,000 nodes and weights up to 1000, times up to 5 are accepted.

The rule is stricter than the mean's, which has 2nW in place of W. A weight q·w − p·t is at
most S = 2nWT in magnitude, because a cycle's weight is at most nW and its time at most nT.
But a component's own ratio can be as large as nW, when a cycle of heavy arcs takes one unit
of time, and scaling its distances by q / q_c, up to nT, multiplies them by up to nT too. The
offsets along a chain of components add up those spans and one weight per arc between them,
which stays below (2n + 1)·4n²WT².

## The oracle

`campion_path_search::brute_force::minimum_cycle_ratio` enumerates the simple cycles of the
digraph with `campion_graph::cycles::simple_cycles`, keeps those of edges of finite weight,
and returns the least ratio, or `None` when there is none. Every cycle is made of simple
cycles, one of which has a ratio no greater than the whole, so the least over simple cycles
is the least of all. Karp's algorithm, the oracle of the mean, covers unit times only. A
digraph can have exponentially many simple cycles, so the oracle serves small digraphs.

Tests compare Howard's ratio with the oracle's on generated digraphs of up to seven nodes
with weights from −3 to 5, times from 0 to 3, infinite edges, self-loops, parallel arcs and
several strongly connected components, and on random digraphs of 10 nodes and 22 arcs. A
generated digraph with a cycle of zero total time must give the error with such a cycle.
With every time one, the ratio equals Howard's mean. Every result passes its check, and
permuting the edges leaves the ratio unchanged.

## File form

DIMACS has no form with a weight and a time per arc, so `campion_path_search::formats` defines
`p ratio` after the DIMACS `p sp` form, with an Iris spec in
`crates/campion-path-search/formats/ratio.iris`:

```text
c A cycle of weight 2 over time 3 through nodes 1 and 2.
p ratio 3 5
a 1 2 1 2
a 2 1 1 1
a 2 3 4 0
a 3 2 -2 2
a 3 3 5 2
```

A file has a `p ratio NODES ARCS` line, then one `a SOURCE TARGET WEIGHT TIME` line per arc.
The `i`-th `a` line becomes edge `i`. Weights may be negative and times may not. Ids count
from 1, and lines that start with `c` are comments. `formats::read` returns a
`TimedDigraph`, and a read error has the line at fault, the `p` line for a wrong arc count.
`formats::write` writes a validated `min_ratio_cycle::Instance`.

## Command line

```sh
cargo run --release -p campion-cli -- path-search min-ratio-cycle crates/campion-path-search/tests/fixtures/tiny-ratio.dimacs
```

```text
status: Optimal
cost: 0.666667
assignment: 0 1
```

`campion path-search min-ratio-cycle` reads a `p ratio` file, which may be compressed as
`.gz`, `.xz` or `.zst`, and `--json` prints the run record. The assignment is the cycle's
edge ids, counting from zero in file order.

The run record holds the ratio with `digits` 6: its cost is the ratio rounded half-to-even to
six decimal digits, round(ratio × 10⁶) as an `i64`, as for the mean. A ratio whose scaled form
does not fit in an `i64` is an error. A digraph with no cycle, such as
`crates/campion-path-search/tests/fixtures/dag-ratio.dimacs`, prints `status: Infeasible` and
exits with code 3. A cycle of zero total time, as in
`crates/campion-path-search/tests/fixtures/zero-time-ratio.dimacs`, and weights or times out
of range print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_graph::Digraph;
use campion_path_search::min_ratio_cycle::{Instance, MinRatioCycleOutcome, solve};

// Nodes 0 and 1 form a cycle of weight 3 over time 4, and node 2 a self-loop of weight 2
// over time 1.
let graph = Digraph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 2, 2])?;
let instance = Instance::new(&graph, &[1, 2, 0, 2], &[3, 1, 0, 1])?;

match solve(&instance) {
    MinRatioCycleOutcome::Optimal(found) => {
        assert_eq!((found.ratio.weight(), found.ratio.time()), (3, 4));
        assert_eq!(instance.check_ratio_cycle(&found), Ok(()));
    }
    MinRatioCycleOutcome::Infeasible { order } => {
        assert_eq!(instance.check_acyclic(&order), Ok(()));
    }
}
```

## Python

`campion.path_search.min_ratio_cycle` takes a `campion.graph.Digraph`, a weight per edge and
a time per edge. This is the instance of the Rust example:

```python
from campion import graph, path_search

# Nodes 0 and 1 form a cycle of weight 3 over time 4, and node 2 a self-loop of weight 2
# over time 1.
digraph = graph.Digraph(3, [0, 1, 1, 2], [1, 0, 2, 2])

found = path_search.min_ratio_cycle(digraph, [1, 2, 0, 2], [3, 1, 0, 1])
print(found.ratio, found.start, found.edges, found.potentials)
```

```text
3/4 0 [0 1] [ 0 -5 -5]
```

Weights and times are taken as on the [minimum mean cycle's
page](path-search-min-mean-cycle.md#python), `int64` only. A `RatioCycle` holds the ratio as
a `fractions.Fraction`, the cycle's own `weight` and `time`, its `start` and `edges`, and the
`potentials` of the [certificate](#checking-a-result), as in Rust. A digraph with no cycle
gives a `TopologicalOrder`. Everything that Rust refuses raises `ValueError`, a cycle of zero
total time included, with the message that the command line prints.

## C++

`campion::path_search::min_ratio_cycle` takes the `Digraph` of `campion/graph` directly, with
a weight and a time per edge. This is the instance of the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/path_search/RatioCycleOutcome.hpp>
#include <campion/path_search/free_functions.hpp>

namespace graph = campion::graph;
namespace path_search = campion::path_search;

// Nodes 0 and 1 form a cycle of weight 3 over time 4, and node 2 a self-loop of weight 2
// over time 1.
const std::array<uint32_t, 4> sources{0, 1, 1, 2};
const std::array<uint32_t, 4> targets{1, 0, 2, 2};
const std::array<int64_t, 4> weights{1, 2, 0, 2};
const std::array<int64_t, 4> times{3, 1, 0, 1};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto found = path_search::min_ratio_cycle(*digraph, weights, times).ok().value();
// found->status() is CycleStatus::Optimal, found->weight() is 3 and found->time() 4,
// found->cycle_start() is 0, found->cycle_edges() holds 0 and 1, and
// found->potentials() 0, -5 and -5.
```

Weights and times are `int64_t` only, taken as on the [minimum mean cycle's
page](path-search-min-mean-cycle.md#c). After `Optimal`, the ratio is `weight()` over
`time()`, the cycle's own totals, with the cycle and the `potentials()` of the
[certificate](#checking-a-result) as for the mean. After `Infeasible`, only `order()` has
meaning.

Each refusal is a `path_search::PathError`: `WeightCount`, `Overflow` for weights and times
out of the [range](#range), `TimeCount` when the time span does not have one time per edge,
`NegativeTime`, `ZeroTimeCycle` for a cycle of zero total time, and `Panic` for a bug. The
error does not carry the zero-time cycle, which Rust's error holds; the command line prints
it.

## Measured results

These figures come from `benchmarks/path-search-min-ratio-cycle.toml`, which has a 60-second time
limit. They were measured at commit `b9596edf` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS. The time is that of the solve alone, from one run of each
instance. To reproduce them, run this from a clean checkout. The output is evidence, so it
is not committed.

```sh
just bench benchmarks/path-search-min-ratio-cycle.toml > target/path-search-min-ratio-cycle.jsonl
```

| Instance | Nodes | Arcs | Least ratio | Microseconds |
|---|---:|---:|---:|---:|
| `rooted-gnm-timed-10-2.dimacs` | 10 | 29 | -374.777778 | 25.375 |
| `rooted-gnm-timed-2000-2.dimacs` | 2,000 | 9,999 | -477.066667 | 4,067.875 |
| `rooted-gnm-timed-20000-2.dimacs` | 20,000 | 99,999 | -488.95 | 50,299.083 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known value.

`benchmarks/path-search-min-ratio-cycle.toml` holds three generated digraphs from
`rooted_gnm`, a random tree from node 0 with extra random arcs, of 10, 2,000 and 20,000
nodes, with weights from −1000 to 1000 and times from 1 to 5, or from 0 to 4 on the
smallest. Each has several strongly connected components. The oracle gives the known optimum
of the smallest. The oracle cannot enumerate the cycles of the larger two, so their known
values are regression values, Howard's own results with their certificates checked, which
prove them optimal. All are rounded half-to-even to six decimal digits as the run record
holds them.

## References

- Y. Cochet-Terrasson, G. Cohen, S. Gaubert, M. McGettrick and J.-P. Quadrat, Numerical
  computation of spectral elements in max-plus algebra, IFAC Conference on System Structure
  and Control, 1998.
- A. Dasdan, S. S. Irani and R. K. Gupta, Efficient algorithms for optimum cycle mean and
  optimum cost to time ratio problems, Design Automation Conference, 1999.
- D. B. Johnson, Finding all the elementary circuits of a directed graph, SIAM Journal on
  Computing 4(1), 1975, which the oracle's enumeration uses.
