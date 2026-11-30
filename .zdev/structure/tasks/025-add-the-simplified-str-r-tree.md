+++
schema_version = 1
id = "structure-025"
key = "str-rtree"
area = "structure"
status = "open"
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

- [ ] Box and radius queries return exactly the items a brute-force scan returns, on generated inputs of both coordinate types and both orderings, including empty, single-item and many-duplicate inputs.
- [ ] A counting-allocator test shows that queries do not allocate.
- [ ] The documentation page reports the width-first and centre-ordering measurements and states the chosen default.

## Validation

- Run `just rust`.
- Run `just msrv`.
