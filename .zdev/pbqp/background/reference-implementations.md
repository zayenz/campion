# Reference PBQP implementations

Read this when you implement the graph model, the reductions, the RN
heuristics or the LLVM dump reader, or when you compare behaviour with an
existing solver.

Provenance: sections marked *(source read)* come from the original source
files, fetched 2026-11-04 from `llvm-project` `main` and from the libFirm and
pbqp-papa repositories. *(paper)* marks claims from the cited paper, and
*(KB)* marks claims from the local cpkb copy of Castañeda Lozano & Schulte's
survey. **Unverified** marks claims that could not be checked.

## Problem and origin

- PBQP has one discrete variable per node, with a cost vector c over its
  domain. Each edge (i, j) has a cost matrix C over pairs of options.
  The objective is to minimise Σ cᵢ(xᵢ) + Σ Cᵢⱼ(xᵢ, xⱼ). Forbidden choices
  cost ∞, and there are no explicit constraints *(KB: Lozano & Schulte 2019,
  survey §2.1, Table 1)*.
- Scholz & Eckstein (2002) introduced PBQP register allocation. A temporary's
  domain is its registers plus the spill and rematerialisation options.
  Interference gives ∞ on the diagonal and on aliased register pairs, and
  coalescing gives negative costs *(KB: survey, Fig. 4 and §4)*.
- Scholz & Eckstein proposed a heuristic solver (RN when no reduction applies)
  and an optimal solver that used exhaustive enumeration. Hames & Scholz
  (2006) replaced the enumeration with branch and bound. It solved 97.4% of
  SPEC2000 functions within 24 h and cut estimated spill cost by about 2% over
  the heuristic *(KB: survey §4)*. **Unverified:** which bounds Hames &
  Scholz used. We could not retrieve the paper text, so read it before the S2
  design is finalised.
- Ebner et al., LCTES 2008, used PBQP for instruction selection on SSA
  graphs in LLVM for ARMv5. Their heuristic solved 99.83% of instances
  optimally (<https://llvm.org/pubs/2008-06-LCTES-ISelUsingSSAGraphs.html>).
- Anderson & Gregg, CGO 2018, used PBQP for DNN primitive and layout selection
  (<https://arxiv.org/abs/1710.01079>). A CGO 2022 paper applies MCTS with a
  neural network to PBQP register allocation
  (<https://doi.org/10.1109/CGO53902.2022.9741272>).

## LLVM (`llvm/include/llvm/CodeGen/PBQP/`, `RegAllocPBQP.{h,cpp}`) *(source read)*

### Costs

- `PBQPNum` is `float`, and ∞ is `std::numeric_limits<float>::infinity()`.
- Option 0 is the spill option. Its cost is the spill weight plus
  `MinSpillCost` (10.0).

### Storage and interning

- `Vector` is a `SmallVector<float>`, and `Matrix` is a row-major
  `unique_ptr<float[]>`.
- `ValuePool<T>` interns values: a `DenseSet` keyed by value hash and
  equality hands out `shared_ptr<const T>` handles, and an entry leaves the
  pool when its last handle is dropped.
- `PoolCostAllocator` holds one pool for vectors and one for matrices.
- Metadata (`MDVector`, `MDMatrix`) is computed once at construction, which
  works because pooled values are immutable.

### Matrix metadata

`MatrixMetadata` ignores the spill row and column, and records:

- `WorstRow` and `WorstCol`: the maximum number of ∞ entries in any row or
  column.
- `UnsafeRows` and `UnsafeCols`: whether each row or column contains ∞.

### Node metadata

- `NodeMetadata` holds `NumOpts`, `DeniedOpts` (the sum of the neighbours'
  worst rows and columns) and `OptUnsafeEdges`.
- A node is *conservatively allocatable* if `DeniedOpts < NumOpts`, or if
  some option has no unsafe edges.
- `ReductionState` is ordered `Unprocessed < NotProvablyAllocatable <
  ConservativelyAllocatable < OptimallyReducible`, and is never downgraded.

### Graph

- Nodes and edges are stored in vectors with free lists, and node adjacency
  is removed with swap-and-pop.
- An edge knows its index in each endpoint's adjacency list, so
  disconnecting it is O(1).
- A *disconnected* edge stays in the graph but no longer counts towards
  degree.

### Solver attachment

`Graph<SolverT>` takes its types from the solver. `setSolver()` replays
`handleAddNode` and `handleAddEdge`, and the mutators call these hooks:

- `handleSetNodeCosts`
- `handleUpdateCosts`
- `handleDisconnectEdge`, which runs before the change takes effect
- `handleReconnectEdge`
- `handleRemoveEdge`
- `handleRemoveNode`

The listeners keep the solver's metadata current within one solve. The
allocator builds a new graph for every allocation round
(`RegAllocPBQP.cpp`), so nothing is reused across edits. Campion does not reuse state
across edits either ([reuse-across-edits.md](reuse-across-edits.md)).

### Reductions

- `applyR1` folds the minimum over the edge into the neighbour's vector.
- `applyR2` builds a Δ matrix and adds it to an existing Y–Z edge or creates
  one. The source comment reads "TODO: Try to normalize".
- Degree-0 nodes are simply pushed onto the stack.
- There is no RE (independent-edge removal) and no normalisation.
- The worklists are three `std::set<NodeId>`.

### RN heuristic

- The RN step prefers any ConservativelyAllocatable node. Otherwise it takes
  `min_element` under `SpillCostComparator`, which compares spill cost and
  then degree **lexicographically**, although the source comment says
  "ratio".
- This is late-decision RN: the node is pushed with all neighbours
  disconnected, and its choice is made during backpropagation.

### Backpropagation

Nodes are popped in reverse order. For each node, the solver adds the
matching rows or columns of edges to neighbours that already have a choice,
then takes `minIndex()`.

### Dump format

The `-pbqp-dump-graphs` option exists only in `!NDEBUG` builds. It writes
`<Function>.<round>.pbqpgraph`:

- Node lines look like `NId (RegClass:%vreg): [ c0, c1, ... ]`.
- A blank line follows the nodes.
- Each edge has a header `N1 (..) R rows / N2 (..) C cols:` followed by one
  `[ ... ]` line per row.
- Floats are written with `FloatStyle::Exponent`, which gives about 6
  significant digits, and non-finite values are written as `INF` or `nan`.
- `printDot` writes Graphviz output.

This is the S0 import target for compiler instances.

## libFirm KAPS (`ir/kaps`, C) *(source read)*

Source: <https://github.com/libfirm/libfirm/tree/master/ir/kaps>. The name
"Karlsruhe PBQP Solver" is from Baumstark 2019.

- Costs are `unsigned`, with `INF_COSTS = UINT_MAX`.
- `simplify_edge` normalises an edge's rows and columns into the node
  vectors, which is AC*-like projection. All-zero edges are deleted (RE), and
  new infinities requeue the neighbouring edges.
- KAPS implements RI, RII and RM, early- and late-decision RN, a brute-force
  solver and an HTML dumper.

## Buchwald, Zwinkau & Bersch, CC 2011 *(paper)*

Source: <https://doi.org/10.1007/978-3-642-19861-8_4>.

- They apply RE, RI, RII and RN in perfect-elimination order on SSA (chordal)
  interference graphs.
- They introduce RM: if every choice at u forces a unique finite choice at v,
  v is merged into u. RM made up 3.4% of reductions and cut solution cost by
  about 1%.
- RN accounted for about 37% of reductions.
- Late decision was 3.9% slower than early decision on CINT2000.

## pbqp-papa (Baumstark 2019, C++) *(source read)*

Source: <https://github.com/Maxopoly/pbqp-papa>.

- `InfinityWrapper<T>` provides ∞ arithmetic.
- Instances use a JSON format with `"∞"` strings and row-major `cost`,
  `rows`, `columns`, `source` and `target` fields.
- Solvers: B&B, a Gurobi QP backend and a Gurobi LP (tuple) backend. QP was
  much faster than LP.
- It has three public instance files, dumped from libFirm on SPEC2000 and
  mostly with 16 options. These are the only public PBQP instances found.

## Rust ecosystem

- crates.io has no `pbqp`, `wcsp` or `toulbar2` crates (searched 2026-11-04).
- <https://github.com/matthew-mcallister/pbqp> is an unpublished hobby Rust
  PBQP solver.
- No Rust binding to toulbar2 exists; toulbar2 ships `pytoulbar2`.
