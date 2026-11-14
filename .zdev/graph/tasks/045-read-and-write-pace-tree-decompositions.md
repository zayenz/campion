+++
schema_version = 1
id = "graph-045"
key = "pace-format"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-044"]
+++
# Read and write PACE tree decompositions

## Outcome

PACE `.gr` graphs and `.td` tree decompositions can be read and written, and `campion graph tree-decomposition` reads `.gr` files and can write its result as `.td`.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). A PACE treewidth `.gr` file has a `p tw` line with node and edge counts and one edge per line; a `.td` file has an `s td` line with the bag count, the largest bag size and the node count, then `b` lines listing each bag and lines joining bags. Nodes count from one and `c` lines are comments. Reader specs go in `crates/campion-graph/formats/` beside the DIMACS ones, with hand-written writers, and readers dispatch on the problem line, as "Formats" in the brief settles. The clique area will read PACE 2019 vertex cover `.gr` files (`p td`) through campion-graph's readers, so keep the edge reader independent of the problem keyword where that costs nothing. A `.td` reader lets the validator from `tree-decomposition` check decompositions from other tools.

## Done when

- [x] `.gr` and `.td` files round-trip through reader and writer, and a malformed file gives an error naming its line.
- [x] `campion graph tree-decomposition` gives the same width on a `.gr` file as on the same graph in `p edge`, and its `.td` output, read back, passes the validator.
- [x] Small committed `.gr` and `.td` fixtures are read correctly.

## Validation

- Run `just rust`.

## Result

Read and write PACE .gr graphs and .td tree decompositions with Iris-specified readers, hand-written writers and line-numbered errors; campion graph tree-decomposition accepts .gr input and writes --td output

Validation:

- just rust passed (rustfmt, Clippy -D warnings, workspace tests and doctests, rustdoc -D warnings)
- Independent verification passed against snapshot Wc459910b9734f1ba
