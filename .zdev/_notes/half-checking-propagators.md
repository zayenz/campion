# Mining the half-checking propagators code

Source: https://github.com/zayenz/half-checking-propagators (MIT, Mikael
Zayenz Lagerkvist and Magnus Rattfeldt, 2019). It is the C++17 and Gecode 6.2
experiment code for the half-checking propagators paper, which is in the
repository's `paper/`. The user pointed at it on 2026-11-30 as worth mining.
Read at commit 8e4916c.

## Simplified STR spatial index

`code/src/utilities/spatial_index.h` is about 280 lines. It is an immutable
R-tree over integer bounding boxes, used for geometric look-ups. Paper §"No
Crossing Lines": the construction follows STR (Leutenegger, Lopez and Edgington,
ICDE 1997) with two changes:

- It splits in two recursively, alternating the x and y axes, down to leaves of
  at most 8 elements. STR tiles in √n slabs instead.
- It sorts each range by box width (or height), and only then by `max_x` (or
  `max_y`), instead of by centre. The paper reports a small but significant
  speed-up over plain STR ordering, because many edges are long and cover most
  others.

How it is built and queried:

- **Leaves:** each leaf holds a contiguous range of the reordered element array.
- **Internal nodes:** they are built bottom up by pairing the leaves breadth
  first, so the tree is binary.
- **Storage:** nodes live in one vector, with the root last.
- **Queries:** `visit(box, f)` and `collect(box)` walk every node whose box
  intersects the query box.

What it was used for (`code/src/utilities/tsp.cpp`,
`DominatedEdges::make_for_instance_spatial_index`):

- It indexes all n(n-1)/2 edges of a Euclidean TSP instance by their bounding
  boxes.
- For each edge it visits the edges whose boxes intersect, tests for an actual
  segment crossing, and keeps the pairs for which uncrossing gives a shorter
  tour. These are the dominated-edge pairs that the no-crossing-lines
  propagators prune with.

### Where it could go in Campion

- **`campion-tsp`** (planned, [hard-families.md](hard-families.md)): crossing
  and dominated edge pairs for Euclidean instances, and neighbour-list
  construction. This is the closest match to the original use.
- **A small geometry module** shared by families that need box or segment
  queries.
  - Clustering currently rules out any spatial index (clustering brief,
    "Boundaries"). DBSCAN on points would need radius queries rather than box
    intersection, though box queries can serve as a filter.
- **Open:** whether the width-first ordering still helps for point data, or
  only for long segments as in the paper. Measure it against plain STR before
  adopting it beyond TSP.

## Other material worth a look for `campion-tsp`

- `code/src/propagators/`:
  - `hk_1tree.cpp`: the Held-Karp 1-tree bound.
  - `christofides.cpp`: a Christofides-based heuristic bound.
  - `no_dominated_edges.cpp`, `no_warnsdorff_dominated_edges*.cpp`: the
    no-crossing-lines rules, with Warnsdorff variable selection.
  - These are Gecode propagators, so mine the reasoning and tests, not the
    code shape.
- `code/src/utilities/geometry.h`: points, bounding boxes, line segments and
  orientation tests in integer coordinates.
- `code/src/utilities/disjoint-set.h`.
- `code/data/euc2d_tsplib/`: a TSPLIB EUC_2D subset with some optimal tours.
  Campion should read TSPLIB through Iris instead.
