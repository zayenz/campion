# Dominator trees

Maturity: preview. The module is `campion_graph::dominators`, reached through the
facade as `campion::graph::dominators`, and its id in run records is `graph.dominators`.
Python reaches it as `campion.graph.dominator_tree`, and C++ as
`campion::graph::dominator_tree`.

## What it does

A node `d` dominates a node `v` of a `Digraph` when every path from a root to `v` passes
through `d`. The root and `v` itself always dominate `v`, and the closest of its other
dominators is its immediate dominator. Giving each reachable node but the root its
immediate dominator as a parent makes the dominator tree. Compilers use it to place code,
and it finds the single points of failure on the way to each node.

`dominators::Instance::new` takes a `Digraph` and a root, and refuses a root the graph does
not have with `UnknownRoot`. `dominators::dominator_tree` returns a `DominatorTree`:

- `immediate_dominators`: each node's immediate dominator, indexed by node id.
- `low_high_order`: the reachable nodes, root first, in a low-high order of the tree,
  which is the certificate that [Checking a result](#checking-a-result) describes.
- `depth_sum`: the sum over the reachable nodes of their depth in the tree, with the
  root at depth zero. A path of n nodes gives the largest sum, n(n − 1)/2, so a `u64`
  always holds it.

The algorithm is the simple form of Lengauer and Tarjan's, with path compression but no
balancing, in O(m log n) time for n nodes and m arcs. It numbers the reachable nodes by a
depth-first search, finds each node's semi-dominator and relative dominator, and derives
the immediate dominators from them. The low-high order comes from the same
semi-dominators, by section 6 of Georgiadis and Tarjan, in O(n + m) more time. The
search, the path compression and every later pass keep explicit stacks, so a path of a
million nodes needs no more of the thread's stack than a path of ten. It runs to
completion, so a time limit does not stop it and the runner refuses a node limit.

## The root, unreachable nodes and special arcs

- The root and each node the root cannot reach have `None` as their immediate dominator,
  and the unreachable nodes are absent from the low-high order. Arcs leaving them change
  nothing.
- A self-loop is inert, as everywhere in `campion-graph`.
- An arc into the root is inert too, because no path from the root needs to return to it.
- Parallel arcs count as one.

The tree is a function of the graph alone, so permuting the input edges leaves every
immediate dominator unchanged. The low-high order depends only on which arcs exist, so it
does not change either.

## Checking a result

A preorder of the dominator tree is low-high when every node `v` but the root has an arc
from its immediate dominator, or arcs from two nodes `u` and `w` with `u` before `v` and
`w` after `v` in the order, where `w` is not a descendant of `v`. Such an order always
exists, and with it a checker can confirm a dominator tree without computing dominators.

`Instance::check_low_high` takes the claimed immediate dominators and the order, reads the
graph and shares nothing with the search. It follows Algorithm 2 of Georgiadis and Tarjan,
in O(n + m) time:

1. The claimed dominators form a tree rooted at the root, and the order holds each of its
   nodes once and is a preorder of it.
2. Every arc from a node of the tree into another node but the root enters a node of the
   tree, whose claimed dominator is an ancestor of the arc's tail. This is the parent
   property.
3. The order is low-high.

The second condition makes the tree hold every node the root reaches, and the third makes
each node of the tree reachable, by induction along the order. A tree with the parent
property and a low-high order is the dominator tree, by the paper's Theorem 2.9. The
checker rejects a claim with `dominators::Violation`, which names the node or edge at
fault.

## The oracle

`campion_graph::brute_force::immediate_dominators` deletes each node in turn and asks
which nodes the root still reaches. The strict dominators of a node are the root and every
node whose deletion cuts it off. They lie on a chain, so the immediate dominator is the one
with the most strict dominators of its own. Above `MAX_REACHABILITY_NODES`, which is 64
nodes, it returns `TooManyReachabilityNodes` without searching. Tests compare the solver
with it on small generated digraphs with unreachable nodes, parallel arcs and self-loops.

## Command line

```sh
cargo run --release -p campion-cli -- graph dominators crates/campion-graph/tests/fixtures/tiny-arborescence.dimacs
```

```text
status: Feasible
summary: 7
assignment: -1 2 0 2 2 0 2 3 1 4
```

`campion graph dominators` reads a DIMACS `p sp` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and ignores each arc's weight. The file needs an extension, but any
extension will do. The `summary` line is the depth sum, a summary, because the problem has no
objective. The `assignment` line gives each node's immediate dominator, with -1 for the
root and for each node the root cannot reach, and then the low-high order of the reachable
nodes, root first. Both count nodes from zero. Here node 0 dominates node 2, which
dominates nodes 1, 3 and 4, so the depths sum to 1 + 2 + 2 + 2.

`--root` names the root, numbered from one as in the file, and defaults to the first node.
With `--root 3`, which is node 2 counting from zero, the same file gives cost 5: node 2
dominates nodes 1, 3 and 4, and node 3 dominates node 0, which only it enters.

`--json` prints the run record instead of the summary, with the root in
`solver.configuration.root`, and `--help` lists the exit codes. A file that cannot be read
and a root beyond the file print an error and exit with code 1, and `--root 0` exits with
code 2. The cost is a summary, so the status is always feasible, never optimal or
infeasible, and the record has no bound. `statistics.nodes` is zero, because it does not
search.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::dominators::{Instance, dominator_tree};
use campion_graph::{Digraph, NodeId};

// Two ways lead from node 0 to node 3, so only the root dominates it. Node 4 is entered
// only from node 3, and node 5 cannot be reached.
let graph = Digraph::from_edges(6, &[0, 0, 1, 2, 3, 5], &[1, 2, 3, 3, 4, 4])?;
let instance = Instance::new(&graph, NodeId::new(0))?;

let tree = dominator_tree(&instance);
let root = Some(NodeId::new(0));
assert_eq!(tree.immediate_dominators, [None, root, root, root, Some(NodeId::new(3)), None]);
assert_eq!(tree.depth_sum, 5);
assert_eq!(instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order), Ok(()));
```

## Python

`campion.graph` builds a `Digraph` from a node count and two arrays of edge ends, and
`dominator_tree` solves it from a root. This is the instance of the Rust example:

```python
from campion import graph

# Two ways lead from node 0 to node 3, so only the root dominates it. Node 4 is entered
# only from node 3, and node 5 cannot be reached.
digraph = graph.Digraph(6, [0, 0, 1, 2, 3, 5], [1, 2, 3, 3, 4, 4])

tree = graph.dominator_tree(digraph, 0)
print(tree.immediate_dominators, tree.low_high_order, tree.depth_sum)
```

```text
[-1  0  0  0  3 -1] [0 1 3 4 2] 5
```

The root is a node id counting from zero, as every id in `campion.graph` does, so it is
one less than the command line's `--root`. The result is a `DominatorTree`. Its
`immediate_dominators` are a read-only `int64` array of Rust's `immediate_dominators`,
with -1 for `None`, its `low_high_order` a read-only `int64` array, and its `depth_sum`
an `int`. They match Rust's exactly. Python has no checker, so to check a result, use
Rust's `check_low_high`.

A root the graph lacks, a negative root and one outside 32 bits raise `ValueError`, and a
`Graph` raises `TypeError`. The solve releases the GIL and runs to completion.

## C++

`campion::graph::dominator_tree` takes a `Digraph` and a root. This is the instance of
the Rust example:

```cpp
#include <campion/graph/Digraph.hpp>
#include <campion/graph/DominatorTree.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// Two ways lead from node 0 to node 3, so only the root dominates it. Node 4 is entered
// only from node 3, and node 5 cannot be reached.
const std::array<uint32_t, 6> sources{0, 0, 1, 2, 3, 5};
const std::array<uint32_t, 6> targets{1, 2, 3, 3, 4, 4};
auto digraph = graph::Digraph::create(6, sources, targets).ok().value();

auto tree = graph::dominator_tree(*digraph, 0).ok().value();
// tree->immediate_dominators() holds -1, 0, 0, 0, 3 and -1, tree->low_high_order()
// holds 0, 1, 3, 4 and 2, and tree->depth_sum() is 5.
```

The root is a node id counting from zero, so it is one less than the command line's
`--root`. A `DominatorTree` holds `immediate_dominators()`, a span of `int64_t` with -1
where Rust has `None`, and `low_high_order()`, a span of `uint32_t`. The spans live as
long as the result does. `depth_sum()` is a `uint64_t`. The results match Rust's exactly.
C++ has no checker, so to check a result, use Rust's `check_low_high`.

A root the graph lacks returns `DominatorError::UnknownRoot`, and a panic in Campion,
which is a bug, returns `DominatorError::Panic`. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-dominators.toml`, which has a 60-second time
limit. They were measured at commit `eb5f629a` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-dominators.toml > target/graph-dominators.jsonl
```

| Instance | Nodes | Arcs | Depth sum | Microseconds |
|---|---:|---:|---:|---:|
| `directed-gnm-40-2.dimacs` | 40 | 80 | 60 | 78 |
| `directed-gnm-5000-2.dimacs` | 5,000 | 10,000 | 10,451 | 1,896 |
| `directed-gnm-200000-1.dimacs` | 200,000 | 400,000 | 427,575 | 88,002 |

All three runs finished with an optimal outcome, matching the known value, and no
contradiction.

`benchmarks/graph-dominators.toml` holds three directed random graphs of 40, 5,000 and
200,000 nodes with two edges per node, from which node 1 reaches most but not all of the
graph. The first entry's depth sum comes from the oracle. The other two are too large for
it, so their known values are regression values, the solver's own results accepted by its
checker.

## References

- T. Lengauer and R. E. Tarjan, A fast algorithm for finding dominators in a flowgraph,
  ACM Transactions on Programming Languages and Systems 1(1), 1979.
- L. Georgiadis and R. E. Tarjan, Dominator tree certification and divergent spanning
  trees, ACM Transactions on Algorithms 12(1), 2016, arXiv:1210.8303.
- L. Georgiadis, R. E. Tarjan and R. F. Werneck, Finding dominators in practice, Journal
  of Graph Algorithms and Applications 10(1), 2006.
