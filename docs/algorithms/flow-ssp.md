# Successive shortest paths

Maturity: preview. The module is `campion_flow::ssp`, reached through the facade as
`campion::flow::ssp`, and its id in run records is `flow.ssp`. Python reaches it as
`campion.flow.ssp` and `campion.flow.SspWorkspace`, and the builders as
`campion.flow.transportation`, `b_matching` and `semi_assignment`. C++ reaches it as
`campion::flow::ssp` and the `SspWorkspace` handles, and the builders as
`campion::flow::transportation`, `b_matching` and `semi_assignment`.

## What it does

Successive shortest paths finds a minimum-cost flow: given a `campion_flow::Network`, it
sends each node's supply to the nodes that demand it, keeping every edge's flow between its
lower bound and its capacity, at the least total cost. It keeps node potentials under which
no residual arc has a negative reduced cost, and sends flow along a shortest residual path
from a node with supply left to a node with demand left, one path at a time, until every
supply is met.

The network, its range rule, the certificates and the checks belong to
`campion_flow::network`, which every solver of the crate shares. `ssp::solve` takes a network
with `i64` or `f64` costs and returns a `FlowOutcome`, or `ssp::Rounding`, which only `f64`
can give. A solve takes these steps:

1. Every flow starts at its lower bound, which leaves each node an excess still to send or a
   deficit still to receive.
2. Bellman-Ford over the infinite edges alone fits the potentials to them, or finds a
   negative cycle of infinite edges.
3. Every finite edge with a negative reduced cost is saturated.
4. Each phase runs Dijkstra's algorithm over the residual arcs with reduced costs, from every
   node with excess until the first node with a deficit settles, and sends as much as the
   path allows. The heap is `campion-graph`'s `FourAryHeap`, with lazy deletion.
5. For an unbounded network, a cost-blind search for any feasible flow replaces step 4.

At the end the potentials are recentred: each becomes the least cost of a residual path that
ends at its node, which a final search from every node computes.

Each phase sends at least one unit, so there are at most as many phases as there are units
of excess after step 3, each in O(m log m) time for m edges. That suits networks that need
few paths, though network simplex was faster from scratch on every network of
[the comparison](#compared-with-network-simplex-and-or-tools), and SSP's strength is
re-solving after small changes. The solve runs to completion, so it takes no limits.

## Negative costs, infinite capacities, lower bounds and self-loops

- **Negative costs.** Step 3 pays for them up front: an edge whose reduced cost is negative
  is filled to its capacity, and its excess moves from its tail to its head, for step 4 to
  send on or back.
- **Infinite capacities.** An infinite edge is residual whatever its flow, so step 3 cannot
  fill it. Step 2 runs Bellman-Ford over the infinite edges alone, from a virtual source
  joined to every node at distance zero, and lowers each potential by its distance. That
  leaves every infinite edge a reduced cost of at least zero, unless a cycle of them is
  negative.
- **Mixed cycles.** A negative cycle can mix infinite and finite edges. With no supplies, an
  infinite edge from a to b of cost −2 and an edge back of capacity 1 and cost 1 make the
  optimum −1: step 2 gives b the potential −2, under which the edge back has reduced cost
  −1, so step 3 fills it, and step 4 sends that unit on from a to b.
- **Lower bounds.** Step 1 sends them up front. A network can be infeasible through its lower
  bounds alone.
- **Self-loops.** A self-loop with a negative reduced cost is filled and moves no excess, so
  flow goes round it. Parallel edges are kept, each with its own flow.
- **Disconnected parts.** Each part solves on its own, and the potentials of a part that
  sends nothing do not move during step 4.

A network of no nodes has the empty optimal flow.

## Outcomes and certificates

Each outcome carries the certificate that the network's checks confirm:

- **Optimal.** `OptimalFlow` holds a flow per edge and a potential per node under which no
  residual arc has a negative reduced cost.
- **Infeasible.** When a search of step 4 or 5 runs out before reaching a deficit, the nodes
  it did not reach form an `InfeasibleCut`: every arc into them is saturated, so none is
  infinite, every arc out of them is at its lower bound, and they hold every remaining
  deficit, so their net demand exceeds what can enter them.
- **Unbounded.** `UnboundedCycle` holds a feasible flow and a negative cycle of infinite
  edges. The cycle comes from step 2. It does not depend on the flow, but it proves nothing
  alone, so step 5 looks for a feasible flow: from the lower bounds, it sends each excess
  along the fewest residual arcs, as Edmonds and Karp's maximum flow does. If that fails,
  the network is infeasible, and the outcome is the cut, as for step 4.

The optimal cost is a function of the input, so permuting the edges leaves the outcome and
the optimal cost unchanged. The flow and the potentials can change, because ties among paths
are broken by node id and the graph's arc order.

## Unbounded networks on the command line and in benchmarks

The library returns an unbounded network as its own outcome, with its certificate.
`campion_core::Status` has no case for it, so the runner adapter, `campion_flow::runner::Ssp`,
records the status `unknown`, because the network has no optimum, and evidence of the kind
`unbounded_cycle`, which tells it apart from a run that stopped without a proof.
`campion flow min-cost` exits with code 5 for it, apart from code 1 for a file it cannot read:

```sh
cargo run --release -p campion-cli -- flow min-cost crates/campion-flow/tests/fixtures/unbounded.dimacs
```

```text
status: Unknown
evidence: unbounded_cycle
```

campion-bench reports an unbounded run as a contradiction of an entry's `optimum` or
`best_known` value, and as a change of a `regression` value, since it finds no flow.
Manifests hold no unbounded instances.

## The workspace and warm starts

`ssp::SspWorkspace` holds the buffers and the potentials of its last solve. Once it has
solved a network, a solve of a network with no more nodes and no more edges allocates
nothing. Its result is an `SspOutcome`, which borrows the workspace's buffers until its next
call, and `SspOutcome::to_outcome` copies it into a `FlowOutcome`. A test with a counting
allocator shows this, over NETGEN-like networks and small networks of every outcome.

`solve` starts from zero potentials. `solve_warm` starts from the potentials the workspace
holds: those of its last solve, or those that `set_potentials` copied in. That is for a
caller that solves many close networks, such as a cost-based global cardinality constraint
that filters a domain at a time. Warm potentials are never trusted:

- They are used only if there is one per node and each is finite and lies in [−(n − 1)C, 0],
  for C the largest magnitude of a cost of the network being solved. Otherwise the solve
  starts from zeros. Recentred potentials always lie in that range, so the potentials of a
  solve serve the next one on a network of the same nodes and no smaller costs.
- Steps 2 and 3 repair them for the new network, whatever changed among the costs,
  capacities and supplies. Saturating the edges whose reduced cost is negative under the old
  potentials puts flow where the old optimum had it.

A warm solve gives the same outcome and optimal cost as a cold one. Tests show this after
changes of costs, capacities and supplies, and from potentials that are wrong, of the wrong
length or out of range.

### Re-solving over borrowed data

A propagator re-solves on every propagation, as domains close arcs and the cost bound
tightens. Rebuilding a `Network` for each change would clone the digraph, so the workspace
also takes a `campion_flow::NetworkView`: a borrowed `Digraph` with caller-owned slices of
supplies, lower bounds, capacities and costs. `NetworkView::new` makes the checks of
`Network::new`, in the same order, and allocates nothing, so a caller changes its slices in
place and builds a new view before each call.

- `solve_view` solves a view from zero potentials, as `solve` does.
- `solve_warm_view` starts from the saved potentials, as `solve_warm` does.
- `reoptimise` solves a view from the flow and potentials of the last call, whatever it
  returned. It takes the potentials as `solve_warm` does, clamps each held flow into its
  edge's new bounds, and computes the excesses from those flows and the new supplies. Step 3
  also returns every edge with a positive reduced cost to its lower bound, so no residual
  arc has a negative reduced cost, and steps 4 and 5 send only what the change left
  unbalanced.
- `augmentations` returns the number of paths that the last call sent flow along.

Any change of costs, capacities, lower bounds and supplies is allowed, and nothing needs
declaring: each call checks every edge in O(m) time. Any flow within the bounds is a sound
start, because every node with excess is a root of the searches, so the cuts of steps 4 and
5 hold from it. With another number of edges the flows start at their lower bounds. They
also do when the carried flows of the infinite edges exceed their lower bounds by more than
B in total, which keeps every flow within 4B, the margin of the network's range. The
outcome and the optimal cost are those of a solve from scratch, though the flow can be
another one of the same cost.

Tests show that, once warm, building a view and re-solving allocate nothing, with the
network's slices built before measuring and never rebuilt. A differential test applies
sequences of capacity decreases, capacity increases and cost changes to small and NETGEN-like
networks, through optimal, infeasible and unbounded results, and checks every re-solve
against a solve from scratch and the checks. Closing one edge of a NETGEN-like network makes
a re-solve send fewer paths than a solve from scratch.

## Transportation, b-matching and semi-assignment

`campion_flow::bipartite` builds three problems over a `Network` and solves them with
successive shortest paths. They have no solver id, command or manifest of their own. Each
problem has rows and columns, and a `Link` per row and column pair that it may use, with a
cost per unit:

- **Transportation.** Each row has a supply and each column a demand, with equal totals.
  Shipments of at least zero along the links meet every supply and demand exactly, at least
  cost. Unequal totals are the error `BuildError::Unbalanced`. The solution is a shipment per
  link.
- **Bipartite b-matching.** Each row and column has a degree b. A perfect b-matching is a set
  of links on which each row and column lies exactly b times. The solution is the chosen
  links. If no perfect b-matching exists, the outcome is infeasible, also when the row and
  column degrees have different totals.
- **Semi-assignment.** Each row is assigned to exactly one column along a link, and each
  column's count of rows lies within its `Quota` of a lower and an upper bound. The solution
  is a column per row. This is the core of a global cardinality constraint with costs.

`solve` returns a `BipartiteOutcome`: the solution, its cost and the `OptimalFlow` of the network that
proves it, or the `InfeasibleCut` that proves there is none. A cost that does not fit the cost
type is the error `CostOverflow`. For R rows, row r is node r of the network and column c is
node R + c, and edge i is link i, from its row to its column:

- Transportation gives each row its supply and each column its demand as a negative supply,
  and each link an infinite capacity.
- b-matching and semi-assignment form a circulation through a hub, the last node, with every
  supply zero. Each link has capacity 1. An edge from the hub to each row fixes the row's
  degree, or 1, by equal lower bound and capacity, and an edge from each column back to the
  hub fixes its degree or bounds it by its quota.

No cycle of these networks is made of infinite edges, so none is unbounded. `network` exposes
the network, so a caller can solve it with its own `SspWorkspace`, warm or cold, and read the
flow back with `shipments`, `chosen_links` or `columns`.

Tests compare the builders with the oracle on small generated problems, b-matching and
semi-assignment also with exhaustive search, and transportation with unit supplies and
demands and semi-assignment with unit quotas with `campion_graph::assignment` on square
problems. Each solution read back meets its problem and has the reported cost. A property
test shows that permuting the rows, the columns and the links leaves the optimal cost
unchanged.

## Checking a result

The checks of `Network` confirm each outcome from the network alone, and share no code with
the solve. `check_optimal` confirms the flow and its potentials, `check_infeasible` the cut
and `check_unbounded` the flow and the cycle. `Network` also implements
`campion_core::SolutionChecker`, with a flow per edge as the assignment, which confirms that
the flow is feasible and recomputes its cost. The solve does not run the checks itself,
because they allocate. Tests check every result.

## `f64`

On `i64` every step is exact and each check is a proof. On `f64` each operation rounds, so a
search counts a reduced cost that rounding made negative as zero, and the results are optimal
in the arithmetic of `f64`, which is what the checks confirm on `f64`. They are exact when
the costs are integers and every sum stays within 2⁵³: tests show that integer `f64` costs
give the `i64` optimum.

Rounding can make a cycle of infinite edges seem negative in step 2. The check sums a cycle's
costs from zero in cycle order, and a solve that finds a cycle whose sum in that order is not
negative returns `ssp::Rounding`. After recentring, the solver checks the
residual costs again using the checker's arithmetic. If any residual cost
is negative, it returns the same error. Integer objectives use a checked
`i128` sum of products and narrow to a finite `i64` once at the end.

Only successive shortest paths takes `f64` costs. The command, the adapter and the manifests
use `i64`.

## Range

`Network::new` refuses amounts and costs that could overflow a solve, as the module
documentation of `campion_flow::network` describes. For costs, kC must stay finite, for C
the largest magnitude of a cost and k the power of two at or above 4n. With 6 nodes, k is
32, so the largest `i64` cost accepted is (2⁶³ − 1) / 32.

Let P = (n − 1)C, the most that a simple path can cost in magnitude. The module
documentation of `campion_flow::ssp` shows that every potential, reduced cost and distance of
a solve stays within nC + 3P, which is below 4nC, so no sum saturates:

- Starting potentials lie in [−P, 0], and step 2 leaves them in [−2P, 0]. Its Bellman-Ford
  relaxes each round from the distances of the round before, so a distance is the reduced
  cost of a walk of at most n arcs, which telescopes to the walk's cost plus a difference
  of potentials.
- Before step 4 the potentials are recentred if one lies below −P. Recentred potentials lie
  in [−P, 0].
- Step 4 searches from a virtual source whose potential falls by the distance of the deficit
  reached in each phase. A deficit's potential never changes, which keeps the virtual
  source at or above −2P, so every potential stays in [−3P, 0].

Flows stay within the 4B of the network's range, and within 2B when they start at the lower
bounds. A re-solve carries its flows only while those of the infinite edges exceed their
lower bounds by at most B in total. A test solves a network
with costs at the edge of the range, a finite negative cycle, an infinite negative edge,
several phases and an isolated node, warm and cold.

## The oracle

`campion_flow::brute_force::solve` finds a feasible flow by augmenting paths, then cancels
negative residual cycles found by Bellman-Ford until none is left. It shares no code with
successive shortest paths, and above `MAX_ARC_STEPS`, which is 2²⁴ arcs examined, it returns
`TooManyArcSteps`. Its registry entry is `flow.brute_force`, at experimental level.

Tests compare the two on 600 small generated networks with lower bounds, infinite capacities,
negative costs, self-loops, parallel edges and disconnected parts, which give every outcome.
They agree on the outcome and the optimal cost, and every result passes its check. A
property test permutes the edges.

## Command line

```sh
cargo run --release -p campion-cli -- flow min-cost crates/campion-flow/tests/fixtures/tiny.dimacs
```

```text
status: Optimal
cost: 8
assignment: 3 3 1
```

`campion flow min-cost` reads a DIMACS `p min` file, which may be compressed as `.gz`, `.xz`
or `.zst`. `--algorithm` defaults to `ssp`, and `network-simplex` selects
[network simplex](flow-network-simplex.md) instead. The file needs an extension, but any
extension will do. The `assignment` line gives each edge's flow in file order, and the `cost`
line the total cost of the flow. Supplies, bounds, capacities and costs are `i64`, and a
capacity of 9223372036854775807, which is `i64::MAX`, is infinite.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes. An
infeasible network exits with code 3 and an
[unbounded network](#unbounded-networks-on-the-command-line-and-in-benchmarks) with code 5.
A file that cannot be read, a network that `Network::new` refuses and a total cost that
overflows `i64` print an error and exit with code 1. `statistics.nodes` is zero, because the
solve counts no search nodes.

The run record's `evidence` names what an infeasible or unbounded run proved, as the kind
`infeasible_cut` or `unbounded_cycle`, and the summary prints it on an `evidence` line. An
optimal flow has no evidence. By default the witness and the evidence's payload are `null`.
`--record-evidence` keeps the proof of each outcome and adds `record_evidence = "true"` to the
solver configuration:

- An optimal flow keeps its potentials as the witness, one per node in node order. With the
  record's flows they make an `OptimalFlow` that `Network::check_optimal` confirms.
- An infeasible network keeps the cut as the payload `{"inside": [...]}`, whether each node is
  in it, in node order: an `InfeasibleCut` that `Network::check_infeasible` confirms.
- An unbounded network keeps the payload `{"cycle": [...], "flows": [...]}`, the edge ids of
  a negative cycle of infinite edges in cycle order and a feasible flow per edge in file
  order: an `UnboundedCycle` that `Network::check_unbounded` confirms. The cycle needs the
  flow, because a network with such a cycle may still be infeasible.

```sh
cargo run --release -p campion-cli -- flow min-cost crates/campion-flow/tests/fixtures/unbounded.dimacs --record-evidence --json
```

```text
{"schema_version":5,"instance":{"path":"crates/campion-flow/tests/fixtures/unbounded.dimacs","format":"dimacs","sha256":"6ede9615b0dddc64fe47b12b22cb6d27e94fed584160cde43e9fcb875b72df90"},"solver":{"id":"flow.ssp","configuration":{"record_evidence":"true"},"seed":null},"limits":{"time_seconds":null,"nodes":null},"costs":{"type":"i64","digits":0},"direction":"minimise","cost_role":"objective","status":"unknown","solution":null,"bound":null,"witness":null,"evidence":{"kind":"unbounded_cycle","payload":{"cycle":[1,2],"flows":[1,0,0]}},"statistics":{"nodes":0,"elapsed_seconds":0.000041042},"trace":null,"stop":null}
```

The runner adapter selects this with `Ssp::default().record_evidence(true)`.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the `flow`
feature.

```rust
use campion_flow::ssp::{SspOutcome, SspWorkspace, solve};
use campion_flow::{Arc, FlowOutcome, Network};
use campion_graph::Digraph;

// Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose arcs carry
// one unit each.
let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
let arc = |capacity, cost| Arc { lower: 0, capacity, cost };
let network = Network::new(graph.clone(), vec![2, 0, -2], vec![arc(1, 1), arc(1, 1), arc(5, 3)])?;

let FlowOutcome::Optimal(optimal) = solve(&network)? else { panic!("the network is feasible") };
assert_eq!(optimal.flows, [1, 1, 1]);
assert_eq!(network.check_optimal(&optimal), Ok(5));

// A workspace repeats the solve without allocating, and a warm solve starts from the
// potentials of the last one.
let mut workspace = SspWorkspace::new();
workspace.solve(&network)?;
let cheaper = Network::new(graph, vec![2, 0, -2], vec![arc(1, 1), arc(1, 1), arc(5, 1)])?;
let SspOutcome::Optimal { flows, .. } = workspace.solve_warm(&cheaper)? else { panic!("feasible") };
assert_eq!(flows, [0, 0, 2]);
```

## Python

`campion.flow.ssp` takes a `campion.graph.Digraph` directly, with a supply per node and a
capacity, a cost and an optional lower bound per edge. This is the instance of the Rust
example:

```python
from campion import flow, graph

# Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose arcs
# carry one unit each.
digraph = graph.Digraph(3, [0, 1, 0], [1, 2, 2])

optimal = flow.ssp(digraph, [2, 0, -2], [1, 1, 5], [1, 1, 3])
print(optimal.flows, optimal.cost)

# A workspace keeps its potentials, and a warm solve starts from them.
workspace = flow.SspWorkspace()
workspace.solve(digraph, [2, 0, -2], [1, 1, 5], [1, 1, 3])
print(workspace.solve_warm(digraph, [2, 0, -2], [1, 1, 5], [1, 1, 1]).flows)
# Limit the direct arc to one unit and reuse the previous flow.
print(workspace.reoptimise(digraph, [2, 0, -2], [1, 1, 1], [1, 1, 1]).flows)

# Both rows prefer column 0, but column 1 must take at least one of them.
solved = flow.semi_assignment(2, [0, 1], [2, 2], [0, 0, 1, 1], [0, 1, 0, 1], [0, 4, 0, 3])
print(solved.solution, solved.cost)
```

```text
[1 1 1] 5
[0 0 2]
[1 1 1]
[0 1] 3
```

Supplies, lower bounds and capacities are `int64`, and a capacity of `graph.INF` is infinite.
The dtype of the costs chooses the cost type, which must be `int64` or `float64` in the
machine's byte order, and nothing is cast implicitly. A list becomes the array NumPy gives it.
The result is one of three outcomes, whose arrays are read-only:

- `OptimalFlow`, with `flows`, `potentials` of the costs' dtype and `cost`, the total cost.
- `InfeasibleCut`, whose `inside` is `True` for each node of the cut.
- `UnboundedCycle`, with a feasible flow, `flows`, and the edges of the negative cycle,
  `cycle`, in order.

`SspWorkspace` holds a workspace per cost type. All three methods reuse the buffers.
`solve_warm` also reuses the potentials, and `reoptimise` can reuse both the potentials
and the flow, under the rules of [Re-solving over borrowed data](#re-solving-over-borrowed-data):
another graph with as many nodes and edges is solved correctly with little gain, and one
with another number of edges starts from its lower bounds, so nothing checks the graph.
`set_potentials` copies in potentials for the next warm solve or re-solve of that dtype.
Python copies the input columns before releasing the GIL. Calls on the same workspace
run one at a time.

`campion.flow.transportation`, `b_matching` and `semi_assignment` build and solve the three
problems of [Transportation, b-matching and semi-assignment](#transportation-b-matching-and-semi-assignment).
They take the amounts of the rows and columns, then a row, a column and a cost per link, as
three arrays. The result is a `BipartiteSolution`, whose `solution` holds the shipment per
link, the chosen links or the column per row, with its `cost` and the `OptimalFlow` of the
network, `flow`, or an `InfeasibleCut` of the network. Python has no checker, so to check a
result, use the Rust one.

Everything that Rust refuses raises `ValueError`: arrays of the wrong length, an invalid
lower bound or cost, supplies that do not sum to zero, input past the [Range](#range), an
optimal cost that is not a finite cost and, on `float64`, `ssp::Rounding`. So does an array
that is not one-dimensional. Another dtype raises `TypeError`, as does a `graph.Graph`. The
solve releases the GIL and runs to completion, so Ctrl-C has no effect until it returns.

## C++

`campion::flow::ssp` takes the `Digraph` of `campion/graph` directly, with a supply per node and
a capacity, a cost and a lower bound per edge, in the order of the Python arguments. This is the
instance of the Rust example:

```cpp
#include <campion/flow/Int64FlowOutcome.hpp>
#include <campion/flow/Int64SspWorkspace.hpp>
#include <campion/flow/free_functions.hpp>
#include <campion/graph/Digraph.hpp>

namespace flow = campion::flow;
namespace graph = campion::graph;

// Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose arcs carry
// one unit each.
const std::vector<uint32_t> sources{0, 1, 0};
const std::vector<uint32_t> targets{1, 2, 2};
const std::vector<int64_t> supplies{2, 0, -2};
const std::vector<int64_t> capacities{1, 1, 5};
const std::vector<int64_t> costs{1, 1, 3};
const std::vector<int64_t> cheaper{1, 1, 1};
const std::vector<int64_t> lower_bounds{0, 0, 0};

auto digraph = graph::Digraph::create(3, sources, targets).ok().value();
auto optimal = flow::ssp(*digraph, supplies, capacities, costs, lower_bounds).ok().value();
// optimal->status() is FlowStatus::Optimal, optimal->flows() holds 1, 1 and 1, and
// optimal->cost() is 5.

// A workspace keeps its potentials, and a warm solve starts from them.
auto workspace = flow::Int64SspWorkspace::create();
workspace->solve(*digraph, supplies, capacities, costs, lower_bounds);
workspace->solve_warm(*digraph, supplies, capacities, cheaper, lower_bounds);
// workspace->flows() holds 0, 0 and 2.
const std::vector<int64_t> reduced{1, 1, 1};
workspace->reoptimise(*digraph, supplies, reduced, cheaper, lower_bounds);
// workspace->flows() now holds 1, 1 and 1.
```

Supplies, lower bounds and capacities are `int64_t`, and a capacity of `graph::INF` is
infinite. An `int64_t` cost span returns `Int64` results, and a `double` span `Float64` ones,
and nothing is converted implicitly. The outcome's `status()` is a `flow::FlowStatus`:

- After `Optimal`, `flows()`, `potentials()` and `cost()`, the total cost, have meaning.
- After `Infeasible`, only `inside()` has meaning, `true` for each node of the cut.
- After `Unbounded`, only `flows()`, a feasible flow, and `cycle()`, the edge ids of the
  negative cycle in order, have meaning.

The others are empty or zero. The spans stay valid while the outcome lives, and the results
match Rust's exactly. `Int64SspWorkspace` and `Float64SspWorkspace` hold the solver's buffers
and the last result, with the same accessors. `solve`, `solve_warm` and `reoptimise` return
the status. The warm solve reuses potentials and `reoptimise` can also reuse the flow, under
the rules of [Re-solving over borrowed data](#re-solving-over-borrowed-data), as in Python.
`set_potentials` copies in potentials for the next warm solve or re-solve. Workspace solves
borrow the graph and input spans for the duration of the call. Read or copy the output spans
before the next call changes the workspace. Use the Rust checker to verify a result.

`flow::transportation`, `b_matching` and `semi_assignment` build and solve the three problems
of [Transportation, b-matching and semi-assignment](#transportation-b-matching-and-semi-assignment),
with the arguments of their Python functions. The outcome's `solution()` holds the shipment
per link, the chosen links or the column per row, as `int64_t` values, with its `cost()` and
the optimal flow of the network in `flows()` and `potentials()`, or after `Infeasible` the
cut of the network in `inside()`.

Each refusal is an error result rather than an exception, a `flow::FlowError`: one for each
reason that Rust refuses a network or a problem, `ArcCount` for a capacity, cost or lower
bound span of the wrong length, `LinkCount` and `QuotaCount` for builder spans of different
lengths, `CostOverflow` for an optimal cost that is not a finite cost, `Rounding` where Rust
returns it, and `Panic` for a bug. A workspace keeps its previous result after a refusal. The
solve runs to completion.

## Measured results

These figures come from `benchmarks/flow-ssp.toml`, which has a 60-second time limit. They were
measured with the change that added the grid and torus networks, on top of commit `261e875e`, on
an Apple M1 Max with 10 logical cores and 64 GiB of memory, running macOS, under load: the
1-minute load average was 259 before the run and 218 after. Every instance was solved to
optimality, matching its known value: the oracle's optimum for the smallest and regression
values, the solver's own results, for the others. The time is that of the solve alone, from one
run of each instance, and is indicative only at that load. To reproduce them, run this from a
clean checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/flow-ssp.toml > target/flow-ssp.jsonl
```

| Instance | Cost | Microseconds |
|---|---:|---:|
| `netgen-20-60-1.dimacs` | 13224 | 65.250 |
| `netgen-2000-10000-1.dimacs` | 842603 | 36,124.667 |
| `netgen-20000-100000-1.dimacs` | 989581 | 235,609.458 |
| `gridgen-64x64-1.dimacs` | 102039187 | 103,501.833 |
| `gridgen-8x512-1.dimacs` | 130299359 | 105,302.333 |
| `goto-64x64-8-1.dimacs` | 74280945 | 52,744.250 |
| `goto-32x32-32-1.dimacs` | 120610529 | 211,578.292 |

## Compared with network simplex and OR-Tools

Network simplex was faster than successive shortest paths on every network measured, by 2 to
25 times, and 3.5 to 6.7 times faster than a cold SSP solve on a repeated sequence of small
changes. `reoptimise` was the fastest way to follow that sequence, 3.4 and 4.7 times faster
than the next. The comparison ran under heavy load, so its evidence is the direction of the
paired ratios, which agreed in all three runs, rather than the absolute times. A quiet re-run
could refine the size of the gaps.

### Design

The comparison follows Király and Kovács: both solvers run on the same networks, from
generators of the DIMACS families, and the solvers' times are paired round by round. The
networks are the union of the two manifests, each once:

- the NETGEN-like networks of both, 2,000 and 20,000 nodes with 5 arcs per node from
  `benchmarks/flow-ssp.toml`, and 300 and 1,000 nodes with 100 arcs per node from
  `benchmarks/flow-network-simplex.toml`, with `netgen-20-60-1` in both;
- two GRIDGEN-like grids from `campion_flow::generators::Gridgen`, 64 by 64 nodes and a long
  one of 8 by 512, each with 8 arcs per node: a grid of arcs both ways that can carry the whole
  supply, 8 sources in the first column and 8 sinks in the last, and random arcs;
- two GOTO-like tori from `campion_flow::generators::Goto`, 4,096 nodes with 8 arcs per node
  and 1,024 nodes with 32, the square root of the node count, after Király and Kovács's GOTO-8
  and GOTO-SR: one source, one sink in the middle of the torus, and the value of a maximum flow
  between them as the supply, so a solve must saturate a minimum cut.

Costs run to 10,000 on the grids and tori and to 1,000 on the NETGEN-like networks. The
random arcs have capacities up to 1,000 on the grids and tori, and up to 100 or 1,000 on the
NETGEN-like networks. The external reference is OR-Tools' `SimpleMinCostFlow`, a
cost-scaling push-relabel method, so it also shows where cost scaling would stand.

### Cold solves

`crates/campion-bench/src/families/flow/timing.rs` solves each network once by both solvers,
untimed, checks both optima from their potentials and requires the same cost, then times 11
rounds of `ssp::solve` and `network_simplex::solve`, alternating their order. Both allocate
their buffers, as a one-off solve does. `benchmarks/flow_reference.py` times OR-Tools'
`solve()` against `campion flow min-cost --algorithm ssp` and `--algorithm network-simplex` on
the same cached files, 11 rounds rotating the three, and requires the same cost from every
run. OR-Tools' `solve()` also builds its own graph and runs a maximum flow to check
feasibility; Campion's recorded times exclude reading the file. Network simplex does not
count its pivots, so the table gives SSP's augmentations only.

Each figure is the median over three runs of that run's median; a ratio is the median of the
per-round ratios, with the three runs' medians in brackets. NS is network simplex. Below 1, the
first-named solver was the faster.

| Network | Nodes | Arcs | Cost | Augmentations | SSP ms | NS ms | NS/SSP | OR-Tools ms | OR-Tools/SSP | OR-Tools/NS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `netgen-20-60-1` | 20 | 60 | 13224 | 12 | 0.026 | 0.014 | 0.52 (0.52, 0.55, 0.47) | 0.12 | 2.36 (2.39, 2.24, 2.36) | 4.06 (4.06, 3.85, 4.22) |
| `netgen-2000-10000-1` | 2,000 | 10,000 | 842603 | 95 | 36.4 | 3.7 | 0.11 (0.12, 0.11, 0.11) | 6.7 | 0.21 (0.24, 0.21, 0.21) | 1.79 (1.94, 1.78, 1.79) |
| `netgen-20000-100000-1` | 20,000 | 100,000 | 989581 | 49 | 220.2 | 74.5 | 0.35 (0.33, 0.35, 0.36) | 65.2 | 0.30 (0.22, 0.30, 0.34) | 0.70 (0.70, 0.88, 0.65) |
| `netgen-300-30000-1` | 300 | 30,000 | 224372 | 295 | 103.0 | 3.7 | 0.04 (0.04, 0.02, 0.04) | 10.9 | 0.12 (0.12, 0.12, 0.11) | 2.92 (2.98, 2.92, 2.90) |
| `netgen-1000-100000-1` | 1,000 | 100,000 | 149145 | 276 | 316.4 | 16.4 | 0.05 (0.05, 0.03, 0.06) | 36.1 | 0.11 (0.06, 0.11, 0.13) | 2.07 (2.07, 1.96, 2.17) |
| `gridgen-64x64-1` | 4,096 | 32,768 | 102039187 | 100 | 107.9 | 11.5 | 0.11 (0.11, 0.06, 0.13) | 18.6 | 0.19 (0.19, 0.20, 0.19) | 1.71 (1.71, 1.71, 1.68) |
| `gridgen-8x512-1` | 4,096 | 32,768 | 130299359 | 108 | 106.9 | 11.4 | 0.10 (0.10, 0.05, 0.10) | 16.6 | 0.15 (0.14, 0.15, 0.16) | 1.52 (1.52, 1.48, 1.54) |
| `goto-64x64-8-1` | 4,096 | 32,768 | 74280945 | 51 | 57.7 | 11.4 | 0.20 (0.23, 0.11, 0.20) | 14.4 | 0.28 (0.28, 0.28, 0.27) | 1.23 (1.23, 1.23, 1.25) |
| `goto-32x32-32-1` | 1,024 | 32,768 | 120610529 | 385 | 252.8 | 9.6 | 0.04 (0.04, 0.02, 0.04) | 15.9 | 0.07 (0.07, 0.07, 0.03) | 1.60 (1.60, 1.60, 1.66) |

- Network simplex was faster than SSP on all nine networks in all three runs. The gap grew
  with the number of paths that SSP sends: about 2 times on `netgen-20-60-1` (12 paths), 3 on
  the sparse network of 20,000 nodes (49), 5 on GOTO-8 (51), 9 to 10 on the network of 2,000
  nodes and the grids (95 to 108), and 20 to 25 on the dense networks and GOTO-SR (276 to
  385). Few paths narrowed the gap but did not make SSP the faster.
- OR-Tools was faster than SSP on every network but the smallest, by 3 to 14 times.
- Network simplex was faster than OR-Tools on eight networks, by 1.2 to 4 times, and OR-Tools
  faster on the sparse NETGEN-like network of 20,000 nodes, by about 1.4 times, in all three
  runs. Part of OR-Tools' time is the graph building and feasibility check that Campion's
  times leave out, so network simplex's lead of 1.2 to 1.7 times on the grids and tori may
  shrink in a like-for-like timing.

### A repeated cost-GCC sequence

`crates/campion-flow/tests/repeated_timing.rs` follows the propagator of a cost-based global
cardinality constraint. Its network is a `bipartite::SemiAssignment` of variables, values and
random costs from 0 to 1,000: each variable takes one of a random domain of values, and each
value is taken within its quota. A step closes a link, setting its capacity to zero, or
reopens one. An untimed pass with cold solves fixes 200 steps: 10 dives, each closing 10 links
that carry flow in the current optimum, one at a time and skipping a closure that leaves no
assignment, then reopening them in the opposite order. Five solvers follow the same steps:
`reoptimise` over columns that the test changes in place, `solve_warm`, `solve` in a reused
workspace (cold reused), `ssp::solve` (cold fresh, which allocates on every call) and
`network_simplex::solve`. An untimed replay checks every optimum from its potentials against
the pass's cost. Then 11 timed rounds run the five in an order that rotates between rounds,
and time only the solve calls of the whole sequence; building a view or network is outside
the timer. The augmentation totals must be the same in every round.

The figures are the median over three runs of each run's median time of the 200 steps, and
the median of the per-round ratios to `reoptimise`, with the three runs' medians in brackets.

| Problem | Augmentations: reoptimise, warm, cold | reoptimise ms | warm ms | cold reused ms | cold fresh ms | simplex ms |
|---|---|---:|---:|---:|---:|---:|
| 100 variables, 30 values, domains of 8, quotas 2 to 5 | 200, 19,900, 20,000 | 11.5 | 45.4 | 246.4 | 231.8 | 70.5 |
| 200 variables, 50 values, domains of 10, quotas 2 to 6 | 199, 39,901, 40,000 | 28.2 | 171.1 | 898.4 | 870.5 | 145.2 |

| Problem | warm / reoptimise | cold reused / reoptimise | cold fresh / reoptimise | simplex / reoptimise |
|---|---:|---:|---:|---:|
| 100 variables | 3.37 (3.37, 3.22, 3.82) | 18.75 (18.75, 31.49, 17.75) | 18.07 (17.78, 32.39, 18.07) | 5.05 (4.15, 7.84, 5.05) |
| 200 variables | 4.98 (4.15, 7.69, 4.98) | 31.48 (23.51, 43.27, 31.48) | 27.49 (21.31, 45.50, 27.49) | 4.67 (3.67, 6.79, 4.67) |

- `reoptimise` was the fastest in every run: about one path per step against one per variable
  for a cold solve, 100 to 200 times fewer, and 18 to 31 times less time than a cold SSP solve.
  That saving is the algorithm's, as the augmentations show.
- `solve_warm` sent 99.5% and 99.8% of a cold solve's paths, yet took about a fifth of its
  time, so the warm potentials save time per path, not paths.
- Cold fresh and cold reused cannot be told apart at this load: the ratios cross in the three
  runs, so the saved allocations are small beside the solve.
- Network simplex from scratch took 4 to 5 times `reoptimise`'s time, and 3.5 to 6.7 times
  less than cold SSP in every run. The two sequence medians of each run also order it against
  `solve_warm`, although the harness does not pair them: `solve_warm` was ahead on the smaller
  problem in all three runs, by 1.3 to 2.7 times, and network simplex on the larger in all
  three, by 4 to 18%.

### Load and protocol

Every timing ran with a release build of the change that added these harnesses, on top of commit
`261e875e`, with `rustc` 1.98.1 on an Apple M1 Max with 10 logical cores running macOS, while
other work shared the machine: the 1-minute load average was between 95 and 332 across the runs.
The runs were serial, holding a lock that kept other timings off the machine, and each harness
ran three times. A claim that one solver is faster rests on every run's median ratio lying on
the same side of 1; otherwise this page says the two cannot be told apart. The absolute times
are indicative only, and the counts of paths do not depend on the load.

### Cost scaling

Cost scaling is not reconsidered. The criterion was that on the largest sparse networks,
`netgen-20000-100000-1`, the long grid `gridgen-8x512-1` and `goto-64x64-8-1`, the faster of
Campion's solvers takes at least 10 times OR-Tools' time in all three runs, or more than the
manifests' 60 seconds. Network simplex is that solver on all three. It took 1.14 to 1.54 times
OR-Tools' time on `netgen-20000-100000-1`, by the three runs' median ratios of 0.88, 0.70
and 0.65, and less than OR-Tools' on the other two, where OR-Tools took 1.52 and 1.23 times
as long. Every solve, cold SSP's included, took less than a second.

### Reproducing

```sh
cargo test --release -p campion-bench --bin campion-bench flow::timing -- --ignored --nocapture --test-threads=1
cargo test --release -p campion-flow --test repeated_timing -- --ignored --nocapture --test-threads=1
just flow-reference
```

## Benchmarks

`benchmarks/flow-ssp.toml` holds seven generated networks. Three come from
`campion_flow::generators::Netgen`, of 20, 2,000 and 20,000 nodes, in the manner of NETGEN:
sources and sinks, a skeleton of expensive arcs that keeps the network feasible, and random
arcs with costs and capacities that make cheaper routes worth finding. Two come from
`Gridgen`, a square grid and a long one, and two from `Goto`, tori with 8 and 32 arcs per node,
as [the comparison](#design) describes them. The grids and tori are shared with
`benchmarks/flow-network-simplex.toml`. Every instance is feasible and bounded. The manifest
test solves each instance again, proves its optimum from the potentials, finds the same optimum
with network simplex, and compares the smallest with the oracle. Results are not committed.

## References

- R. G. Busacker and P. J. Gowen, A procedure for determining a family of minimum-cost
  network flow patterns, ORO technical paper 15, 1961.
- N. Tomizawa, On some techniques useful for solution of transportation network problems,
  Networks 1, 1971.
- J. Edmonds and R. M. Karp, Theoretical improvements in algorithmic efficiency for network
  flow problems, Journal of the ACM 19, 1972.
- P. Kovács, Minimum-cost flow algorithms: an experimental evaluation, Optimization Methods
  and Software 30, 2015, and its preprint with Z. Király,
  [arXiv:1207.6381](https://arxiv.org/abs/1207.6381).
- Y. Lee and J. B. Orlin, GRIDGEN, a generator of grid networks for minimum-cost flow, First
  DIMACS Implementation Challenge, 1991.
- A. V. Goldberg and M. Kharitonov, On implementing scaling push-relabel algorithms for the
  minimum-cost flow problem, in Network Flows and Matching: First DIMACS Implementation
  Challenge, DIMACS Series in Discrete Mathematics and Theoretical Computer Science 12, 1993,
  which introduced GOTO.
- OR-Tools, `min_cost_flow`, https://developers.google.com/optimization/flow/mincostflow.
