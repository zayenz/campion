+++
schema_version = 1
id = "graph-094"
key = "dominator-workspace"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-050"]
+++
# Compute dominators under a view without allocating

## Outcome

A dominator workspace computes the immediate dominators of what a view shows of a digraph from a root, with no allocation per call once warm, and gives the same dominators as graph-050's function on the visible subgraph. A low-high check under the same view confirms each result.

## Context

Subcircuit, reachability and path propagators in CP solvers recompute dominators on every propagation as arcs disappear from domains (Choco's `PropSubcircuitDominatorFilter`; Una et al., CP 2016, bounded path propagator). vallmo's CP solver will call this the same way, with the digraph built once and removed arcs hidden through a `View`. The external review of 2026-12-12 placed this second in the graph area, after graph-093.

Keep one implementation. `dominator_tree` (`crates/campion-graph/src/dominators.rs:135`) runs `lengauer_tarjan::search` and `low_high::order` on the whole graph. Move both onto workspace buffers that take a `View`, and make `dominator_tree` the wrapper that calls the workspace with `View::ALL`. Follow the shape of `SccWorkspace::solve_in` (`crates/campion-graph/src/scc.rs:252`). The search must filter both its outgoing scans and its incoming (predecessor) scans by the view: ignoring the mask on incoming arcs gives a semi-dominator through a hidden arc, and the result still looks plausible. Keep original node ids in the result. A hidden root is refused with a typed error or gives an empty tree; choose one, document it, and test it. The low-high check (`Instance::check_low_high`, `crates/campion-graph/src/dominators/check.rs`) needs a form that sees exactly the visible arcs, so that it checks the result against the same graph the search saw. This is a building block with no command or registry entry of its own.

## Boundaries

- Keep the results of graph-050's function unchanged.
- Do not add a second dominator algorithm.

## Done when

- [x] Once warm, repeated calls under changing views allocate nothing, shown by a test with a counting allocator.
- [x] On small generated digraphs with random views that hide both nodes and edges, immediate dominators equal graph-050's result on the visible subgraph built explicitly as a new `Digraph`, and nodes the view hides or the root cannot reach have none.
- [x] The low-high check under the view accepts every tree the workspace returns, and refuses a tree that is correct only if a hidden arc is used.
- [x] A hidden root gives the documented behaviour, shown by a test.

## Validation

- Run `just rust`.

## Result

A DominatorWorkspace computes immediate dominators under a View with no allocation once warm; dominator_tree wraps it with View::ALL, the low-high check takes the same view, and a hidden root is refused with RefusedView::HidesRoot.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, clustering feature runs, rustdoc -D warnings)
- Independent verification passed against snapshot Wae34b4f2c02de5ee
