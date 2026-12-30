"""Cross-checks Campion's graph, network, path-search, flow and clustering commands against
NetworkX, SciPy, OR-tools and scikit-learn.

This is the opt-in Tier 2 check in docs/testing-and-benchmarking.md. For every instance that a
benchmarks/graph-*.toml, benchmarks/network-*.toml or benchmarks/path-search-*.toml
manifest names, except the PACE treewidth graphs, it runs `campion graph <problem> <file> --json`,
`campion network <measure> <file> --json` or `campion path-search <command> <file> --json`,
by the family that the manifest's solver id starts with, and compares the recorded value
with a reference library's. It compares values, not
edges, because the libraries break ties differently. Every weight is an integer, so
NetworkX's matching and SciPy's assignment are exact on these instances.

The path-search commands start from node 1 and end at the last node, their defaults. It
reads their `p sp` and `p ratio` files with Iris and the crates' own reader specs, and
keeps the lightest of parallel arcs. Every distance of Dijkstra is compared with NetworkX's
Dijkstra, every distance of Bellman-Ford and of the DAG paths, shortest and longest, with
its Bellman-Ford, and every entry of Floyd-Warshall's and Johnson's matrices with SciPy's `shortest_path` by the
same method. The distance of the contraction hierarchy, A* and bidirectional Dijkstra is
compared with NetworkX's Dijkstra, and the sum of Yen's k lengths with the first k of
NetworkX's `shortest_simple_paths`. NetworkX has no minimum mean or ratio cycle, Karp's or
other, so for those the script checks Campion's cycle against the file and proves its
ratio least with NetworkX's `negative_edge_cycle`.

A minimum mean cycle is a minimum ratio cycle in which every arc takes time 1. The check
reads the cycle's edge ids from the run record, asserts that each arc's head is the next
one's tail, and computes its exact ratio p / q, which rounded to six decimal digits must
be the recorded cost. Campion's cycle shows that no ratio is above p / q, and NetworkX
finds no negative cycle under the weights q * w - p * t, which shows that no ratio is
below it.

For `graph.bottleneck_assignment` it runs `campion graph bottleneck-assignment` and compares
the bottleneck, the recorded cost, with a threshold search: a binary search over the
distinct finite costs for the least one at which SciPy's `maximum_bipartite_matching` of
the pairs that cost no more covers the smaller side.

For `graph.k_best_assignment` it runs `campion graph k-best-assignment` with its default k
and sums the cost of each assignment that the certificate lists from the arc costs of the
`p asn` file, read with Iris and campion-graph's own reader spec. It compares the first
cost with SciPy's `min_weight_full_bipartite_matching`, as for `graph.assignment`. SciPy has
no k-best assignment, so on an instance with at most ten nodes a side it also compares the
whole list of costs with the k least of an exhaustive enumeration, in which parallel edges
give distinct assignments. A missing or extra assignment then shows as a mismatch.

For `graph.push_relabel` it runs `campion graph max-flow --algorithm push-relabel`, with
and without `--fifo`, and compares each flow value with NetworkX's `maximum_flow_value`, as
for `graph.dinic`.

For `graph.hao_orlin` it runs `campion graph global-min-cut --algorithm hao-orlin` on a
`p sp` file and compares the cut value with the least of SciPy's `maximum_flow` values from
node 1 to every other node and back. NetworkX has no directed global minimum cut, and its
own maximum flows are too slow for the thousands of pairs.

For `network.diameter` it runs `campion network diameter`, with `--weighted` where the
manifest entry's options set `weighted`, and compares the diameter with NetworkX's
`diameter`: on the simple graph of a graph file, or on the digraph of a `p sp` file read
with Iris, and with weights on the lightest of parallel edges, a `p edge` file read with
Iris too.

For `network.eccentricity` it runs `campion network eccentricity`, with `--weighted` where
the manifest entry's options set `weighted`, and compares every node's eccentricity with
NetworkX's `eccentricity` on the same graph or digraph as for `network.diameter`, which
takes out-distances on a digraph.

For `network.closeness` it runs `campion network closeness`, with `--weighted` and
`--harmonic` where the manifest entry's options set `weighted` and `harmonic`, and compares
every node's score with NetworkX's `closeness_centrality`, with its default Wasserman-Faust
correction, or `harmonic_centrality`, on the same graph or digraph as for
`network.diameter`; both take incoming distances on a digraph, as Campion does. The scores
agree within a relative 1e-9, as `agree` compares floats. It compares the distance total,
the recorded cost, exactly with the sum of NetworkX's shortest path lengths.

For `network.betweenness` it runs `campion network betweenness --edges`, with `--weighted`
where the manifest entry's options set `weighted`, and compares every node's betweenness
with NetworkX's unnormalised `betweenness_centrality`, and every edge's with its
unnormalised `edge_betweenness_centrality`, on the same graph or digraph as for
`network.diameter`, within a relative 1e-9, as `agree` compares floats. Each input edge
carries the value of its pair in that graph, except a self-loop and, with weights, an
edge heavier than the lightest of its parallel edges, which carry 0. It compares the
recorded cost, the largest betweenness times 1000, with NetworkX's largest betweenness
times 1000 rounded half up, as Rust's `f64::round` rounds a positive value.

For `network.pagerank` it runs `campion network pagerank` with its defaults, with
`--dangling uniform`, with `--alpha 0.5` and with `--personalise 1`, and compares each
score vector with NetworkX's `pagerank` on the multigraph, read with Iris, or from an
edge list as Campion compacts its ids, in which every parallel edge and self-loop is a
link. The 1-norm distance must be within the sum of the
two error bounds: Campion's residual over 1 - alpha, and NetworkX's, which stops when a
step moves the vector by less than N times its tolerance, so that its residual is below
alpha times that. NetworkX runs with a tolerance of 1e-10 per node here.

For `network.eigenvector` it runs `campion network eigenvector` and compares the vector
with NetworkX's `eigenvector_centrality` on the simple graph, read with Iris, in which
each edge weighs as many as its parallel edges and a self-loop weighs its count: the
adjacency matrix that Campion counts links by. Both iterate on A + I and normalise to
unit length. NetworkX stops when a step moves its vector by less than N times its
tolerance, 1e-13 per node here, and the largest entry of the difference must be within
1e-8.

For `network.katz` it runs `campion network katz` with its defaults, alpha 0.1 and beta
1, and compares the vector with NetworkX's `katz_centrality(..., normalized=False)` on the
same simple graph or digraph weighted by multiplicity. NetworkX stops when a step moves
its vector by less than N times its tolerance, 1e-13 per node here, and the largest entry
of the difference must be within 1e-9 times the largest score or 1, whichever is larger.

For `graph.maximal_cliques` it runs `campion graph maximal-cliques` and compares the number
of maximal cliques of each size, the certificate, and their total, the recorded cost, with
those of NetworkX's `find_cliques` on the simple graph.

For `graph.edge_colouring` it runs `campion graph edge-colouring`. NetworkX has no edge
colouring, so it checks Campion's: every edge but a self-loop has a colour, no node has two
edges of one colour, the recorded cost is the number of colours, and the recorded bound is
the largest degree in NetworkX's multigraph of the file. The cost must equal that degree
where NetworkX's `is_bipartite` holds, and be at most one more elsewhere.

For `graph.dominators` it runs `campion graph dominators` from node 1, reads the `p sp`
file with Iris, and compares each node's immediate dominator with NetworkX's
`immediate_dominators`, and the depth sum of the dominator tree with the recorded cost.

For `graph.two_sat` it runs `campion graph two-sat`, reads the `p cnf` file with Iris and
the `dimacs-cnf` spec, and compares whether the formula is satisfiable with NetworkX's
`strongly_connected_components` on the implication graph: the formula is unsatisfiable
exactly when a component holds a literal and its negation. It also counts the clauses
that Campion's assignment breaks, which must be none.

For `graph.euler` it runs `campion graph euler`, reads the `p edge` or `p sp` file with Iris
as a multigraph or multi-digraph, keeping parallel edges and self-loops, and compares
whether a trail exists and whether it is closed with NetworkX's `has_eulerian_path` and
`eulerian_path`, and the recorded cost with the length of NetworkX's trail. NetworkX asks
the whole graph to be connected, so nodes without edges are dropped first. It also walks
Campion's trail, which must take each edge once, forward on a digraph, each arc starting
where the one before ends.

For `graph.planarity` it runs `campion graph planarity` and compares the verdict with
NetworkX's `check_planarity` on the simple graph, and the recorded cost, the face count, with
Euler's formula, edges - nodes + components + 1, which counts parallel edges and self-loops.
It also reads the certificate, the arcs around each node, as a NetworkX `PlanarEmbedding` of
the simple graph, whose `check_structure` must accept it.

For `graph.circulation` it runs `campion graph circulation`, reads the `p min` file with
Iris and campion-graph's own reader spec, and compares whether a flow exists with whether
NetworkX's `network_simplex` finds one at zero cost once the lower bounds are moved into
the demands. Flows are not unique, so it checks feasibility only, and counts the arcs out
of bounds and the nodes out of balance under Campion's flow, which must be none.

For `network.hits` it runs `campion network hits` and compares the hubs and the
authorities with NetworkX's `hits` on the same simple graph or digraph weighted by
multiplicity. Both normalise each vector to sum 1. NetworkX stops when a step moves its
hubs, scaled to a largest entry of 1, by less than its tolerance in the 1-norm, 1e-11
here, and the largest entry of either difference must be within 1e-9.

For `network.louvain` it runs `campion network louvain` at resolution 1, with `--seed`
where the manifest entry's options set `seed`, and otherwise seed 0. The record's cost is
the modularity scaled by 4m², an exact integer, and its certificate holds each node's
community and that scale. It compares the scale exactly with 4m² for the m edges of the
simple graph, and the modularity, the cost over the scale as an exact fraction, with
NetworkX's `modularity` of Campion's communities on the simple graph. Louvain may leave a
community disconnected, so it prints the number of communities whose subgraph is not
connected by NetworkX's `is_connected` as information that never fails the check.
Louvain is a heuristic, and NetworkX's `louvain_communities` finds another partition, so
the modularity of NetworkX's partition, with seed 0, is printed beside it as a reference
and never fails the check.

For `network.leiden` it runs `campion network leiden` for modularity at resolution 1, with
`--seed` as for `network.louvain`, compares the scale and the modularity in the same way,
and counts the communities whose subgraph is not connected, which must be none. The
modularity of NetworkX's `leiden_communities` with `metric="modularity"`, whose default
is CPM, and seed 0 is printed beside it as a reference and never fails the check. A NetworkX that has
`leiden_communities` only through a backend raises `NotImplementedError`, and then its
`louvain_communities` gives the reference instead.

It also runs both `campion flow min-cost <file> --json --algorithm ...` solvers on every
instance of benchmarks/flow-ssp.toml and benchmarks/flow-network-simplex.toml, and compares
each total cost with NetworkX's `network_simplex` and OR-tools' `SimpleMinCostFlow`. It reads
those `p min` files with Iris and campion-graph's own reader spec.

The manifests' files are DIMACS, except for the public graphs, which are edge lists,
Matrix Market or METIS files that may be compressed as `.gz`, `.xz` or `.zst`. The
reference readers here decompress them and tell their layout as
`campion_graph::formats::read_graph` does: a `p` line or a `%%MatrixMarket` banner
decides, and otherwise the suffix before any compression does.

It then runs `campion graph statistics <file> --json` once on each distinct `p edge`
instance, and compares the degrees, the histogram, their extremes and mean, the degree
assortativity, each node's clustering, the average clustering and the transitivity with
NetworkX's on the simple graph. Campion's ratios are exact and NetworkX's are floats, so
those agree within a relative 1e-9. NetworkX's `average_clustering` refuses a graph
with no nodes, so that comparison skips one.

Last it compares Lloyd, Hamerly, mini-batch k-means and DBSCAN with scikit-learn, and the
four linkages with SciPy, on generated instances, as clustering_crosscheck.py describes.

Usage: python crosscheck.py CAMPION CAMPION_BENCH. `just crosscheck` runs it with the
optional `crosscheck` dependency group. It exits with 1 on any mismatch. It reaches
every instance, and NetworkX's general matching takes most of the time, about five
minutes on the largest Edmonds instance.
"""

import gzip
import json
import lzma
import math
import subprocess
import sys
import time
import tomllib
import warnings
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from fractions import Fraction
from functools import cache
from itertools import combinations, islice, pairwise
from pathlib import Path
from typing import Any, NamedTuple, cast

import clustering_crosscheck
import gecode_iris as iris
import networkx as nx
import numpy as np
from ortools.graph.python import min_cost_flow
from scipy.sparse import coo_array
from scipy.sparse.csgraph import (
    connected_components,
    csgraph_from_dense,
    maximum_bipartite_matching,
    maximum_flow,
    min_weight_full_bipartite_matching,
    shortest_path,
)

INFINITY = 2**63 - 1
CACHE = Path("target/bench-cache")
MIN_COST_SPEC = Path("crates/campion-graph/formats/min.iris")
EDGE_SPEC = Path("crates/campion-graph/formats/edge.iris")
SHORTEST_PATH_SPEC = Path("crates/campion-graph/formats/sp.iris")
ASSIGNMENT_SPEC = Path("crates/campion-graph/formats/asn.iris")
# The node limit of campion_graph::brute_force's assignment oracles.
MAX_ENUMERATED_NODES = 10
CNF_SPEC = Path("crates/campion-graph/formats/dimacs-cnf.iris")
RATIO_SPEC = Path("crates/campion-path-search/formats/ratio.iris")
PAGERANK_TOLERANCE = 1e-10
EIGENVECTOR_TOLERANCE = 1e-13
EIGENVECTOR_AGREEMENT = 1e-8
KATZ_TOLERANCE = 1e-13
KATZ_AGREEMENT = 1e-9
HITS_TOLERANCE = 1e-11
HITS_AGREEMENT = 1e-9
FLOW_MANIFESTS = (Path("benchmarks/flow-ssp.toml"), Path("benchmarks/flow-network-simplex.toml"))
# The PACE graphs are not chordal, so min-fill's width there depends on how ties break, and
# NetworkX breaks them its own way.
UNCOMPARED_MANIFESTS = (Path("benchmarks/graph-min-fill-pace.toml"),)


Edge = tuple[int, int, int]
# A distance, or "inf" where the source cannot reach the node, as in a run record.
Distance = int | str

EDGE_LIST_SUFFIXES = (".txt", ".edges", ".el", ".tsv")
METIS_SUFFIXES = (".graph", ".metis")


def read_text(path: Path) -> str:
    """Returns the text of a file, decompressed by its last suffix: `.gz`, `.xz` or
    `.zst`, or none."""
    data = path.read_bytes()
    match path.suffix:
        case ".gz":
            data = gzip.decompress(data)
        case ".xz":
            data = lzma.decompress(data)
        case ".zst":
            # The standard library has zstd from Python 3.14.
            from compression import zstd

            data = zstd.decompress(data)
    return data.decode()


def layout(path: Path, text: str) -> str:
    """Returns `dimacs`, `matrix market`, `edge list` or `metis` for the file at `path`,
    whose text is `text`, by the table of `campion_graph::formats`."""
    if problem_of(text) is not None:
        return "dimacs"
    if text.startswith("%%MatrixMarket"):
        return "matrix market"
    suffix = path.with_suffix("").suffix if path.suffix in (".gz", ".xz", ".zst") else path.suffix
    if suffix in EDGE_LIST_SUFFIXES:
        return "edge list"
    if suffix in METIS_SUFFIXES:
        return "metis"
    if suffix == ".mtx":
        return "matrix market"
    raise ValueError(f"cannot tell the layout of {path}")


def problem_of(text: str) -> str | None:
    """Returns the problem that a DIMACS `p` line names, such as `edge`, when a `p` line
    comes before any other data."""
    for line in text.splitlines():
        fields = line.split()
        if fields and fields[0] != "c":
            return fields[1] if fields[0] == "p" and len(fields) > 1 else None
    return None


def read_unweighted(path: Path) -> tuple[int, list[tuple[int, int]]]:
    """Returns the node count and the edges, numbered from one, of a file in any layout.
    An edge list's ids count in ascending order, and a METIS edge appears from both
    ends."""
    text = read_text(path)
    lines = [line.split() for line in text.splitlines()]
    match layout(path, text):
        case "dimacs":
            nodes, edges, _ = read_dimacs(path)
            return nodes, [(u, v) for u, v, _ in edges]
        case "edge list":
            pairs = [(int(fields[0]), int(fields[1])) for fields in lines if fields and fields[0][0] not in "#%"]
            file_ids = sorted({file_id for pair in pairs for file_id in pair})
            node = {file_id: index + 1 for index, file_id in enumerate(file_ids)}
            return len(file_ids), [(node[u], node[v]) for u, v in pairs]
        case "matrix market":
            rows = [fields for fields in lines if fields and not fields[0].startswith("%")]
            return int(rows[0][0]), [(int(fields[0]), int(fields[1])) for fields in rows[1:]]
        case "metis":
            # Blank lines are nodes without neighbours, so only comments are dropped.
            lines = [fields for fields in lines if not (fields and fields[0].startswith("%"))]
            header = next(index for index, fields in enumerate(lines) if fields)
            nodes = int(lines[header][0])
            has_weights = len(lines[header]) > 2 and int(lines[header][2]) == 1
            node_lines = lines[header + 1 : header + 1 + nodes]
            step = 2 if has_weights else 1
            return nodes, [(u, int(v)) for u, fields in enumerate(node_lines, 1) for v in fields[::step]]
    raise AssertionError("layout returns one of four layouts")


def read_dimacs(path: Path) -> tuple[int, list[Edge], list[tuple[int, str]]]:
    """Returns the node count, the edges as (tail, head, weight) numbered from one, and
    the `n` lines as (node, designator). An edge without a weight weighs 1."""
    nodes = 0
    edges: list[Edge] = []
    designators: list[tuple[int, str]] = []
    for line in read_text(path).splitlines():
        fields = line.split()
        if not fields or fields[0] == "c":
            continue
        if fields[0] == "p":
            nodes = int(fields[2])
        elif fields[0] in ("e", "a"):
            weight = int(fields[3]) if len(fields) > 3 else 1
            edges.append((int(fields[1]), int(fields[2]), weight))
        elif fields[0] == "n":
            designators.append((int(fields[1]), fields[2] if len(fields) > 2 else ""))
    return nodes, edges, designators


def finite(edges: list[Edge]) -> list[Edge]:
    """Returns the edges, and fails on an infinite weight, which only max flow models."""
    if any(w == INFINITY for _, _, w in edges):
        raise ValueError("an infinite weight outside a flow network")
    return edges


def simple_graph(path: Path, keep: Callable[[int, int], int] | str, directed: bool = False) -> Any:
    """Returns a NetworkX graph without self-loops, in which `keep` picks the weight of
    parallel edges: `min` for a forest or arborescence, `max` for a matching, `sum` for a
    cut."""
    nodes, edges, _ = read_dimacs(path)
    graph = nx.DiGraph() if directed else nx.Graph()
    graph.add_nodes_from(range(1, nodes + 1))
    for u, v, w in finite(edges):
        if u == v:
            continue
        if graph.has_edge(u, v):
            old = graph[u][v]["weight"]
            w = old + w if isinstance(keep, str) else keep(old, w)
        graph.add_edge(u, v, weight=w)
    return graph


@cache
def spanning_forest(path: Path) -> int:
    return int(nx.minimum_spanning_tree(simple_graph(path, min)).size(weight="weight"))


@cache
def bipartite_matching(path: Path) -> int:
    graph = simple_graph(path, max)
    colour = nx.bipartite.color(graph)
    left = sorted(v for v in graph if colour[v] == 0)
    right = sorted(v for v in graph if colour[v] == 1)
    row = {v: i for i, v in enumerate(left)}
    column = {v: i for i, v in enumerate(right)}
    pairs = [(row[u], column[v]) if colour[u] == 0 else (row[v], column[u]) for u, v in graph.edges]
    rows, columns = zip(*pairs, strict=True)
    matrix = coo_array((np.ones(len(pairs)), (rows, columns)), shape=(len(left), len(right))).tocsr()
    return int((maximum_bipartite_matching(matrix, perm_type="column") >= 0).sum())


def matching_weight(graph: Any, matching: set[tuple[int, int]]) -> int:
    return sum(graph[u][v]["weight"] for u, v in matching)


@cache
def cardinality_matching(path: Path) -> int:
    return len(nx.max_weight_matching(simple_graph(path, max), maxcardinality=True, weight=None))


@cache
def weighted_matchings(path: Path) -> tuple[int, int, int | None]:
    """Returns the greatest weight of any matching and of a largest matching, and the
    least weight of a perfect matching, or None when there is none. The maximising modes
    keep the heaviest of parallel edges, and the perfect mode the lightest."""
    graph = simple_graph(path, max)
    heaviest = matching_weight(graph, nx.max_weight_matching(graph))
    largest = nx.max_weight_matching(graph, maxcardinality=True)
    perfect = None
    if 2 * len(largest) == graph.number_of_nodes():
        lightest = simple_graph(path, min)
        top = max(w for _, _, w in lightest.edges(data="weight"))
        flipped = nx.Graph()
        flipped.add_weighted_edges_from((u, v, top + 1 - w) for u, v, w in lightest.edges(data="weight"))
        perfect = matching_weight(lightest, nx.max_weight_matching(flipped, maxcardinality=True))
    return heaviest, matching_weight(graph, largest), perfect


@cache
def assignment(path: Path) -> int:
    nodes, edges, designators = read_dimacs(path)
    left = sorted(v for v, _ in designators)
    right = sorted(set(range(1, nodes + 1)) - set(left))
    row = {v: i for i, v in enumerate(left)}
    column = {v: i for i, v in enumerate(right)}
    cheapest: dict[tuple[int, int], int] = {}
    for u, v, w in finite(edges):
        cheapest[u, v] = min(w, cheapest.get((u, v), w))
    # SciPy reads a zero as no edge, so shift every cost above zero. Every assignment
    # covers the smaller side, so the shift adds the same amount to each.
    shift = 1 - min(cheapest.values())
    rows = [row[u] for u, _ in cheapest]
    columns = [column[v] for _, v in cheapest]
    costs = np.array([w + shift for w in cheapest.values()], dtype=np.float64)
    matrix = coo_array((costs, (rows, columns)), shape=(len(left), len(right))).tocsr()
    chosen_rows, chosen_columns = min_weight_full_bipartite_matching(matrix)
    total = sum(cheapest[left[r], right[c]] for r, c in zip(chosen_rows, chosen_columns, strict=True))
    return int(total)


def arc_costs(path: Path) -> list[int]:
    """Reads each arc's cost from a `p asn` file with Iris, in file order. A row whose
    `first` is 0 is an `n` line, which has no arc."""
    data = iris.Spec.load(ASSIGNMENT_SPEC).read(read_text(path).encode(), origin=str(path))
    return [cost for first, cost in zip(data.ints("first"), data.ints("cost"), strict=True) if first != 0]


def listed_costs(record: dict[str, Any], path: Path) -> list[int]:
    """Returns the cost of each assignment of a k-best certificate, in its order. The
    certificate lists each assignment's edge count and then its edge ids."""
    listed = certificate(record)
    costs = arc_costs(path)
    totals: list[int] = []
    start = 0
    while start < len(listed):
        end = start + 1 + listed[start]
        totals.append(sum(costs[edge] for edge in listed[start + 1 : end]))
        start = end
    return totals


@cache
def enumerated_assignment_costs(path: Path) -> list[int] | None:
    """Returns the cost of every assignment that covers the smaller side, in ascending
    order, trying every edge of each node of that side, or None above
    MAX_ENUMERATED_NODES nodes on either side. Parallel edges give distinct assignments
    and a self-loop is never chosen, as in `campion_graph::brute_force`."""
    nodes, edges, designators = read_dimacs(path)
    left = {v for v, _ in designators}
    right = set(range(1, nodes + 1)) - left
    if max(len(left), len(right)) > MAX_ENUMERATED_NODES:
        return None
    smaller = left if len(left) <= len(right) else right
    choices: dict[int, list[tuple[int, int]]] = {v: [] for v in smaller}
    for u, v, w in finite(edges):
        if u == v:
            continue
        near, far = (u, v) if u in smaller else (v, u)
        choices[near].append((far, w))
    order = sorted(smaller)
    totals: list[int] = []

    def extend(depth: int, used: set[int], total: int) -> None:
        if depth == len(order):
            totals.append(total)
            return
        for far, w in choices[order[depth]]:
            if far not in used:
                extend(depth + 1, used | {far}, total + w)

    extend(0, set(), 0)
    return sorted(totals)


@cache
def bottleneck_assignment(path: Path) -> int:
    """Returns the least largest cost of an assignment that covers the smaller side, by a
    binary search over the distinct finite costs, or 0 when the smaller side is empty. The
    manifests' instances are feasible, so an infeasible one raises."""
    nodes, edges, designators = read_dimacs(path)
    left = sorted(v for v, _ in designators)
    right = sorted(set(range(1, nodes + 1)) - set(left))
    row = {v: i for i, v in enumerate(left)}
    column = {v: i for i, v in enumerate(right)}
    pairs = [(row[u], column[v], w) for u, v, w in finite(edges)]
    smaller = min(len(left), len(right))
    if smaller == 0:
        return 0

    def covers(threshold: int) -> bool:
        kept = [(r, c) for r, c, w in pairs if w <= threshold]
        if not kept:
            return False
        rows, columns = zip(*kept, strict=True)
        matrix = coo_array((np.ones(len(kept)), (rows, columns)), shape=(len(left), len(right))).tocsr()
        return int((maximum_bipartite_matching(matrix, perm_type="column") >= 0).sum()) == smaller

    thresholds = sorted({w for _, _, w in pairs})
    if not thresholds or not covers(thresholds[-1]):
        raise ValueError(f"{path} has no assignment that covers its smaller side")
    low, high = 0, len(thresholds) - 1
    while low < high:
        middle = (low + high) // 2
        if covers(thresholds[middle]):
            high = middle
        else:
            low = middle + 1
    return thresholds[high]


@cache
def max_flow(path: Path) -> int:
    _, edges, designators = read_dimacs(path)
    terminal = {kind: v for v, kind in designators}
    network = nx.DiGraph()
    for u, v, w in edges:
        if u == v:
            continue
        if w == INFINITY or (network.has_edge(u, v) and "capacity" not in network[u][v]):
            # NetworkX reads an arc without a capacity as infinite.
            network.add_edge(u, v)
            network[u][v].pop("capacity", None)
        else:
            network.add_edge(u, v, capacity=network.get_edge_data(u, v, {}).get("capacity", 0) + w)
    return nx.maximum_flow_value(network, terminal["s"], terminal["t"])


@cache
def global_min_cut(path: Path) -> int:
    return nx.stoer_wagner(simple_graph(path, "sum"))[0]


@cache
def directed_global_min_cut(path: Path) -> int:
    """Returns the least cut of a `p sp` digraph read with Iris, with parallel arcs summed
    and self-loops dropped: the least of SciPy's maximum flows from node 1 to every other
    node and back, since every cut separates node 1 from some node one way or the other."""
    nodes, arcs = timed_arcs(path)
    kept = [arc for arc in arcs if arc.tail != arc.head]
    if any(arc.weight == INFINITY for arc in kept):
        raise ValueError(f"{path} has an infinite capacity")
    capacities = coo_array(
        (
            [arc.weight for arc in kept],
            ([arc.tail - 1 for arc in kept], [arc.head - 1 for arc in kept]),
        ),
        shape=(nodes, nodes),
        dtype=np.int32,
    ).tocsr()
    return min(
        int(maximum_flow(capacities, source, sink).flow_value)
        for other in range(1, nodes)
        for source, sink in ((0, other), (other, 0))
    )


@cache
def cut_tree(path: Path) -> int:
    tree = nx.gomory_hu_tree(simple_graph(path, "sum"), capacity="weight")
    return int(tree.size(weight="weight"))


@cache
def components(path: Path) -> tuple[int, list[int]]:
    nodes, edges, _ = read_dimacs(path)
    tails = [u - 1 for u, _, _ in edges]
    heads = [v - 1 for _, v, _ in edges]
    matrix = coo_array((np.ones(len(edges)), (tails, heads)), shape=(nodes, nodes)).tocsr()
    count, labels = connected_components(matrix, directed=True, connection="strong")
    return int(count), canonical(labels)


def canonical(labels: Any) -> list[int]:
    """Renumbers labels in order of first appearance, so that equal partitions compare
    equal."""
    seen: dict[Any, int] = {}
    return [seen.setdefault(label, len(seen)) for label in labels]


@cache
def core_numbers(path: Path) -> list[int]:
    """Returns each node's core number, counting distinct neighbours other than itself."""
    graph = simple_graph(path, max)
    cores = nx.core_number(graph)
    return [cores[node] for node in range(1, graph.number_of_nodes() + 1)]


def colouring_checks(record: dict[str, Any], graph: Any) -> Iterator[tuple[str, Any, Any]]:
    """Yields what NetworkX confirms of a colouring record: the colouring is proper, uses
    the reported number of colours and at most the maximum degree plus one, and the nodes
    after the colours form a clique. Counts depend on tie-breaking, so no count is
    compared with `greedy_color`'s."""
    certificate = record["solution"]["certificate"]
    nodes = graph.number_of_nodes()
    # Campion counts nodes from zero and the graph from one.
    colours = {node + 1: colour for node, colour in enumerate(certificate[:nodes])}
    clique = [node + 1 for node in certificate[nodes:]]
    yield "proper", all(colours[u] != colours[v] for u, v in graph.edges), True
    yield "colour count", cost(record), len(set(colours.values()))
    yield "within degree + 1", cost(record) <= max((degree for _, degree in graph.degree), default=0) + 1, True
    is_clique = len(set(clique)) == len(clique) and all(graph.has_edge(u, v) for u, v in combinations(clique, 2))
    yield "clique", is_clique, True
    yield "clique bound", record["bound"], len(clique)


@cache
def triangles(path: Path) -> list[int]:
    """Returns the number of triangles that hold each node of the simple graph."""
    graph = unweighted_simple_graph(path)
    counts = nx.triangles(graph)
    return [counts[node] for node in sorted(graph)]


@cache
def maximal_clique_sizes(path: Path) -> list[int]:
    """Returns the number of maximal cliques of each size, from size zero, in NetworkX's
    `find_cliques` on the simple graph."""
    counts: list[int] = []
    for clique in nx.find_cliques(unweighted_simple_graph(path)):
        counts.extend([0] * (len(clique) + 1 - len(counts)))
        counts[len(clique)] += 1
    return counts


def edge_colouring_checks(record: dict[str, Any], path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields what NetworkX confirms of an edge colouring record: the colouring is proper,
    uses the reported number of colours, and stays within the bound that the maximum degree
    sets, which is the degree itself on a bipartite graph."""
    nodes, edges = read_unweighted(path)
    # Campion gives a self-loop the colour -1.
    certificate = record["solution"]["certificate"]
    coloured = [((u, v), colour) for (u, v), colour in zip(edges, certificate, strict=True) if u != v]
    colours = [colour for _, colour in coloured]
    coloured_ends = {(node, colour) for ends, colour in coloured for node in ends}
    graph = nx.MultiGraph()
    graph.add_nodes_from(range(1, nodes + 1))
    graph.add_edges_from(ends for ends, _ in coloured)
    maximum_degree = max((degree for _, degree in graph.degree), default=0)
    yield "coloured", all(colour >= 0 for colour in colours), True
    yield "proper", len(coloured_ends), 2 * len(colours)
    yield "colour count", cost(record), len(set(colours))
    yield "degree bound", record["bound"], maximum_degree
    allowed = maximum_degree if nx.is_bipartite(graph) else maximum_degree + 1
    yield "within the allowed colours", maximum_degree <= cost(record) <= allowed, True


@cache
def truss_sizes(path: Path, largest: int) -> list[int]:
    """Returns the number of edges in NetworkX's k-truss of the simple graph, for each k
    from 2 to one past `largest`, where it should be empty."""
    graph = unweighted_simple_graph(path)
    return [nx.k_truss(graph, k).number_of_edges() for k in range(2, largest + 2)]


def our_truss_sizes(path: Path, certificate: list[int], largest: int) -> list[int]:
    """Returns the number of distinct pairs whose truss number is k or more, for each k
    from 2 to one past `largest`, from the truss number of each edge that opens the
    certificate, in the file's order."""
    _, edges = read_unweighted(path)
    truss_numbers = {
        (min(u, v), max(u, v)): number
        for (u, v), number in zip(edges, certificate[: len(edges)], strict=True)
        if u != v
    }
    return [sum(number >= k for number in truss_numbers.values()) for k in range(2, largest + 2)]


@cache
def chordal(path: Path) -> tuple[bool, int | None]:
    """Returns whether the simple graph is chordal, and its clique number if it is."""
    graph = unweighted_simple_graph(path)
    if not nx.is_chordal(graph):
        return False, None
    return True, max((len(clique) for clique in nx.chordal_graph_cliques(graph)), default=0)


def treewidth_bound(path: Path, heuristic: str) -> int:
    """Returns the width of NetworkX's min-fill or min-degree tree decomposition of the
    simple graph. Widths can depend on how ties break, so the manifests hold graphs on
    which they do not."""
    graph = unweighted_simple_graph(path)
    match heuristic:
        case "min-fill":
            width, _ = nx.approximation.treewidth_min_fill_in(graph)
        case "min-degree":
            width, _ = nx.approximation.treewidth_min_degree(graph)
        case _:
            raise ValueError(f"no NetworkX heuristic {heuristic}")
    return width


@cache
def arborescence(path: Path) -> int:
    # NetworkX picks its own root, so drop the arcs into node 1, the command's default
    # root. Node 1 is then the only node that can be the root.
    graph = simple_graph(path, min, directed=True)
    graph.remove_edges_from(list(graph.in_edges(1)))
    return int(nx.minimum_spanning_arborescence(graph).size(weight="weight"))


@cache
def immediate_dominators(path: Path) -> list[int]:
    """Returns each node's immediate dominator from node 1 by NetworkX, counting nodes from
    zero, with -1 for node 1 and for each node it cannot reach, as in the command's
    certificate. The file is read with Iris."""
    nodes, arcs = timed_arcs(path)
    graph = nx.DiGraph()
    graph.add_nodes_from(range(1, nodes + 1))
    graph.add_edges_from((arc.tail, arc.head) for arc in arcs)
    # Some NetworkX versions map the start node to itself and others leave it out.
    dominators = nx.immediate_dominators(graph, 1)
    return [dominators[node] - 1 if node != 1 and node in dominators else -1 for node in range(1, nodes + 1)]


def depth_sum(dominators: list[int]) -> int:
    """Returns the sum of the depths in the tree from node 0 that `dominators` gives, level
    by level, with the root at depth zero."""
    children: dict[int, list[int]] = {}
    for node, dominator in enumerate(dominators):
        children.setdefault(dominator, []).append(node)
    total, depth, level = 0, 0, [0]
    while level:
        total += depth * len(level)
        depth += 1
        level = [child for node in level for child in children.get(node, [])]
    return total


@cache
def cnf_clauses(path: Path) -> list[list[int]]:
    """Returns the clauses of a `p cnf` file as lists of signed variable numbers, read with
    Iris."""
    data = iris.Spec.load(CNF_SPEC).read(read_text(path).encode(), origin=str(path))
    # The spec declares clause a list of integers per clause.
    return cast(list[list[int]], data["clause"])


def satisfiable(clauses: list[list[int]]) -> bool:
    """Returns whether a 2-SAT formula is satisfiable, by NetworkX: the clause a or b gives
    the implications not a to b and not b to a, and the formula is satisfiable exactly when
    no strongly connected component of those holds a literal and its negation. A clause of
    one literal is that literal twice."""
    graph = nx.DiGraph()
    for clause in clauses:
        first, second = clause[0], clause[-1]
        graph.add_edges_from([(-first, second), (-second, first)])
    components = nx.strongly_connected_components(graph)
    return not any(-literal in component for component in components for literal in component)


def broken_clauses(assignment: list[bool], clauses: list[list[int]]) -> int:
    """Returns the number of clauses in which `assignment`, a value per variable counted
    from zero, makes every literal false."""
    return sum(not any(assignment[abs(literal) - 1] == (literal > 0) for literal in clause) for clause in clauses)


@cache
def diameter(path: Path, weighted: bool) -> int:
    """Returns the diameter of the file's distance graph, as `distance_graph` reads it.
    NetworkX raises on a graph that is not connected and a digraph that is not strongly
    connected, so every manifest instance is. Its bounding search, which serves graphs
    only, keeps the large graphs from an all-pairs search."""
    weight = "weight" if weighted else None
    graph = distance_graph(path, weighted)
    if graph.is_directed():
        return nx.diameter(graph, weight=weight)
    return nx.diameter(graph, usebounds=True, weight=weight)


def eccentricities(path: Path, weighted: bool) -> list[int]:
    """Returns each node's eccentricity in the file's distance graph, as `distance_graph`
    reads it, in node order, by NetworkX's `eccentricity`, which searches from every node.
    On a digraph it takes out-distances, as Campion does."""
    graph = distance_graph(path, weighted)
    by_node = nx.eccentricity(graph, weight="weight" if weighted else None)
    return [by_node[node] for node in sorted(graph)]


def closeness_checks(binary: str, path: Path, options: dict[str, Any]) -> Iterator[tuple[str, Any, Any]]:
    """Yields Campion's scores beside NetworkX's closeness, or harmonic closeness if the
    entry's options set `harmonic`, in node order, and the distance total beside the sum of
    NetworkX's shortest path lengths, on the graph that `distance_graph` reads."""
    weighted, harmonic = options.get("weighted", False), options.get("harmonic", False)
    flags = [*(["--weighted"] if weighted else []), *(["--harmonic"] if harmonic else [])]
    record = campion(binary, "closeness", path, *flags, family="network")
    graph = distance_graph(path, weighted)
    weight = "weight" if weighted else None
    measure = nx.harmonic_centrality if harmonic else nx.closeness_centrality
    by_node = measure(graph, distance=weight)
    prefix = "weighted " if weighted else ""
    what = "harmonic closeness" if harmonic else "closeness"
    yield prefix + what, certificate(record)["scores"], [float(by_node[node]) for node in sorted(graph)]
    rows = nx.all_pairs_dijkstra_path_length(graph, weight=weight)
    yield prefix + "distance total", cost(record), sum(sum(row.values()) for _, row in rows)


def betweenness_checks(binary: str, path: Path, options: dict[str, Any]) -> Iterator[tuple[str, Any, Any]]:
    """Yields Campion's node and edge betweenness beside NetworkX's, unnormalised, and the
    recorded cost beside NetworkX's largest betweenness with three decimal digits, on the
    graph that `distance_graph` reads."""
    weighted = options.get("weighted", False)
    record = campion(binary, "betweenness", path, "--edges", *(["--weighted"] if weighted else []), family="network")
    graph = distance_graph(path, weighted)
    weight = "weight" if weighted else None
    by_node = nx.betweenness_centrality(graph, normalized=False, weight=weight)
    by_pair = nx.edge_betweenness_centrality(graph, normalized=False, weight=weight)
    nodes = [float(by_node[node]) for node in sorted(graph)]
    prefix = "weighted " if weighted else ""
    yield prefix + "betweenness", certificate(record)["nodes"], nodes
    yield prefix + "edge betweenness", certificate(record)["edges"], edge_values(path, graph, by_pair, weighted)
    yield prefix + "largest betweenness", cost(record), math.floor(max(nodes, default=0.0) * 1000 + 0.5)


def edge_values(path: Path, graph: Any, by_pair: dict[tuple[int, int], float], weighted: bool) -> list[float]:
    """Returns the value of each input edge of the file, in file order, from the values of
    the pairs of `graph`: a self-loop and, if `weighted`, an edge heavier than its pair's
    lightest edge carry 0."""
    _, _, ends = multigraph_ends(path)
    weights = edge_weights(path) if weighted else [None] * len(ends)
    values = []
    for (u, v), w in zip(ends, weights, strict=True):
        if u == v or (weighted and w != graph[u][v]["weight"]):
            values.append(0.0)
        else:
            values.append(float(by_pair[(u, v)] if (u, v) in by_pair else by_pair[(v, u)]))
    return values


def edge_weights(path: Path) -> list[int]:
    """Reads each edge's weight from a `p sp` or `p edge` file with Iris, in file order, an
    edge without a cost weighing 1."""
    text = read_text(path)
    if problem_of(text) == "sp":
        return [arc.weight for arc in timed_arcs(path)[1]]
    data = iris.Spec.load(EDGE_SPEC).read(text.encode(), origin=str(path))
    return list(data.ints("cost"))


def distance_graph(path: Path, weighted: bool) -> Any:
    """Returns the graph whose distances Campion's distance measures take: a `p sp` file's
    digraph of lightest arcs, or the file's simple graph, with the lightest of parallel
    edges if `weighted`. Without `weighted` the callers count edges and ignore weights."""
    if problem_of(read_text(path)) == "sp":
        return path_digraph(path)
    return lightest_graph(path) if weighted else unweighted_simple_graph(path)


def lightest_graph(path: Path) -> Any:
    """Reads a `p edge` file with Iris as a NetworkX graph without self-loops that keeps the
    lightest of parallel edges, an edge without a cost weighing 1. Nodes count from one."""
    text = read_text(path)
    data = iris.Spec.load(EDGE_SPEC).read(text.encode(), origin=str(path))
    graph = nx.Graph()
    # The spec declares node_count an integer.
    graph.add_nodes_from(range(1, cast(int, data["node_count"]) + 1))
    for u, v, w in zip(*(data.ints(name) for name in ("first", "second", "cost")), strict=True):
        if u != v and (not graph.has_edge(u, v) or w < graph[u][v]["weight"]):
            graph.add_edge(u, v, weight=w)
    return graph


def unweighted_simple_graph(path: Path) -> Any:
    """Returns the file's graph without self-loops or parallel edges, ignoring weights."""
    nodes, edges = read_unweighted(path)
    graph = nx.Graph()
    graph.add_nodes_from(range(1, nodes + 1))
    graph.add_edges_from((u, v) for u, v in edges if u != v)
    return graph


@cache
def multigraph_ends(path: Path) -> tuple[bool, int, list[tuple[int, int]]]:
    """Reads a `p sp` file as arcs and a `p edge` file as edges, with Iris, or an edge list
    as edges by `read_unweighted`, and returns whether they are directed, the node count
    and the ends of each in file order, keeping every parallel edge and self-loop and
    ignoring weights. Nodes count from one."""
    text = read_text(path)
    if layout(path, text) == "edge list":
        nodes, edges = read_unweighted(path)
        return False, nodes, edges
    directed = problem_of(text) == "sp"
    spec, ends = (SHORTEST_PATH_SPEC, ("tail", "head")) if directed else (EDGE_SPEC, ("first", "second"))
    data = iris.Spec.load(spec).read(text.encode(), origin=str(path))
    # The spec declares node_count an integer.
    return directed, cast(int, data["node_count"]), list(zip(*(data.ints(name) for name in ends), strict=True))


def link_graph(path: Path) -> Any:
    """Reads a `p sp` file as a NetworkX multi-digraph, and a `p edge` file or an edge list
    as a multigraph, as `multigraph_ends` does, keeping every parallel edge and self-loop
    and ignoring weights. Nodes count from one."""
    directed, nodes, ends = multigraph_ends(path)
    graph = nx.MultiDiGraph() if directed else nx.MultiGraph()
    graph.add_nodes_from(range(1, nodes + 1))
    graph.add_edges_from(ends)
    return graph


@cache
def euler_trail(path: Path) -> tuple[bool, bool | None, int | None]:
    """Returns whether NetworkX finds an Euler trail of the file's multigraph or
    multi-digraph, and if so whether its `eulerian_path` is closed and how many edges it
    takes. NetworkX asks the whole graph to be connected, so nodes without edges are
    dropped first."""
    graph = link_graph(path)
    graph.remove_nodes_from(list(nx.isolates(graph)))
    if not nx.has_eulerian_path(graph):
        return False, None, None
    trail = list(nx.eulerian_path(graph))
    return True, trail[0][0] == trail[-1][1], len(trail)


def walked_nodes(path: Path, arcs: list[int]) -> list[int] | None:
    """Returns the nodes that a run record's trail passes through, or None unless it takes
    each edge of the file once, forward on a digraph, each arc starting where the one
    before ends. Arc 2e runs along edge e and arc 2e + 1 back."""
    directed, _, ends = multigraph_ends(path)
    if sorted(arc // 2 for arc in arcs) != list(range(len(ends))) or (directed and any(arc % 2 for arc in arcs)):
        return None
    steps = [ends[arc // 2] if arc % 2 == 0 else ends[arc // 2][::-1] for arc in arcs]
    if any(tail != previous_head for (_, previous_head), (tail, _) in pairwise(steps)):
        return None
    return [steps[0][0], *(head for _, head in steps)] if steps else []


def euler_face_count(path: Path) -> int:
    """Returns the number of faces of a planar drawing of the file's multigraph in which the
    components share the outer face, by Euler's formula."""
    _, nodes, ends = multigraph_ends(path)
    return len(ends) - nodes + nx.number_connected_components(unweighted_simple_graph(path)) + 1


def is_planar_embedding(path: Path, rotation: list[int]) -> bool:
    """Returns whether `rotation` holds each arc of the file once, those that leave node 1
    first, then node 2 and so on, and NetworkX accepts the order of each node's neighbours as
    a planar embedding of the simple graph, which keeps the first of parallel edges. Arc 2e
    runs along edge e and arc 2e + 1 back."""
    _, nodes, ends = multigraph_ends(path)
    if sorted(rotation) != list(range(2 * len(ends))):
        return False
    arcs = [(ends[arc // 2] if arc % 2 == 0 else ends[arc // 2][::-1]) for arc in rotation]
    if any(tail > next_tail for (tail, _), (next_tail, _) in pairwise(arcs)):
        return False
    first_edges: dict[frozenset[int], int] = {}
    for edge, pair in enumerate(ends):
        first_edges.setdefault(frozenset(pair), edge)
    neighbours: dict[int, list[int]] = {node: [] for node in range(1, nodes + 1)}
    for arc, (tail, head) in zip(rotation, arcs, strict=True):
        if tail != head and first_edges[frozenset((tail, head))] == arc // 2:
            neighbours[tail].append(head)
    embedding = nx.PlanarEmbedding()
    embedding.set_data(neighbours)
    try:
        embedding.check_structure()
    except nx.NetworkXException:
        return False
    return True


@dataclass(frozen=True)
class PageRankRun:
    """One way to run `campion network pagerank`: alpha, whether dangling nodes send
    their score uniformly rather than along the jumps, and the one node that jumps go to,
    numbered from one, if not every node."""

    what: str
    alpha: float = 0.85
    uniform_dangling: bool = False
    personalised: int | None = None

    def flags(self) -> list[str]:
        flags = ["--alpha", str(self.alpha)]
        if self.uniform_dangling:
            flags += ["--dangling", "uniform"]
        if self.personalised is not None:
            flags += ["--personalise", str(self.personalised)]
        return flags


PAGERANK_RUNS = (
    PageRankRun("pagerank"),
    PageRankRun("uniform dangling", uniform_dangling=True),
    PageRankRun("alpha 0.5", alpha=0.5),
    PageRankRun("personalised", personalised=1),
)


def pagerank_checks(binary: str, path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields, for each run of PAGERANK_RUNS, whether Campion's scores are within the two
    error bounds of NetworkX's."""
    graph = link_graph(path)
    for run in PAGERANK_RUNS:
        certificate = campion(binary, "pagerank", path, *run.flags(), family="network")["solution"]["certificate"]
        theirs = nx.pagerank(
            graph,
            alpha=run.alpha,
            personalization=None if run.personalised is None else {run.personalised: 1.0},
            dangling={node: 1.0 for node in graph} if run.uniform_dangling else None,
            tol=PAGERANK_TOLERANCE,
            max_iter=10_000,
        )
        distance = sum(abs(ours - theirs[node]) for node, ours in enumerate(certificate["scores"], 1))
        their_bound = run.alpha * graph.number_of_nodes() * PAGERANK_TOLERANCE / (1 - run.alpha)
        # A little more for the rounding of the two distance sums.
        allowance = certificate["error_bound"] + their_bound + 1e-12
        verdict = "within bounds" if distance <= allowance else f"off by {distance:.3e} > {allowance:.3e}"
        yield run.what, verdict, "within bounds"


def weighted_link_graph(path: Path) -> Any:
    """Reads the links of link_graph as a NetworkX simple graph or digraph in which each edge
    weighs as many as its parallel edges and a self-loop weighs its count: the adjacency
    matrix that Campion counts links by."""
    links = link_graph(path)
    graph = nx.DiGraph() if links.is_directed() else nx.Graph()
    graph.add_nodes_from(links)
    for u, v in links.edges():
        multiplicity = graph.get_edge_data(u, v, {"weight": 0})["weight"]
        graph.add_edge(u, v, weight=multiplicity + 1)
    return graph


def eigenvector_checks(binary: str, path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields whether Campion's centrality is within EIGENVECTOR_AGREEMENT of NetworkX's in
    every entry."""
    graph = weighted_link_graph(path)
    theirs = nx.eigenvector_centrality(graph, max_iter=100_000, tol=EIGENVECTOR_TOLERANCE, weight="weight")
    certificate = campion(binary, "eigenvector", path, family="network")["solution"]["certificate"]
    difference = max(abs(ours - theirs[node]) for node, ours in enumerate(certificate["scores"], 1))
    verdict = "within tolerance" if difference <= EIGENVECTOR_AGREEMENT else f"off by {difference:.3e}"
    yield "eigenvector", verdict, "within tolerance"


def katz_checks(binary: str, path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields whether Campion's centrality is within KATZ_AGREEMENT of NetworkX's in every
    entry, relative to the largest score or 1."""
    theirs = nx.katz_centrality(
        weighted_link_graph(path),
        alpha=0.1,
        beta=1.0,
        max_iter=10_000,
        tol=KATZ_TOLERANCE,
        normalized=False,
        weight="weight",
    )
    scores = campion(binary, "katz", path, family="network")["solution"]["certificate"]["scores"]
    difference = max((abs(ours - theirs[node]) for node, ours in enumerate(scores, 1)), default=0.0)
    allowance = KATZ_AGREEMENT * max([1.0, *map(abs, scores)])
    verdict = "within tolerance" if difference <= allowance else f"off by {difference:.3e} > {allowance:.3e}"
    yield "katz", verdict, "within tolerance"


def hits_checks(binary: str, path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields whether Campion's hubs and authorities are each within HITS_AGREEMENT of
    NetworkX's in every entry."""
    their_hubs, their_authorities = nx.hits(weighted_link_graph(path), max_iter=100_000, tol=HITS_TOLERANCE)
    certificate = campion(binary, "hits", path, family="network")["solution"]["certificate"]
    for side, theirs in (("hubs", their_hubs), ("authorities", their_authorities)):
        difference = max((abs(ours - theirs[node]) for node, ours in enumerate(certificate[side], 1)), default=0.0)
        verdict = "within tolerance" if difference <= HITS_AGREEMENT else f"off by {difference:.3e}"
        yield f"hits {side}", verdict, "within tolerance"


def louvain_checks(binary: str, path: Path, options: dict[str, Any]) -> Iterator[tuple[str, Any, Any]]:
    """Yields the checks of quality_checks, then the number of Campion's communities that
    are not connected, against itself, since Louvain allows them, and the modularity of
    NetworkX's Louvain as a reference that always agrees with itself."""
    graph = unweighted_simple_graph(path)
    record = campion(binary, "louvain", path, *seed_flags(options), family="network")
    communities = communities_of(record)
    yield from quality_checks(graph, record, communities)
    disconnected = disconnected_communities(graph, communities)
    yield "disconnected", disconnected, disconnected
    reference = nx.community.modularity(graph, nx.community.louvain_communities(graph, seed=0))
    yield "networkx louvain", reference, reference


def leiden_checks(binary: str, path: Path, options: dict[str, Any]) -> Iterator[tuple[str, Any, Any]]:
    """Yields the checks of quality_checks, the number of Campion's communities that are
    not connected against none, and then the modularity of NetworkX's Leiden, or of its
    Louvain without a pure-Python Leiden, as a reference that always agrees with itself."""
    graph = unweighted_simple_graph(path)
    record = campion(binary, "leiden", path, *seed_flags(options), family="network")
    communities = communities_of(record)
    yield from quality_checks(graph, record, communities)
    yield "disconnected", disconnected_communities(graph, communities), 0
    try:
        found = nx.community.leiden_communities(graph, metric="modularity", seed=0)
        method = "leiden"
    except NotImplementedError:
        found = nx.community.louvain_communities(graph, seed=0)
        method = "louvain"
    reference = nx.community.modularity(graph, found)
    yield f"networkx {method}", reference, reference


def seed_flags(options: dict[str, Any]) -> list[str]:
    """Returns the `--seed` flag of a manifest entry's `seed` option, if it has one."""
    return ["--seed", str(options["seed"])] if "seed" in options else []


def communities_of(record: dict[str, Any]) -> list[set[int]]:
    """Returns the communities of a Louvain or Leiden run record, as sets of nodes counted
    from one."""
    communities: dict[int, set[int]] = {}
    for node, label in enumerate(certificate(record)["labels"], 1):
        communities.setdefault(label, set()).add(node)
    return list(communities.values())


def quality_checks(graph: Any, record: dict[str, Any], communities: list[set[int]]) -> Iterator[tuple[str, Any, Any]]:
    """Yields the recorded scale against 4m², and the modularity, the recorded cost over
    that scale, against NetworkX's modularity of the same communities. A graph without
    edges has scale 0 and modularity 0."""
    scale = certificate(record)["scale"]
    edges = graph.number_of_edges()
    yield "scale", scale, 4 * edges * edges
    modularity = Fraction(cost(record), scale) if scale else Fraction(0)
    yield "modularity", float(modularity), nx.community.modularity(graph, communities)


def disconnected_communities(graph: Any, communities: list[set[int]]) -> int:
    """Returns how many of the communities induce a subgraph that is not connected."""
    return sum(not nx.is_connected(graph.subgraph(community)) for community in communities)


@dataclass(frozen=True)
class Arc:
    """An arc of a `p min` file with its lower bound removed: the capacity is what remains
    above the bound, or INFINITY."""

    tail: int
    head: int
    lower: int
    capacity: int
    cost: int


@dataclass(frozen=True)
class FlowNetwork:
    """A `p min` network without lower bounds: the supply of node v, numbered from one, at
    index v - 1, a capacity of INFINITY for no limit, and the cost that the removed lower
    bounds fix."""

    supplies: list[int]
    arcs: list[Arc]
    fixed_cost: int


@cache
def flow_network(path: Path) -> FlowNetwork:
    """Reads a `p min` file with Iris and moves each arc's lower bound into the supplies,
    since neither reference library takes lower bounds: the bound leaves the tail, reaches
    the head and shrinks the capacity, and its cost is fixed."""
    data = iris.Spec.load(MIN_COST_SPEC).read(read_text(path).encode(), origin=str(path))
    # The spec declares node_count an integer.
    supplies = [0] * cast(int, data["node_count"])
    for node, supply in zip(data.ints("node"), data.ints("supply"), strict=True):
        # Node 0 marks an arc's row.
        if node:
            supplies[node - 1] = supply
    arcs: list[Arc] = []
    fixed_cost = 0
    rows = zip(*(data.ints(name) for name in ("tail", "head", "lower", "capacity", "cost")), strict=True)
    for tail, head, lower, capacity, unit_cost in rows:
        # Tail 0 marks a node's row.
        if not tail:
            continue
        supplies[tail - 1] -= lower
        supplies[head - 1] += lower
        fixed_cost += lower * unit_cost
        arcs.append(Arc(tail, head, lower, capacity if capacity == INFINITY else capacity - lower, unit_cost))
    return FlowNetwork(supplies, arcs, fixed_cost)


@cache
def networkx_min_cost(path: Path) -> int | None:
    """Returns the least total cost by NetworkX's network simplex, or None when no flow
    meets the supplies. NetworkX takes demands, the negatives of supplies, and reads an
    arc without a capacity as infinite."""
    network = flow_network(path)
    graph = nx.MultiDiGraph()
    graph.add_nodes_from((node, {"demand": -supply}) for node, supply in enumerate(network.supplies, 1))
    for arc in network.arcs:
        limit = {} if arc.capacity == INFINITY else {"capacity": arc.capacity}
        graph.add_edge(arc.tail, arc.head, weight=arc.cost, **limit)
    try:
        flow_cost, _ = nx.network_simplex(graph)
    except nx.NetworkXUnfeasible:
        return None
    return network.fixed_cost + flow_cost


@cache
def ortools_min_cost(path: Path) -> int | None:
    """Returns the least total cost by OR-tools' `SimpleMinCostFlow`, or None when no flow
    meets the supplies."""
    network = flow_network(path)
    solver = ortools_solver(network)
    status = solver.solve()
    if status == solver.INFEASIBLE:
        return None
    if status != solver.OPTIMAL:
        raise RuntimeError(f"OR-tools min-cost flow on {path} ended with status {status}")
    return network.fixed_cost + solver.optimal_cost()


def ortools_solver(network: FlowNetwork) -> min_cost_flow.SimpleMinCostFlow:
    """Returns OR-tools' `SimpleMinCostFlow` holding `network`, ready to solve. OR-tools takes
    supplies and numbers nodes from zero. Its optimal cost leaves out the network's fixed
    cost."""
    solver = min_cost_flow.SimpleMinCostFlow()
    solver.add_arcs_with_capacity_and_unit_cost(
        np.array([arc.tail - 1 for arc in network.arcs], dtype=np.int32),
        np.array([arc.head - 1 for arc in network.arcs], dtype=np.int32),
        np.array([arc.capacity for arc in network.arcs], dtype=np.int64),
        np.array([arc.cost for arc in network.arcs], dtype=np.int64),
    )
    solver.set_nodes_supplies(
        np.arange(len(network.supplies), dtype=np.int32), np.array(network.supplies, dtype=np.int64)
    )
    return solver


@cache
def networkx_feasible(path: Path) -> bool:
    """Returns whether a flow meets the bounds and supplies of a `p min` file, by whether
    NetworkX's network simplex finds one at zero cost once the lower bounds are in the
    supplies."""
    network = flow_network(path)
    graph = nx.MultiDiGraph()
    graph.add_nodes_from((node, {"demand": -supply}) for node, supply in enumerate(network.supplies, 1))
    for arc in network.arcs:
        limit = {} if arc.capacity == INFINITY else {"capacity": arc.capacity}
        graph.add_edge(arc.tail, arc.head, weight=0, **limit)
    try:
        nx.network_simplex(graph)
    except nx.NetworkXUnfeasible:
        return False
    return True


def circulation_violations(flows: list[int], path: Path) -> int:
    """Returns the number of arcs whose flow is out of bounds plus the number of nodes whose
    outflow minus inflow is not their supply, under one flow per arc of a `p min` file."""
    network = flow_network(path)
    # With the lower bounds in the supplies, what each arc carries above its bound must
    # leave each node's shifted supply at zero.
    balances = list(network.supplies)
    out_of_bounds = 0
    for arc, flow in zip(network.arcs, flows, strict=True):
        extra = flow - arc.lower
        if extra < 0 or (arc.capacity != INFINITY and extra > arc.capacity):
            out_of_bounds += 1
        balances[arc.tail - 1] -= extra
        balances[arc.head - 1] += extra
    return out_of_bounds + sum(balance != 0 for balance in balances)


class TimedArc(NamedTuple):
    """An arc of a `p sp` or `p ratio` file, its ends numbered from one."""

    tail: int
    head: int
    weight: int
    time: int


@cache
def timed_arcs(path: Path) -> tuple[int, list[TimedArc]]:
    """Reads a `p sp` or `p ratio` file with Iris and returns the node count and the arcs
    in file order, so that an edge id of a run record indexes the list. A `p sp` arc takes
    time 1."""
    text = read_text(path)
    spec = RATIO_SPEC if problem_of(text) == "ratio" else SHORTEST_PATH_SPEC
    data = iris.Spec.load(spec).read(text.encode(), origin=str(path))
    tails, heads, weights = (data.ints(name) for name in ("tail", "head", "weight"))
    times = data.ints("time") if spec == RATIO_SPEC else [1] * len(tails)
    arcs = [TimedArc(*arc) for arc in zip(tails, heads, weights, times, strict=True)]
    # The spec declares node_count an integer.
    return cast(int, data["node_count"]), arcs


def lightest_digraph(nodes: int, arcs: Iterable[Edge]) -> Any:
    """Returns a NetworkX digraph of the (tail, head, weight) arcs, nodes numbered from one,
    that keeps the lightest of parallel arcs and every self-loop."""
    graph = nx.DiGraph()
    graph.add_nodes_from(range(1, nodes + 1))
    for u, v, w in arcs:
        if not graph.has_edge(u, v) or w < graph[u][v]["weight"]:
            graph.add_edge(u, v, weight=w)
    return graph


@cache
def path_digraph(path: Path, negated: bool = False) -> Any:
    """Returns the file's digraph of lightest arcs, with every weight negated if `negated`."""
    nodes, arcs = timed_arcs(path)
    sign = -1 if negated else 1
    return lightest_digraph(nodes, ((u, v, sign * w) for u, v, w, _ in arcs))


@cache
def distances(path: Path, search: Callable[..., dict[int, int]], longest: bool = False) -> list[Distance]:
    """Returns each node's distance from node 1 by the NetworkX single-source `search`, or
    its longest length, which is the negated distance under negated weights."""
    graph = path_digraph(path, negated=longest)
    lengths = search(graph, 1)
    sign = -1 if longest else 1
    return [sign * lengths[node] if node in lengths else "inf" for node in sorted(graph)]


@cache
def all_pairs_distances(path: Path, method: str) -> list[Distance]:
    """Returns the row-major matrix of distances by SciPy's `shortest_path` with `method`,
    `FW` or `J`. The dense input marks no arc with inf, so that a zero weight stays an arc.
    The weights and distances are integers well within a double's exact range."""
    nodes, arcs = timed_arcs(path)
    dense = np.full((nodes, nodes), np.inf)
    tails = np.array([arc.tail - 1 for arc in arcs], dtype=int)
    heads = np.array([arc.head - 1 for arc in arcs], dtype=int)
    np.minimum.at(dense, (tails, heads), np.array([arc.weight for arc in arcs], dtype=float))
    matrix = shortest_path(csgraph_from_dense(dense, null_value=np.inf), method=method)
    return [int(d) if math.isfinite(d) else "inf" for d in matrix.ravel()]


@cache
def corner_distance(path: Path) -> int | None:
    """Returns the distance from node 1 to the last node by NetworkX's Dijkstra, or None
    when there is no path."""
    graph = path_digraph(path)
    try:
        return nx.dijkstra_path_length(graph, 1, graph.number_of_nodes())
    except nx.NetworkXNoPath:
        return None


@cache
def simple_path_lengths(path: Path, k: int) -> int | None:
    """Returns the sum of the lengths of the k shortest simple paths from node 1 to the last
    node by NetworkX's `shortest_simple_paths`, or of all of them if fewer, or None when
    there is none. NetworkX's paths are node sequences, so it raises on parallel arcs, whose
    paths Campion tells apart by their edge ids."""
    graph = path_digraph(path)
    if graph.number_of_edges() != len(timed_arcs(path)[1]):
        raise ValueError(f"{path} has parallel arcs, which NetworkX's simple paths merge")
    paths = nx.shortest_simple_paths(graph, 1, graph.number_of_nodes(), weight="weight")
    try:
        return sum(nx.path_weight(graph, nodes, "weight") for nodes in islice(paths, k))
    except nx.NetworkXNoPath:
        return None


def cycle_checks(record: dict[str, Any], path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields what the file and NetworkX confirm of a minimum mean or ratio cycle record:
    the edge ids form a closed walk, its ratio rounded is the cost, and no cycle has a lower
    ratio. An infeasible record must be of a digraph without cycles."""
    nodes, arcs = timed_arcs(path)
    if not record["solution"]:
        yield "acyclic", True, nx.is_directed_acyclic_graph(path_digraph(path))
        return
    cycle = [arcs[edge] for edge in record["solution"]["certificate"]]
    closed = all(arc.head == next_arc.tail for arc, next_arc in zip(cycle, cycle[1:] + cycle[:1], strict=True))
    yield "closed", closed, True
    ratio = Fraction(sum(arc.weight for arc in cycle), sum(arc.time for arc in cycle))
    # Fraction rounds half to even, as the run record does.
    yield "rounded ratio", cost(record), round(ratio * 10**6)
    p, q = ratio.numerator, ratio.denominator
    shifted = lightest_digraph(nodes, ((u, v, q * w - p * t) for u, v, w, t in arcs))
    yield "no lower ratio", nx.negative_edge_cycle(shifted), False


def degree_statistics(path: Path) -> dict[str, Any]:
    """Returns NetworkX's degrees, histogram, assortativity, clustering and transitivity
    of the simple graph, with the extremes and exact mean of the degrees. The
    assortativity is NaN where it is undefined, as on a regular graph, and the average
    clustering is None for a graph with no nodes, on which NetworkX raises."""
    graph = unweighted_simple_graph(path)
    degrees = [graph.degree(v) for v in sorted(graph)]
    with warnings.catch_warnings(), np.errstate(divide="ignore", invalid="ignore"):
        # NetworkX warns as it divides by zero on a regular graph.
        warnings.simplefilter("ignore", RuntimeWarning)
        assortativity = float(nx.degree_assortativity_coefficient(graph))
    clustering = nx.clustering(graph)
    return {
        "degrees": degrees,
        "histogram": nx.degree_histogram(graph),
        "minimum": min(degrees, default=None),
        "maximum": max(degrees, default=None),
        "mean": Fraction(sum(degrees), len(degrees)) if degrees else None,
        "assortativity": assortativity,
        "clustering": [float(clustering[v]) for v in sorted(graph)],
        "average clustering": float(nx.average_clustering(graph)) if degrees else None,
        "transitivity": float(nx.transitivity(graph)),
    }


def exact(ratio: dict[str, int] | None) -> Fraction | None:
    return Fraction(ratio["numerator"], ratio["denominator"]) if ratio else None


def statistics_checks(binary: str, path: Path) -> Iterator[tuple[str, Any, Any]]:
    """Yields (what, Campion's value, NetworkX's value) for one `p edge` instance. An
    undefined assortativity is NaN on both sides."""
    ours = campion(binary, "statistics", path)
    theirs = degree_statistics(path)
    for what in ("degrees", "histogram", "minimum", "maximum"):
        yield what, ours[what], theirs[what]
    yield "mean", exact(ours["mean"]), theirs["mean"]
    assortativity = exact(ours["assortativity"])
    yield "assortativity", math.nan if assortativity is None else float(assortativity), theirs["assortativity"]
    yield "clustering", [float(exact(ratio)) for ratio in ours["clustering"]], theirs["clustering"]
    if theirs["average clustering"] is not None:
        yield "average clustering", ours["average_clustering"], theirs["average clustering"]
    yield "transitivity", float(exact(ours["transitivity"])), theirs["transitivity"]


def agree(ours: Any, theirs: Any) -> bool:
    """Compares exactly, except that floats agree within a relative 1e-9, or both NaN,
    and lists agree element by element."""
    if isinstance(theirs, list) and isinstance(ours, list):
        return len(ours) == len(theirs) and all(agree(a, b) for a, b in zip(ours, theirs, strict=True))
    if isinstance(theirs, float):
        both_undefined = math.isnan(ours) and math.isnan(theirs)
        return both_undefined or math.isclose(ours, theirs, rel_tol=1e-9, abs_tol=1e-12)
    return ours == theirs


def campion(binary: str, command: str, path: Path, *flags: str, family: str = "graph") -> dict[str, Any]:
    """Runs a command of `family`, `graph`, `network`, `path-search` or `flow`, with `--json`
    and returns what it
    prints: a run record, which is infeasible on exit code 3 and an unbounded flow network on
    exit code 5, with the evidence kind `unbounded_cycle` and no solution, or the values of
    `statistics`."""
    result = subprocess.run(
        [binary, family, command, str(path), "--json", *flags], check=False, capture_output=True, text=True
    )
    if result.returncode not in (0, 3, 5):
        raise RuntimeError(f"campion {family} {command} {path} failed: {result.stderr.strip()}")
    return json.loads(result.stdout)


def cost(record: dict[str, Any]) -> Any:
    return record["solution"]["cost"] if record["solution"] else None


def certificate(record: dict[str, Any]) -> Any:
    return record["solution"]["certificate"] if record["solution"] else None


def checks(binary: str, solver: str, path: Path, options: dict[str, Any]) -> Iterator[tuple[str, Any, Any]]:
    """Yields (what, Campion's value, the oracle's value) for one instance, run with the
    manifest entry's `options`."""
    match solver:
        case "graph.kruskal" | "graph.filter_kruskal" | "graph.prim":
            algorithm = solver.removeprefix("graph.").replace("_", "-")
            yield (
                algorithm,
                cost(campion(binary, "spanning-forest", path, "--algorithm", algorithm)),
                spanning_forest(path),
            )
        case "graph.hopcroft_karp":
            yield "bipartite matching", cost(campion(binary, "bipartite-matching", path)), bipartite_matching(path)
        case "graph.edmonds":
            yield "matching", cost(campion(binary, "matching", path)), cardinality_matching(path)
        case "graph.weighted_blossom":
            heaviest, largest, perfect = weighted_matchings(path)
            yield "weighted", cost(campion(binary, "matching", path, "--weighted")), heaviest
            yield "max cardinality", cost(campion(binary, "matching", path, "--weighted", "--max-cardinality")), largest
            yield "perfect", cost(campion(binary, "matching", path, "--weighted", "--perfect")), perfect
        case "graph.assignment":
            yield "assignment", cost(campion(binary, "assignment", path)), assignment(path)
        case "graph.bottleneck_assignment":
            record = campion(binary, "bottleneck-assignment", path)
            yield "bottleneck assignment", cost(record), bottleneck_assignment(path)
        case "graph.k_best_assignment":
            record = campion(binary, "k-best-assignment", path)
            listed = listed_costs(record, path)
            yield "first of the k best assignments", listed[0], assignment(path)
            enumerated = enumerated_assignment_costs(path)
            if enumerated is not None:
                k = int(record["solver"]["configuration"]["k"])
                yield "k best assignments", listed, enumerated[:k]
        case "graph.dinic":
            yield "max flow", cost(campion(binary, "max-flow", path)), max_flow(path)
        case "graph.push_relabel":
            for what, flags in (("highest label", []), ("fifo", ["--fifo"])):
                record = campion(binary, "max-flow", path, "--algorithm", "push-relabel", *flags)
                yield what, cost(record), max_flow(path)
        case "graph.stoer_wagner":
            yield "global cut", cost(campion(binary, "global-min-cut", path)), global_min_cut(path)
        case "graph.hao_orlin":
            record = campion(binary, "global-min-cut", path, "--algorithm", "hao-orlin")
            yield "directed global cut", cost(record), directed_global_min_cut(path)
        case "graph.cut_tree":
            yield "cut tree", cost(campion(binary, "cut-tree", path)), cut_tree(path)
        case "graph.scc":
            record = campion(binary, "scc", path)
            count, partition = components(path)
            yield "components", cost(record), count
            yield "partition", canonical(record["solution"]["certificate"]), partition
        case "graph.degeneracy":
            record = campion(binary, "degeneracy", path)
            expected = core_numbers(path)
            yield "degeneracy", cost(record), max(expected, default=0)
            yield "core numbers", record["solution"]["certificate"][: len(expected)], expected
        case "graph.dsatur":
            graph = simple_graph(path, max)
            for algorithm in ("dsatur", "largest-first", "smallest-last", "rlf"):
                record = campion(binary, "colouring", path, "--algorithm", algorithm)
                for what, ours, theirs in colouring_checks(record, graph):
                    yield f"{algorithm} {what}", ours, theirs
        case "graph.triangles":
            record = campion(binary, "triangles", path)
            expected = triangles(path)
            yield "triangles", cost(record), sum(expected) // 3
            yield "node triangles", record["solution"]["certificate"], expected
        case "graph.k_truss":
            record = campion(binary, "k-truss", path)
            largest = cost(record)
            ours = our_truss_sizes(path, record["solution"]["certificate"], largest)
            yield "k-truss sizes", ours, truss_sizes(path, largest)
        case "graph.maximal_cliques":
            record = campion(binary, "maximal-cliques", path)
            expected = maximal_clique_sizes(path)
            yield "maximal cliques", cost(record), sum(expected)
            yield "maximal cliques by size", record["solution"]["certificate"], expected
        case "graph.edge_colouring":
            yield from edge_colouring_checks(campion(binary, "edge-colouring", path), path)
        case "graph.chordal":
            record = campion(binary, "chordal", path)
            is_chordal, clique_number = chordal(path)
            yield "chordal", record["status"] == "optimal", is_chordal
            yield "clique number", cost(record), clique_number
        case "graph.planarity":
            record = campion(binary, "planarity", path)
            yield "planar", record["solution"] is not None, nx.check_planarity(unweighted_simple_graph(path))[0]
            if record["solution"]:
                yield "faces", cost(record), euler_face_count(path)
                yield "valid embedding", is_planar_embedding(path, certificate(record)), True
        case "graph.min_fill" | "graph.min_degree":
            heuristic = solver.removeprefix("graph.").replace("_", "-")
            record = campion(binary, "tree-decomposition", path, "--algorithm", heuristic)
            yield f"{heuristic} width", cost(record), treewidth_bound(path, heuristic)
        case "graph.arborescence":
            yield "arborescence", cost(campion(binary, "arborescence", path, "--root", "1")), arborescence(path)
        case "graph.dominators":
            record = campion(binary, "dominators", path, "--root", "1")
            expected = immediate_dominators(path)
            yield "dominators", record["solution"]["certificate"][: len(expected)], expected
            yield "depth sum", cost(record), depth_sum(expected)
        case "graph.two_sat":
            record = campion(binary, "two-sat", path)
            clauses = cnf_clauses(path)
            yield "satisfiable", record["solution"] is not None, satisfiable(clauses)
            if record["solution"]:
                yield "broken clauses", broken_clauses(certificate(record), clauses), 0
        case "graph.euler":
            record = campion(binary, "euler", path)
            has_trail, closed, length = euler_trail(path)
            yield "has trail", record["solution"] is not None, has_trail
            if record["solution"]:
                nodes = walked_nodes(path, certificate(record))
                yield "valid trail", nodes is not None, True
                yield "closed", bool(nodes) and nodes[0] == nodes[-1], closed
                yield "edges", cost(record), length
        case "graph.circulation":
            record = campion(binary, "circulation", path)
            yield "feasible", record["solution"] is not None, networkx_feasible(path)
            if record["solution"]:
                yield "violations", circulation_violations(certificate(record), path), 0
        case "network.diameter":
            weighted = options.get("weighted", False)
            flags = ["--weighted"] if weighted else []
            what = "weighted diameter" if weighted else "diameter"
            yield what, cost(campion(binary, "diameter", path, *flags, family="network")), diameter(path, weighted)
        case "network.eccentricity":
            weighted = options.get("weighted", False)
            flags = ["--weighted"] if weighted else []
            what = "weighted eccentricities" if weighted else "eccentricities"
            record = campion(binary, "eccentricity", path, *flags, family="network")
            yield what, certificate(record), eccentricities(path, weighted)
        case "network.closeness":
            yield from closeness_checks(binary, path, options)
        case "network.betweenness":
            yield from betweenness_checks(binary, path, options)
        case "network.pagerank":
            yield from pagerank_checks(binary, path)
        case "network.eigenvector":
            yield from eigenvector_checks(binary, path)
        case "network.katz":
            yield from katz_checks(binary, path)
        case "network.hits":
            yield from hits_checks(binary, path)
        case "network.louvain":
            yield from louvain_checks(binary, path, options)
        case "network.leiden":
            yield from leiden_checks(binary, path, options)
        case "flow.ssp" | "flow.network_simplex":
            for algorithm in ("ssp", "network-simplex"):
                ours = cost(campion(binary, "min-cost", path, "--algorithm", algorithm, family="flow"))
                yield f"{algorithm} networkx", ours, networkx_min_cost(path)
                yield f"{algorithm} or-tools", ours, ortools_min_cost(path)
        case "path-search.dijkstra" | "path-search.bellman_ford":
            algorithm = solver.removeprefix("path-search.").replace("_", "-")
            record = campion(binary, "shortest-paths", path, "--algorithm", algorithm, family="path-search")
            search = (
                nx.single_source_dijkstra_path_length
                if algorithm == "dijkstra"
                else nx.single_source_bellman_ford_path_length
            )
            yield algorithm, certificate(record), distances(path, search)
        case "path-search.dag_paths":
            for mode in ("shortest", "longest"):
                flags = ["--longest"] if mode == "longest" else []
                record = campion(binary, "dag-paths", path, *flags, family="path-search")
                expected = distances(path, nx.single_source_bellman_ford_path_length, longest=mode == "longest")
                yield f"{mode} dag paths", certificate(record), expected
        case "path-search.floyd_warshall" | "path-search.johnson":
            algorithm = solver.removeprefix("path-search.").replace("_", "-")
            record = campion(binary, "all-pairs", path, "--algorithm", algorithm, family="path-search")
            method = "FW" if algorithm == "floyd-warshall" else "J"
            yield algorithm, certificate(record), all_pairs_distances(path, method)
        case "path-search.contraction_hierarchy":
            yield "hierarchy", cost(campion(binary, "hierarchy", path, family="path-search")), corner_distance(path)
        case "path-search.astar" | "path-search.bidirectional":
            algorithm = solver.removeprefix("path-search.")
            record = campion(binary, "point-to-point", path, "--algorithm", algorithm, family="path-search")
            yield algorithm, cost(record), corner_distance(path)
        case "path-search.yen":
            record = campion(binary, "yen", path, family="path-search")
            k = int(record["solver"]["configuration"]["k"])
            yield f"yen k={k}", cost(record), simple_path_lengths(path, k)
        case "path-search.min_mean_cycle" | "path-search.min_ratio_cycle":
            command = solver.removeprefix("path-search.").replace("_", "-")
            yield from cycle_checks(campion(binary, command, path, family="path-search"), path)
        case _:
            raise ValueError(f"no oracle for {solver}")


def summary(value: object) -> str:
    return f"{len(value)} values" if isinstance(value, list) else str(value)


def report(section: str, name: str, results: Iterator[tuple[str, Any, Any]]) -> int:
    """Prints a line per result of one instance and returns the number of mismatches."""
    mismatches = 0
    start = time.perf_counter()
    for what, ours, theirs in results:
        agrees = agree(ours, theirs)
        mismatches += not agrees
        value = summary(ours) if agrees else f"{summary(ours)} != {summary(theirs)}"
        seconds = time.perf_counter() - start
        verdict = "ok" if agrees else "MISMATCH"
        print(f"{verdict:8} {section:33} {name:40} {what:18} {value} ({seconds:.1f}s)", flush=True)
    return mismatches


def main(binary: str, bench: str) -> int:
    mismatches = 0
    benchmarks = Path("benchmarks")
    families = ("graph", "network", "path-search")
    family_manifests = sorted(path for family in families for path in benchmarks.glob(f"{family}-*.toml"))
    compared = [path for path in family_manifests if path not in UNCOMPARED_MANIFESTS]
    manifests = [*compared, *FLOW_MANIFESTS]
    edge_instances: dict[Path, str] = {}
    for manifest in manifests:
        spec = tomllib.loads(manifest.read_text())
        if not spec.get("instance"):
            raise SystemExit(f"{manifest} names no instances to compare")
        paths = [CACHE / f"{entry['sha256']}-{entry['name']}" for entry in spec["instance"]]
        if not all(path.exists() for path in paths):
            # campion-bench materialises instances only as it runs them.
            subprocess.run([bench, str(manifest)], check=True, stdout=subprocess.DEVNULL)
        for entry, path in zip(spec["instance"], paths, strict=True):
            results = checks(binary, spec["solver"], path, entry.get("options", {}))
            mismatches += report(manifest.stem, entry["name"], results)
            if problem_of(read_text(path)) == "edge":
                edge_instances.setdefault(path, entry["name"])
    for path, name in edge_instances.items():
        mismatches += report("graph-statistics", name, statistics_checks(binary, path))
    for section, name, results in clustering_crosscheck.comparisons(binary):
        mismatches += report(section, name, results)
    print(f"{mismatches} mismatches")
    return 1 if mismatches else 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
