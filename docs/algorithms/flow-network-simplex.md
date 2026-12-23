# Network simplex

Maturity: preview. The module is `campion_flow::network_simplex`, reached through the facade as
`campion::flow::network_simplex`, and its id in run records is `flow.network_simplex`. Python
reaches it as `campion.flow.network_simplex`, and C++ as `campion::flow::network_simplex`.

## What it does

The primal network simplex method finds a minimum-cost flow: given a `campion_flow::Network`,
it sends each node's supply to the nodes that demand it, keeping every edge's flow between its
lower bound and its capacity, at the least total cost. It solves the same problem as
[successive shortest paths](flow-ssp.md), with the same outcomes and certificates, and was the
faster of the two from scratch on every network of
[the comparison](flow-ssp.md#compared-with-network-simplex-and-or-tools).

The method keeps a spanning tree as its basis. Every edge outside the tree carries its lower
bound or its capacity, the tree edges carry what balances the supplies, and node potentials
leave every tree edge a reduced cost of zero. A pivot brings in an edge outside the tree whose
reduced cost shows that moving it away from its bound lowers the cost, sends flow round the
cycle that it closes in the tree until an edge of the cycle reaches a bound, and takes that
edge out of the tree.

`network_simplex::solve` takes a network with `i64` costs and returns a `FlowOutcome`. It
returns no error: `Network::new` already keeps every sum of the solve within `i64`. It takes
these steps:

1. Every flow starts at its lower bound. A root and an artificial edge per node form the first
   tree, which carries each supply to the root and each demand from it.
2. Pivots run until no edge of the network is worth bringing in.
3. If no artificial edge carries flow, the flow is optimal. Otherwise the network is
   infeasible.
4. If a pivot finds a cycle on which the flow can grow without limit, the network is unbounded
   unless it is infeasible. The solve then looks for a feasible flow from the same tree.

The tree is kept as in LEMON: each node's parent, the edge to it and its direction, a thread
that lists the nodes in a preorder of the tree, its reverse, and each subtree's size and last
node in the thread. A pivot walks the cycle, moves the flow, re-hangs the subtree that the
leaving edge cuts off, and shifts the potentials of that subtree only. The solve runs to
completion, so it takes no limits, and it keeps no buffers between calls.

## Block Search

Block Search chooses the entering edge. It is LEMON's default pivot rule, which LEMON's
authors found the most efficient and robust. It scans the edges of the network cyclically, from
where the last scan stopped, in blocks of max(⌊√m⌋, 10) edges for m edges, as LEMON's block
size factor of 1 and least block size of 10 give. An edge is eligible when its reduced cost is
negative at its lower bound, or positive at its capacity. As soon as a block ends with an
eligible edge scanned, the edge with the largest violation among those scanned enters. A whole
round of the edges with none eligible ends the pivots.

## Strongly feasible trees

A pivot is degenerate when an edge of its cycle can carry no more, so the flow moves by zero.
Degenerate pivots are common on networks with many equal costs or zero supplies, and with an
arbitrary choice of the leaving edge they can cycle. The solve keeps the tree strongly
feasible, as Cunningham proposed: every node can send a positive amount to the root along its
tree path. Of the edges that block the cycle first, the leaving edge is the last one met going
round the cycle in the direction of the flow, from the cycle's node nearest the root. The first
tree is strongly feasible, because each artificial edge either points to the root with no
limit or carries a demand from it, and this rule keeps the tree so. That rules out cycling.
Tests solve degenerate networks with equal costs and circulations to completion.

## The artificial root and M

The root is node n. A node whose supply, after the lower bounds, is at least zero sends it to
the root along an artificial edge of cost 0, and the root sends each demand along an edge of
cost M. Artificial edges have no capacity limit and never come back into the tree once they
leave it.

M is P + 1, for P = (n − 1)C the most that a simple path can cost in magnitude, and C the
largest magnitude of a cost. That is enough for both arguments that M serves:

- A residual path of the network from a node that still sends to the root to a node that the
  root still feeds would close, through the root, a cycle of cost at most P − M < 0. An
  optimal tree has no such cycle, which gives the cut of an infeasible network.
- An unbounded cycle cannot pass through the root, because the artificial edges into and out
  of it cost M > P together, more than any path back can save.

LEMON uses an artificial cost close to `i64::MAX` / 2 instead, which would break the range of
the network.

## Negative costs, infinite capacities, lower bounds and self-loops

- **Negative costs.** Nothing special: the reduced costs show which edges to bring in, whatever
  their signs.
- **Infinite capacities.** An infinite edge at its lower bound can move without limit. A cycle
  of such edges with a negative cost makes the network unbounded, unless it is infeasible.
- **Mixed cycles.** A negative cycle can mix infinite and finite edges, and the finite ones
  bound it. With no supplies, an infinite edge from a to b of cost −2 and an edge back of
  capacity 1 and cost 1 make the optimum −1.
- **Lower bounds.** They are sent up front, which shifts the supplies. A network can be
  infeasible through its lower bounds alone.
- **Self-loops.** A self-loop closes a cycle of its own. When it enters, it moves to its other
  bound and the tree stays, or it is the unbounded cycle if it is infinite and negative.
  Parallel edges are kept, each with its own flow.
- **Disconnected parts.** Each part hangs from the root, and solves on its own.

A network of no nodes has the empty optimal flow.

## Outcomes and certificates

Each outcome carries the certificate that the network's checks confirm:

- **Optimal.** `OptimalFlow` holds the flow and the tree's potentials, under which no residual
  edge has a negative reduced cost.
- **Infeasible.** If an artificial edge still carries flow when no edge is worth bringing in,
  the nodes that no residual path reaches from a node that still sends to the root form an
  `InfeasibleCut`. The cut holds every node that the root still feeds, the edges into it are
  saturated and therefore finite, and the edges out of it are at their lower bounds, so its
  net demand exceeds what can enter it.
- **Unbounded.** `UnboundedCycle` holds a feasible flow and a negative cycle of infinite edges,
  in cycle order from the entering edge. If an artificial edge still carries flow when the
  cycle is found, the solve switches to costs that count only the flow out of the root, at 1 a
  unit, and pivots on from the same tree. No cost is then negative, so no cycle is unbounded.
  That ends with a feasible flow for the cycle, or with a cut as for an infeasible network,
  whose argument holds with M = 1 and P = 0.

The optimal cost is a function of the input, so permuting the edges leaves the outcome and the
optimal cost unchanged. The flow and the potentials can change, because Block Search scans the
edges in id order.

## Unbounded networks on the command line and in benchmarks

The library returns an unbounded network as its own outcome, with its certificate.
`campion_core::Status` has no place for it and the run record none for its cycle, so the runner
adapter, `campion_flow::runner::NetworkSimplex`, reports it as a failed solve with the error
`campion_flow::runner::Unbounded`. `campion flow min-cost --algorithm network-simplex` then
exits with code 1 and prints one error line, just as for a file it cannot read, and `--json`
prints nothing on standard output. Manifests hold no unbounded instances.

## Checking a result

The checks of `Network` confirm each outcome from the network alone, and share no code with the
solve: `check_optimal` confirms the flow and its potentials, `check_infeasible` the cut and
`check_unbounded` the flow and the cycle. The solve does not run the checks itself. Tests check
every result.

## Range

`Network::new` refuses amounts and costs that could overflow a solve, as the module
documentation of `campion_flow::network` describes. For costs, kC must stay finite, for C the
largest magnitude of a cost and k the power of two at or above 4n.

A potential is 0 or M at a child of the root, plus the cost of a tree path between nodes of the
network, of at most n − 1 edges, so it lies in [−P, M + P]. A reduced cost then lies within
C + 3P + 1 in magnitude, which is at most 4nC ≤ kC for C ≥ 1, and within 1 for C = 0. The costs
that look for a feasible flow keep every potential in [0, 1]. So no sum leaves `i64`, and the
solve uses plain arithmetic.

Flows stay within the 2B margin of the network's range: after the shift every supply and
capacity is at most B in magnitude, the artificial edges carry at most B together, and a basic
flow carries at most 2B on any edge. Tests solve networks with costs and amounts at the edge of
the range, and show that just past it `Network::new` refuses them.

## The oracle and successive shortest paths

Tests compare network simplex with `campion_flow::brute_force`, which cancels negative cycles,
on 600 small generated networks with lower bounds, infinite capacities, negative costs,
self-loops, parallel edges and disconnected parts, which give every outcome. They agree on the
outcome and the optimal cost, and every result passes its check. On networks too large for the
oracle, NETGEN-like ones with negative costs, infinite capacities and lower bounds, and dense
ones of 60 nodes and 1,500 edges, it agrees with successive shortest paths. A property test
permutes the edges.

## Command line

```sh
cargo run --release -p campion-cli -- flow min-cost --algorithm network-simplex crates/campion-flow/tests/fixtures/tiny.dimacs
```

```text
status: Optimal
cost: 8
assignment: 3 3 1
```

`--algorithm` chooses the solver of `campion flow min-cost`: `ssp`, the default, or
`network-simplex`. The file, the output, `--json`, `--record-potentials` and the exit codes are
those of [successive shortest paths](flow-ssp.md#command-line). The runner adapter keeps the
potentials with `NetworkSimplex::default().record_potentials(true)`.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the `flow`
feature.

```rust
use campion_flow::network_simplex::solve;
use campion_flow::{Arc, FlowOutcome, Network};
use campion_graph::Digraph;

// Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose arcs carry
// one unit each.
let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
let arc = |capacity, cost| Arc { lower: 0, capacity, cost };
let network = Network::new(graph, vec![2, 0, -2], vec![arc(1, 1), arc(1, 1), arc(5, 3)])?;

let FlowOutcome::Optimal(optimal) = solve(&network) else { panic!("the network is feasible") };
assert_eq!(optimal.flows, [1, 1, 1]);
assert_eq!(network.check_optimal(&optimal), Ok(5));
```

## Python

`campion.flow.network_simplex` takes the arguments of `campion.flow.ssp`, which the
[successive shortest paths page](flow-ssp.md#python) describes, and returns the same three
outcomes:

```python
from campion import flow, graph

digraph = graph.Digraph(3, [0, 1, 0], [1, 2, 2])
optimal = flow.network_simplex(digraph, [2, 0, -2], [1, 1, 5], [1, 1, 3])
print(optimal.flows, optimal.cost)
```

```text
[1 1 1] 5
```

Costs must be `int64`, and `float64` costs raise `TypeError`. The results match Rust's
exactly, and the errors are those of `campion.flow.ssp`. The solve releases the GIL and runs
to completion.

## C++

`campion::flow::network_simplex` takes the arguments of `campion::flow::ssp`, which the
[successive shortest paths page](flow-ssp.md#c) describes, with an `int64_t` cost span only,
and returns the same `Int64FlowOutcome`, its errors and its three outcomes:

```cpp
auto optimal = flow::network_simplex(*digraph, supplies, capacities, costs, lower_bounds).ok().value();
// optimal->flows() holds 1, 1 and 1, and optimal->cost() is 5.
```

The results match Rust's exactly. The solve runs to completion.

## Measured results

These figures come from `benchmarks/flow-network-simplex.toml`, which has a 60-second time
limit. They were measured with the change that added the grid and torus networks, on top of
commit `261e875e`, on an Apple M1 Max with 10 logical cores and 64 GiB of memory, running macOS,
under load: the 1-minute load average was 218 before the run and 210 after. Every instance was
solved to optimality, matching its known value: the oracle's optimum for the smallest and
regression values, the solver's own results, for the others. The time is that of the solve
alone, from one run of each instance, and is indicative only at that load. To reproduce them,
run this from a clean checkout. The output is evidence, so it is not committed.

```sh
just bench benchmarks/flow-network-simplex.toml > target/flow-network-simplex.jsonl
```

| Instance | Cost | Microseconds |
|---|---:|---:|
| `netgen-20-60-1.dimacs` | 13224 | 44.708 |
| `netgen-300-30000-1.dimacs` | 224372 | 3,994.042 |
| `netgen-1000-100000-1.dimacs` | 149145 | 16,829.125 |
| `gridgen-64x64-1.dimacs` | 102039187 | 13,078.875 |
| `gridgen-8x512-1.dimacs` | 130299359 | 10,958.042 |
| `goto-64x64-8-1.dimacs` | 74280945 | 12,207.958 |
| `goto-32x32-32-1.dimacs` | 120610529 | 9,636.250 |

## Compared with successive shortest paths

[Successive shortest paths](flow-ssp.md#compared-with-network-simplex-and-or-tools) has the
comparison of the two solvers and OR-Tools on the networks of both manifests, NETGEN-like,
GRIDGEN-like and GOTO-like, cold and in a repeated cost-GCC sequence. Under heavy load, with
the same direction in all three runs:

- Network simplex was faster than SSP on all nine networks, by about 2 times on the smallest,
  3 on the sparse NETGEN-like network of 20,000 nodes, and 20 to 25 on the dense ones and the
  GOTO-SR torus.
- It was faster than OR-Tools on eight of them, by 1.2 to 4 times, and slower on the sparse
  network of 20,000 nodes, by about 1.4 times.
- On a sequence of closures and reopenings in a semi-assignment network, it was 3.5 to 6.7
  times faster than a cold SSP solve, but SSP's `reoptimise` was 4 to 5 times faster than it.

Network simplex does not count its pivots, so the comparison gives SSP's augmentations only.

## Benchmarks

`benchmarks/flow-network-simplex.toml` holds seven generated networks. Three come from
`campion_flow::generators::Netgen`, in the manner of NETGEN: 20 nodes and 60 arcs, 300 nodes
and 30,000 arcs, and 1,000 nodes and 100,000 arcs. The two larger ones are dense. Two come
from `Gridgen` and two from `Goto`, the grids and tori that
[the comparison](flow-ssp.md#design) describes, and are shared with `benchmarks/flow-ssp.toml`.
Every instance is feasible and bounded. The manifest test solves each instance again, proves
its optimum from the potentials, finds the same optimum with successive shortest paths, and
compares the smallest with the oracle. Results are not committed.

## References

- G. B. Dantzig, Linear programming and extensions, Princeton University Press, 1963.
- W. H. Cunningham, A network simplex method, Mathematical Programming 11, 1976.
- M. D. Grigoriadis, An efficient implementation of the network simplex method, Mathematical
  Programming Study 26, 1986.
- R. K. Ahuja, T. L. Magnanti and J. B. Orlin, Network flows, Prentice Hall, 1993.
- Z. Király and P. Kovács, Efficient implementations of minimum-cost flow algorithms,
  [arXiv:1207.6381](https://arxiv.org/abs/1207.6381).
- LEMON, `network_simplex.h`, under the Boost Software License 1.0. The tree structure, its
  update, the leaving edge rule and Block Search follow it, and the module's source carries
  its notice.
- Y. Lee and J. B. Orlin, GRIDGEN, a generator of grid networks for minimum-cost flow, First
  DIMACS Implementation Challenge, 1991.
- A. V. Goldberg and M. Kharitonov, On implementing scaling push-relabel algorithms for the
  minimum-cost flow problem, DIMACS Series in Discrete Mathematics and Theoretical Computer
  Science 12, 1993, which introduced GOTO.
- OR-Tools, `min_cost_flow`, https://developers.google.com/optimization/flow/mincostflow.
