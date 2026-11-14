+++
schema_version = 1
id = "clique-003"
key = "formats"
area = "clique"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["clique-002", "graph-045"]
+++
# Read DIMACS p col and PACE 2019 vertex cover files

## Outcome

The clique runner adapter and `campion clique solve` read DIMACS `p col` and PACE 2019 vertex cover `.gr` (`p td`) files as well as `p edge`, choosing the reader by the `p` line.

## Context

The brief lists DIMACS `p edge` and `p col` through `campion-graph`'s readers and PACE 2019 `.gr`, read by the `p` line rather than the extension. `campion_graph::formats::read` dispatches on the `p` line but knows only `edge`, `asn`, `max` and `sp`; `p col` files have the same `e` lines as `p edge` (`crates/campion-graph/src/formats/edge.rs`, `crates/campion-graph/formats/edge.iris`), so add `col` there. Graph task `pace-format` adds the PACE `.gr` reader to campion-graph (it is a blocker); extend it to accept the `p td` problem line of PACE 2019 vertex cover files rather than writing a second reader.

## Boundaries

- Existing `p edge` reading and writing are unchanged.

## Done when

- [x] campion-graph reads `p col` files and PACE 2019 `.gr` files with a `p td` line through the shared PACE reader, with focused tests of each layout's errors, and its format documentation says so.
- [x] The clique adapter reads all three by their `p` line, and `campion clique solve` runs the oracle on a committed tiny fixture of each.

## Validation

- Run `just rust`.

## Result

campion-graph reads DIMACS p col through the edge reader and PACE 2019 p td .gr files through the shared PACE reader; the clique runner adapters and campion clique solve read all three layouts by their p line via formats::read_graph, with committed fixtures.

Validation:

- just rust passed
- git diff --check clean
