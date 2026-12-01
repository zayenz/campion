+++
schema_version = 1
id = "structure-025"
key = "str-rtree"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-024"]
+++
# Add the simplified STR R-tree

## Outcome

`campion-geometry` has an immutable packed R-tree over items with bounding boxes that answers box-intersection and radius queries, with its two orderings measured against each other.

## Context

Port the construction in `code/src/utilities/spatial_index.h` of https://github.com/zayenz/half-checking-propagators (summarised in `.zdev/_notes/half-checking-propagators.md`): recursive binary splits alternating the x and y axes down to leaves of a fixed maximum size (8 in the original), with the width-first ordering, which sorts by box width (or height) and then by max x (or max y). Also provide plain STR centre ordering so the two can be compared; keep the one the measurement favours as the default and say why on the documentation page. Items are generic with a bounding-box extractor, as in the original. Queries: visit or collect the items whose boxes intersect a query box; visit the items whose box lies within Euclidean distance r of a point, exact through squared distances, which is what DBSCAN needs (`clustering-022`). Queries allocate nothing beyond the caller's output. Measure with divan, as `crates/campion-clustering` benchmarks do, on all n(n-1)/2 edges of random Euclidean point sets (the original use) and on uniform and clustered 2-D points.

## Boundaries

- 2-D only.
- No runner adapter, registry entry or command.

## Done when

- [x] Box and radius queries return exactly the items a brute-force scan returns, on generated inputs of both coordinate types and both orderings, including empty, single-item and many-duplicate inputs.
- [x] A counting-allocator test shows that queries do not allocate.
- [x] The documentation page reports the width-first and centre-ordering measurements and states the chosen default.

## Validation

- Run `just rust`.
- Run `just msrv`.

## Result

Added a static packed R-tree to campion-geometry: generic items with a bounding-box function, binary x/y splits to leaves of at most 8 items paired level by level, width-first and centre orderings (centre by default), and box and checked-radius queries that share one pruning walk, with property, allocation and divan bench coverage documented in docs/geometry.md.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, cargo doc -D warnings)
- cargo +1.88.0 test --workspace --locked --no-run and cargo +1.88.0 test -p campion-geometry passed
- R-tree property tests against a brute-force scan and the counting-allocator test passed
