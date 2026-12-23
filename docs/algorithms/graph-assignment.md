# Minimum-cost assignment

Maturity: preview. The module is `campion_graph::assignment`, reached through the facade
as `campion::graph::assignment`, and its id in run records is `graph.assignment`. Python
reaches its sparse form as `campion.graph.minimum_assignment`, and C++ as
`campion::graph::minimum_assignment` and the workspaces `Int64AssignmentWorkspace` and
`Int64DenseAssignmentWorkspace`, with their `Float64` twins. Python reaches forced-pair
costs as `campion.graph.forced_pair_costs` and `campion.graph.dense_forced_pair_costs`.

## What it does

An assignment is a matching of a bipartite graph that covers every node of its
smaller side. This solver finds one of least total cost. With equal sides that is a
perfect matching. On a tie, the left side, or the matrix rows, count as the smaller
side.

There are two forms of input:

- `assignment::minimum_assignment` takes a `Graph`, its `Sides` and a cost per edge,
  and suits sparse problems. It returns an `Assignment`: the chosen `edges` in
  ascending id order, a potential per node, the `cost` and a count of `scans`.
- `assignment::dense_minimum_assignment` takes `rows`, `columns` and a row-major cost
  slice. It returns a `DenseAssignment`: a column or `None` per row, the potentials of
  the rows and of the columns, the `cost` and `scans`.

Either way the result is an `AssignmentOutcome`, which is `Optimal` or `Infeasible`.
Any `Cost` type serves, and costs may be negative.

### Workspaces and reoptimisation

`assignment::AssignmentWorkspace` and `assignment::DenseAssignmentWorkspace` are the
same solves for a caller that repeats them. Once a solve has warmed one up, it
allocates nothing for an instance no larger than one it has seen, and a result
replaces the one before it. After an infeasible solve only `violator` has meaning.
Their `reoptimise` solves again from the last matching and potentials after some costs
changed, in the manner of the dynamic Hungarian algorithm (Mills-Tettey, Stentz and
Dias, 2007). The instance must have the graph and sides, or the matrix shape, of the
last solve, and `changed` must name every node with a cost that fell or became finite.
Rises and newly forbidden pairs need no declaration. The repair frees each pair that a
change leaves loose and searches only from the freed nodes, so a re-solve after one row
changed often runs a single search, which `searches` counts. It gives the cost of a
solve from scratch, with potentials that `check_potentials` accepts, and its range is
the one below with M taken over every instance since the last solve from scratch. The
`assignment` module documentation gives the full contract.

### Forced-pair costs

Their `compute_forced_costs` gives, from an optimal result, the forced cost of every
pair: the least cost of a complete assignment that uses it. `forced_costs` returns a
row-major matrix for dense input and a cost per edge for sparse input, so unequal-cost
parallel edges get their own costs. On rectangular input, forcing applies to pairs of
the smaller side. A self-loop, a forbidden pair and a pair whose forcing leaves no
complete assignment cost infinity, and after an infeasible result every pair does. One
Dijkstra per row on reduced costs from the optimal potentials, plus one for the free
columns, gives every cost in O(r²c) time on a matrix and O(r(m + r²)) on a graph, with
no allocation once warm. The instance must be that of the last solve or re-solve, and
a solve or re-solve empties the result. The costs need no more range than the solve.

The algorithm starts with Jonker and Volgenant's initialisation, which matches most
rows cheaply, and then runs one shortest augmenting path search, on reduced costs, from
each node of the smaller side that the initialisation left free. On a square problem
the initialisation runs column reduction, reduction transfer and two passes of
augmenting row reduction. A rectangular problem runs only augmenting row reduction,
because the other two steps would give free nodes of the larger side potentials, which
the certificate forbids. On an infeasible problem, augmenting row reduction need not
end, so each pass places at most r² rows again at once, and a fall in potential that
would leave the range below leaves its row to the searches. The `assignment` module
documentation describes the steps.
[Jonker-Volgenant initialisation](#jonker-volgenant-initialisation) gives the
measurements that decided for them.

Each search keeps a list of the columns it has reached, so both forms share one loop.
For r nodes on the smaller side and c on the larger, this takes O(r²c) time on a matrix
and O(r(m + rc)) on a graph of m edges, the initialisation included. No step recurses.
`scans` counts the nodes that the searches after the initialisation scanned, and the workspaces' `searches` counts the
searches. Each search scans at least one node, so more scans than searches means that
searches displaced earlier choices.

The searches follow SciPy's `rectangular_lsap.cpp`, the form that Crouse (2016)
describes, after Jonker and Volgenant (1987), whose initialisation precedes them. The
`assignment` module documentation cites them in full.

## Rectangular shapes and forbidden pairs

The smaller side is always the one that is covered, so nodes of the larger side may
stay free. A matrix with more rows than columns is transposed first, and its free
rows have `None`.

An infinite cost forbids its pair, so the pair is absent. If no assignment covers the
smaller side, the outcome is `Infeasible`, and `violator` holds nodes of that side, in
ascending id order, with fewer neighbours than members. In dense form, row `r` is node
`r` and column `c` is node `rows + c`. A failed search gives this witness at no extra
cost.

Zero nodes on either side give `Optimal` with no pairs and cost zero. A node of the
smaller side with no finite edge gives `Infeasible`, with that node in the witness.

## Parallel edges and self-loops

- A self-loop is inert. It is never chosen.
- Parallel edges stay distinct. A result names the cheapest of a pair's edges, with
  the lowest id on equal costs.
- An isolated node of the larger side stays free, with potential zero.

The result is a function of the input, so a repeated call returns the same result.
Permuting the edges can change which of several optimal assignments comes back. With
`i64` the cost stays the same. With `f64` it can differ by rounding, because totals are
summed in id or row order.

## Range and errors

`Cost::plus` saturates, so the solve refuses costs that could reach the end of the
range, even when the optimum would fit. With r nodes on the smaller side and M the
largest magnitude of a finite cost, kM must stay finite, where k is 16r rounded up to a
power of two. Potentials can reach 2rM, and the proved bound on an intermediate sum is
13rM. The largest `i64` magnitude accepted is 2⁵⁹ − 1 for one node, 2⁵⁷ − 1 for three
and 2⁵⁶ − 1 for eight. Infinite costs and self-loops do not count towards M.

`AssignmentError` gives the reason for a refusal:

- `CostCount`: the slice has the wrong length.
- `InvalidCost`: a cost is NaN or negative infinity, even on a self-loop.
- `Sides`: the sides do not fit the graph.
- `TooManyNodes`: rows and columns together exceed the `u32` range of node ids.
- `Overflow`: the costs are past the range above.

The algorithm runs to completion, so a time limit does not stop it and the runner
refuses a node limit. Through the runner its outcome is optimal or infeasible, and its
`statistics.nodes` is zero, because it counts no search nodes.

## `f64`

The search uses no tolerance, so it always terminates, and the result is a complete
assignment. Rounding may leave it suboptimal. Integer costs stay exact while kM is
below 2⁵³, because every intermediate value is then an integer that `f64` represents
exactly.

The checks below round too, so with `f64` they are advisory. They can refuse a good
result, and they can accept a bad one: potentials of 2¹⁰⁰ hide every cost in the
rounding. They are a proof only when the costs, the potentials and their sums are
integers below 2⁵³.

## Checking a result

`assignment::Instance` and `assignment::DenseInstance` read the raw input and share
nothing with the search. They have three checks, and these differ in what they prove.

Both implement `campion_core::SolutionChecker`. This confirms that a claim is a
complete assignment and recomputes its cost, in the order the solver sums it. It does
not prove the assignment optimal.

`check_potentials` does prove it, on `i64` always and on `f64` only as the section
above says. With p the potential of a node, it requires:

1. p(a) + p(b) ≤ c on every pair of nodes a and b with a finite cost c, parallel edges
   included.
2. p(a) + p(b) = c on every chosen pair.
3. If the sides differ in size, p ≤ 0 on every node of the larger side, and p = 0 on
   every free node of that side.

Write u for the potentials of the smaller side and v for those of the larger. Any
complete assignment costs at least Σu plus the v of the nodes it uses, by condition 1,
which is at least Σu + Σv, because v ≤ 0. The chosen assignment costs exactly Σu + Σv,
by conditions 2 and 3. Conditions 1 and 2 alone do not prove a rectangular claim: the
1 × 2 matrix `[5, 1]` with the first column claimed has tight potentials u = 5 and
v = (0, −4). With equal sides no node is free, so condition 3 is skipped, and a
certificate shifted by a constant passes.

The check also refuses a potential so large that its slack could saturate, because a
saturated slack could pass.

`check_violator` proves an infeasible outcome. Its nodes must be distinct, on the
smaller side, and have fewer neighbours than members. The side matters, because the
larger side need not be covered: in `[5, inf]` the second column has no neighbours, and
the row still has a partner.

`assignment::Violation` gives the reason for a refusal. `check` also refuses a claim
whose cost is wrong.

## The oracle

`campion_graph::brute_force::assignment_cost` and `dense_assignment_cost` try every
way to give the nodes of the smaller side distinct partners, and tests compare the
solver with them. They return `None` if no complete assignment exists. Above
`MAX_ASSIGNMENT_NODES`, which is 10 nodes on either side, they return `TooManyNodes`
without searching. With `f64` a total can differ from the solver's by rounding. They
are library functions beside the spanning forest oracle, with no adapter or command of
their own.

## When to use it

Use it for a least-cost assignment. Use the dense form for a full matrix, and the
sparse form when most pairs are absent. Use `matching::maximum_bipartite_matching` when
costs do not matter. Use the oracle in tests and not as a solver.

## Command line

```sh
cargo run --release -p campion-cli -- graph assignment crates/campion-graph/tests/fixtures/tiny-asn.dimacs
```

```text
status: Optimal
cost: 3
assignment: 0 1
```

`campion graph assignment` reads a DIMACS `p asn` file, which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do. The
`cost` line gives the assignment's cost, and the `assignment` line lists the chosen
edges' ids, which count from zero in file order. An arc whose cost is
`9223372036854775807` is infinite, so it is absent.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. An infeasible instance prints `status: Infeasible` and exits with code 3. The
run record has no place for the witness, which only the library returns. Costs past the
range print an error and exit with code 1, as does an instance that cannot be read.

## Rust

The crate is not published yet, so depend on it by path, or on the facade.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_graph::assignment::{AssignmentOutcome, Instance, minimum_assignment};
use campion_graph::{EdgeId, Graph, Sides};

let graph = Graph::from_edges(4, &[0, 0, 1, 1], &[2, 3, 2, 3])?;
let sides = Sides::new(&graph, vec![false, false, true, true])?;
let costs = [1, 2, 1, 9];

let AssignmentOutcome::Optimal(found) = minimum_assignment(&graph, &sides, &costs)? else {
    panic!("the graph has a perfect matching");
};
assert_eq!(found.edges, [EdgeId::new(1), EdgeId::new(2)]);

let instance = Instance::new(&graph, &sides, &costs)?;
let claimed = Solution::new(found.edges.clone(), found.cost).unwrap();
assert_eq!(instance.check(&claimed), Ok(()));
assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
```

## Python

`campion.graph` builds a `Graph` from a node count and two arrays of edge ends, and
`minimum_assignment` solves it, given the sides and a cost per edge. This is the
instance of the Rust example:

```python
from campion import graph

bipartite = graph.Graph(4, [0, 0, 1, 1], [2, 3, 2, 3])

found = graph.minimum_assignment(bipartite, [False, False, True, True], [1, 2, 1, 9])
print(found.cost, found.edges, found.potentials)

forbidden = graph.minimum_assignment(bipartite, [False, False, True, True], [1, 2, graph.INF, graph.INF])
print(forbidden.nodes)
```

```text
3 [1 2] [ 2  2 -1  0]
[1]
```

Python solves the sparse form only, though forced-pair costs take either form. The ends
may be NumPy arrays of any integer dtype or lists of integers. `is_right` holds one
`bool` per node, `True` for the right side, as a list or a NumPy `bool` array, and its
elements are not cast. The dtype of the costs chooses the cost type, which must be
`int64` or `float64` in the machine's byte order, and nothing is cast implicitly. A list
becomes the array NumPy gives it. An infinite cost is `graph.INF` in an `int64` array and
`math.inf` in a `float64` array.

An optimal result is an `Assignment`, with the fields of Rust's. `edges` is a read-only
`int64` array in ascending order, `potentials` a read-only array of the costs' dtype,
`cost` an `int` or a `float`, and `scans` an `int`. They match Rust's exactly, and on
`float64` they round as they do in Rust, so the assignment can be suboptimal and the
potentials prove it only as [the `f64` section](#f64) says. An infeasible result is a
`HallViolator`, whose `nodes` are a read-only `int64` array of Rust's `violator`. Python
has no checker, so to check an assignment, use the Rust one.

`forced_pair_costs` takes the same input and returns, per edge, its
[forced cost](#forced-pair-costs), and `dense_forced_pair_costs` takes a two-dimensional
cost array and returns them as a list per row. Each call solves once, so Python has no
workspace. Where Rust's forced cost is infinite, the list holds `None`, so a pair that no
complete assignment can use stays apart from a finite but expensive one:

```python
bipartite = graph.Graph(4, [0, 0, 0, 1], [2, 2, 3, 3])
print(graph.forced_pair_costs(bipartite, [False, False, True, True], [1, 4, 2, 3]))
print(graph.dense_forced_pair_costs([[1, 2, graph.INF], [3, graph.INF, graph.INF]]))
```

```text
[4, 7, None, 4]
[[None, 5, None], [5, None, None]]
```

The costs are Python `int` or `float` values, as the dtype chooses. After an infeasible
solve every entry is `None`.

Everything that Rust refuses raises `ValueError`: an unknown node in the graph, ends that
do not pair up, sides that do not fit the graph, the wrong number of costs, an invalid
cost, or costs past [the range](#range-and-errors). A node id outside 32 bits and an
array that is not one-dimensional do too. Another dtype raises `TypeError`, as do sides
that are not a sequence of `bool` and a `Digraph`. The solve releases the GIL and runs to
completion, so Ctrl-C has no effect until it returns.

## C++

`campion/graph` builds a `Graph` from a node count and two spans of edge ends, and
`minimum_assignment` solves it, given the sides and a cost per edge. This is the instance
of the Rust example:

```cpp
#include <campion/graph/Graph.hpp>
#include <campion/graph/Int64AssignmentOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

const std::array<uint32_t, 4> sources{0, 0, 1, 1};
const std::array<uint32_t, 4> targets{2, 3, 2, 3};
const std::array<bool, 4> is_right{false, false, true, true};
const std::array<int64_t, 4> costs{1, 2, 1, 9};

auto bipartite = graph::Graph::create(4, sources, targets).ok().value();
auto found = graph::minimum_assignment(*bipartite, is_right, costs).ok().value();
// found->status() is AssignmentStatus::Optimal, found->cost() is 3, and
// found->edges() holds 1 and 2.
```

`minimum_assignment` takes the sparse form. `is_right` holds one `bool` per node, `true`
for the right side. An `int64_t` cost span returns an `Int64AssignmentOutcome`, and a
`double` span a `Float64AssignmentOutcome`, and nothing is converted implicitly. An infinite cost is
`graph::INF` in an `int64_t` span and `std::numeric_limits<double>::infinity()` in a
`double` span. No call keeps a span.

The outcome's `status()` is an `AssignmentStatus`. After `Optimal`, its `edges()`,
`potentials()`, `cost()` and `scans()` are Rust's fields, with the edges as `uint32_t`
ids, and `violator()` is empty. After `Infeasible`, only `violator()` has meaning: Rust's
`violator`, as `uint32_t` ids. The spans stay valid while the outcome lives. The results
match Rust's exactly, and on `double` they round as they do in Rust, so the assignment
can be suboptimal and the potentials prove it only as [the `f64` section](#f64) says. C++
has no checker, so to check an assignment, use the Rust one.

Each refusal is an error result rather than an exception. The sides are checked before
the costs. `TooManyNodes` and `UnknownNode` come only from the workspaces below.

- `AssignmentError::FlagCount`: `is_right` does not have one flag per node.
- `AssignmentError::EdgeInsideSide`: an edge other than a self-loop has both ends on one
  side, even if its cost is infinite.
- `AssignmentError::CostCount`: the cost span does not have one cost per edge.
- `AssignmentError::InvalidCost`: a cost is NaN or negative infinity, even on a
  self-loop.
- `AssignmentError::Overflow`: costs past [the range](#range-and-errors), whose largest
  `int64_t` magnitude is 2⁵⁹ − 1 for one node on the smaller side.
- `AssignmentError::TooManyNodes`: a dense workspace's rows and columns together number
  2³² or more.
- `AssignmentError::UnknownNode`: `reoptimise` names a changed node that the instance does
  not have.
- `AssignmentError::Panic`: Campion panicked, which is a bug, and a workspace's results
  have no meaning until its next solve.

`Graph::create` refuses its input with the `GraphError` values that
[Kruskal's page](graph-kruskal.md#c) lists. The solve runs to completion.

### Workspaces in C++

For propagation loops and other repeated solves, C++ has both workspaces as opaque
handles that keep their buffers between calls. `Int64AssignmentWorkspace` takes a `Graph`,
`is_right` and a cost per edge, as `minimum_assignment` does, and
`Int64DenseAssignmentWorkspace` takes `rows`, `columns` and `rows * columns` costs in
row-major order. Each has `solve`, `reoptimise`, which also takes the ids of the changed
nodes, and `compute_forced_costs`, and each returns an `AssignmentStatus` or nothing, or
an `AssignmentError`. The results then stay in the workspace until the next call:
`edges()` or `columns()`, the potentials, `cost()`, `scans()`, `searches()` and
`violator()`. A dense `columns()` holds, per row, its column as an `int64_t`, or −1 for a
free row. A refusal keeps the previous result, except after `Panic`.

```cpp
#include <campion/graph/Int64DenseAssignmentWorkspace.hpp>

auto workspace = graph::Int64DenseAssignmentWorkspace::create();
std::array<int64_t, 9> costs{4, 1, 3, 2, 0, 5, 3, 2, 2};
workspace->solve(3, 3, costs);
// workspace->columns() holds 1, 0 and 2.

// Forbidding a chosen pair is a rise, which needs no declaration.
costs[1] = graph::INF;
workspace->reoptimise(3, 3, costs, {});
// workspace->cost() is 6.

// Column 2 is node 5, and a cost that falls in it needs a declaration.
costs[5] = -1;
const std::array<uint32_t, 1> changed{5};
workspace->reoptimise(3, 3, costs, changed);
// workspace->columns() holds 0, 2 and 1.
```

After `compute_forced_costs`, `forced_costs()` holds a cost per edge, or per pair in
row-major order, and `completable()` a `bool` for each, which is false where no complete
assignment uses the pair, so its forced cost would be infinite in Rust. Read a forced
cost only where its flag is true, which tells a pair with no completion apart from a
finite but large forced cost. A solve or re-solve empties both.

## Measured results

These figures come from `benchmarks/graph-assignment.toml`, which has a 60-second time limit.
They were measured at commit `e87f4d8e` on an Apple M1 Max with 10 logical cores and 64 GiB
of memory, running macOS. The time is that of the solve alone, from one run of each
instance. Other work shared the machine, at a load average of about 550, so single times
can be several times the medians of [the initialisation study](#jonker-volgenant-initialisation),
as on `assignment-2000-1.dimacs` and `assignment-geometric-1000-1.dimacs`. To reproduce
them, run this from a clean checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/graph-assignment.toml > target/graph-assignment.jsonl
```

| Instance | Left × right | Edges | Cost | Microseconds |
|---|---:|---:|---:|---:|
| `assignment-8-1.dimacs` | 8 × 8 | 30 | -149212 | 77.083 |
| `assignment-1010-1.dimacs` | 1,010 × 1,000 | 12,000 | -36074406 | 2,728.041 |
| `assignment-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | -76015326 | 119,425.000 |
| `assignment-ties-8-1.dimacs` | 8 × 8 | 30 | 27 | 6.125 |
| `assignment-ties-1000-1.dimacs` | 1,000 × 1,000 | 12,000 | 858 | 3,233.542 |
| `assignment-ties-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | 1385 | 20,009.542 |
| `assignment-geometric-8-1.dimacs` | 8 × 8 | 30 | 2897741 | 5.042 |
| `assignment-geometric-1000-1.dimacs` | 1,000 × 1,000 | 12,000 | 216398928 | 43,283.875 |
| `assignment-geometric-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | 414366901 | 11,496.875 |
| `assignment-product-8-1.dimacs` | 8 × 8 | 30 | 138 | 5.125 |
| `assignment-product-1000-1.dimacs` | 1,000 × 1,000 | 12,000 | 172358356 | 192,128.709 |
| `assignment-product-2000-1.dimacs` | 2,000 × 2,000 | 28,000 | 1364792746 | 390,515.208 |

All twelve runs finished with an optimal outcome and no contradiction.

The manifest holds twelve generated instances, three of rising size in each of four cost
classes. A file of `p asn` is sparse, so the manifest measures the sparse form. Each
class has an 8 × 8 entry with 30 edges, a 1,000 × 1,000 entry with 12,000 and a
2,000 × 2,000 entry with 28,000, except that the first class's middle entry has 1,010
nodes on the left, so its smaller side is the right side.

- Uniform costs from −50,000 to 50,000, the entries named `assignment-<size>-1`.
- A low range, uniform costs from 0 to 9, with many ties.
- Geometric costs: each node is a random point in a square of side 1,000,000, and an
  edge costs the rounded distance between its ends' points, from
  `generators::point_distances`.
- McGeoch's product costs, i × j for the positions i and j of an edge's ends within
  their sides, from `generators::product_costs` with a factor C of 1. Every row prefers
  the same columns, so searches displace many earlier choices.

The 8 × 8 entries' optima come from the oracle. The others are too large for it, so
their known values are regression values, the solver's own results accepted by its
checker. Agreement with those catches regressions, and `just crosscheck` compares every
entry with SciPy. The manifest's test also solves each entry again through the library
and checks its potentials, which prove the cost optimal. It asserts that the searches
that the initialisation leaves on the larger entries scan more than five rows each, so
that no class is trivially easy.

## Jonker-Volgenant initialisation

The solver first had no initialisation phase. This comparison decided whether Jonker
and Volgenant's column reduction, reduction transfer and augmenting row reduction join
it. The protocol was fixed before measuring:

- Instances: every entry of `benchmarks/graph-assignment.toml`, the three original
  uniform entries and the nine of the new low-range, geometric and product classes.
- Variants: the solver without initialisation and the solver with it, built from the
  same checkout, which differed only in the call that runs the initialisation.
- Repetitions: 11 runs of `just bench benchmarks/graph-assignment.toml` per variant,
  interleaved, one run of each variant in turn.
- Statistic: the median of the solve times that the run records report, per instance
  and variant.
- Threshold: keep the initialisation only if its median is at least 10% lower on each
  new entry of 1,000 nodes or more a side, and at most 3% higher on each original entry
  of that size. The 8 × 8 entries take microseconds, so they are reported but not
  judged.

The runs were made on 2026-12-01, on the dirty checkout of the task, on an Apple M1 Max
with 10 logical cores and 64 GiB of memory, running macOS. Other work shared the
machine, at a load average far above its core count, so single runs varied by up to a
factor of five. Interleaving spread that load over both variants, and the differences
below are much larger than the spread.

| Instance | Without (µs) | With (µs) | Change |
|---|---:|---:|---:|
| `assignment-8-1.dimacs` | 12.2 | 13.1 | +6.8% |
| `assignment-1010-1.dimacs` | 12,950.7 | 2,761.6 | −78.7% |
| `assignment-2000-1.dimacs` | 134,537.2 | 9,354.0 | −93.0% |
| `assignment-ties-8-1.dimacs` | 4.9 | 4.7 | −5.1% |
| `assignment-ties-1000-1.dimacs` | 7,669.6 | 3,259.5 | −57.5% |
| `assignment-ties-2000-1.dimacs` | 101,291.9 | 19,785.2 | −80.5% |
| `assignment-geometric-8-1.dimacs` | 5.1 | 4.4 | −13.1% |
| `assignment-geometric-1000-1.dimacs` | 60,791.3 | 3,800.2 | −93.7% |
| `assignment-geometric-2000-1.dimacs` | 248,229.2 | 11,244.9 | −95.5% |
| `assignment-product-8-1.dimacs` | 6.0 | 4.8 | −20.1% |
| `assignment-product-1000-1.dimacs` | 350,610.8 | 131,567.7 | −62.5% |
| `assignment-product-2000-1.dimacs` | 1,968,176.7 | 505,154.2 | −74.3% |

Every run of both variants finished optimal with no contradiction. The initialisation
cut the median by 57% to 96% on the new entries and by 79% and 93% on the original
ones, the rectangular 1,010 × 1,000 entry included, which runs only augmenting row
reduction. It meets the threshold, so the solver keeps it, and the variant without it
is gone.

Before these runs, single runs with a smaller limit on repeated placements, r per pass,
were up to four times slower on the product entries than with no limit. The limit of r²
per pass was chosen from those runs. On these instances neither it nor the floor on
potentials is ever reached.

These are comparison figures from a dirty checkout. [Measured results](#measured-results)
gives those of a clean commit.
