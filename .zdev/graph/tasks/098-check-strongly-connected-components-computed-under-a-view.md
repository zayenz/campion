+++
schema_version = 1
id = "graph-098"
key = "scc-view-checker"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Check strongly connected components computed under a view

## Outcome

The SCC checker confirms the labels that `SccWorkspace::solve_in` returns for a view, with hidden nodes unlabelled, in linear time and without running a second SCC algorithm.

## Context

`SccWorkspace::solve_in` (`crates/campion-graph/src/scc.rs:252`) solves what a `View` shows and returns `Option<u32>` labels, `None` for a hidden node. The checker `scc::check::Instance` (`crates/campion-graph/src/scc/check.rs:15–32`) takes a whole `Digraph` and `Vec<u32>` labels, so a masked result can only be checked by building the visible subgraph first. graph-093 runs SCC on a residual graph and graph-094 works under views for vallmo, which hides arcs on every propagation, so the masked case is the one the host exercises. The external review of 2026-12-12 asked for a direct check: a mistake there is checking the wrong graph while comparing plausible labels.

Extend the existing checker rather than adding a new one: accept a view and labels with hidden nodes absent, and run the same three checks on the visible arcs only. Labels of visible nodes are exactly 0..count; no visible edge runs from a higher label to a lower one (`confirm_never_falls`); and within each label the first node reaches every other forward and backward along visible arcs (`confirm_strongly_connected`). Hidden nodes must be unlabelled and visible nodes labelled. The whole-graph check becomes the `View::ALL` case.

## Boundaries

- Keep the whole-graph checker's verdicts and its public signature unchanged.
- Do not extend to Dulmage-Mendelsohn or other checkers; that waits for a caller.

## Done when

- [x] The checker accepts every labelling that `SccWorkspace::solve_in` returns on small generated digraphs under random views that hide nodes and edges.
- [x] It refuses a label on a hidden node, a missing label on a visible node, a labelling correct only through a hidden arc, a merged pair of components and a numbering that falls along a visible edge.
- [x] The check runs in time linear in the graph, with no call into `scc.rs`.

## Validation

- Run `just rust`.

## Result

Extend the SCC checker with a view-aware check_labels that verifies labellings over visible nodes and arcs, and make topological-order and cycle checks respect the view

Validation:

- just rust passed: rustfmt check, clippy -D warnings, workspace tests including the SCC view proptest and refusal test, clustering-feature checks and rustdoc
- Independent verification passed for snapshot Wa4ff60bf666a485f
