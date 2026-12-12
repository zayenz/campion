# Network analysis

This brief records the plan agreed with the user on 2026-11-11. The roadmap is
in [roadmap.md](../_notes/roadmap-2026-11.md). The earlier verdict that network
analysis is out of scope (`.zdev/graph/background/algorithm-catalogue.md`) no
longer stands. This brief is the authoritative synthesis for the area.

## Objective

Give Campion exact, checkable network analysis.

Observable success:

- From Rust, a caller gets:
  - degree statistics, assortativity, triangle counts, clustering coefficients
    and transitivity;
  - k-truss;
  - eccentricity, diameter, radius, centre and periphery;
  - closeness and harmonic closeness;
  - exact node and edge betweenness;
  - a modularity evaluator, and Leiden communities;
  - PageRank and personalised PageRank, then eigenvector, Katz and HITS.
- Each measure gives deterministic results. Integer measures are exact. Each
  measure is checked against a brute-force or dense oracle on small graphs,
  and against NetworkX on benchmark graphs (Tier 2).
- Measures with a problem of their own are preview algorithms with a command,
  a manifest, a documentation page and Python and C++ bindings.
- Edge-list, Matrix Market and METIS files can be read, so that SNAP, KONECT
  and Network Repository graphs can be used.

## Boundaries and non-goals

- **Placement.**
  - `campion-graph` gets the building blocks: degree statistics, triangles,
    clustering and k-truss.
  - A new family crate, `campion-network`, gets the rest: distances,
    centralities, PageRank, modularity and communities, and network
    generators.
  - Weighted measures need Dijkstra from `campion-path-search`, which
    `campion-graph` cannot use.
- **k-core and the degeneracy order** belong to the `graph` area (stage G9).
  This area uses them.
- **Excluded:** Infomap, layout, embeddings, stochastic block model inference,
  game-theoretic centralities and temporal networks. They are float-heavy with
  no checkable output.
- **Later, not in the first tasks:**
  - approximate betweenness (KADABRA);
  - label propagation;
  - link-prediction indices;
  - Barabási-Albert, Watts-Strogatz and configuration-model generators;
  - LFR (community benchmarks use less separated planted partitions instead);
  - cut clustering;
  - parallel closeness and Brandes (decided 2026-12-12 after the external
    review). Only if all-source time becomes a real problem: parallelise
    independent closeness rows first; for Brandes use a fixed number of logical
    batches independent of the worker count, local scratch and a deterministic
    merge order, and compare memory and results with the serial order, since
    batching alone can change float sums. Serial stays the default until the
    reproducibility contract is explicit.
- **Exact modularity maximisation** is an NP-hard solver and a future family of
  its own ([hard families note](../_notes/hard-families.md)).

## Terms and settled decisions

- **Multigraphs are handled gracefully** (user decision, 2026-11-11). Every
  measure accepts any `Graph` or `Digraph` and never rejects a self-loop or a
  parallel edge. Each measure documents its semantics. By default this is the
  simple-graph view, as in NetworkX:
  - self-loops are ignored;
  - parallel edges count once for triangles, clustering, degree statistics and
    unweighted distances;
  - a weighted distance uses the cheapest parallel edge.

  A reusable deduplicated adjacency view in `campion-graph` provides this
  semantics. Tests cover graphs with loops and parallel edges for every
  measure.
- **Exactness.** Integer results use exact integers, with `i128` for sums.
  Ratios such as local clustering, transitivity, undirected assortativity and
  closeness are returned as exact rationals (numerator, denominator) with an
  f64 convenience. Exceptions, where an exact value would need unbounded
  denominators (decided 2026-11-11):
  - average clustering, harmonic closeness and the betweenness values are
    `f64`, computed in a fixed order from exact parts; betweenness counts
    shortest paths exactly;
  - NMI is `f64`; ARI is exact. Both come from `campion-clustering`
    (user decision, 2026-11-30).

  Directed degree assortativity is excluded: its formula has a square root.
- **Graph semantics** (decided 2026-11-11).
  - Triangles, clustering, transitivity and k-truss on a `Digraph` use the
    underlying undirected simple graph.
  - Closeness on a `Digraph` uses incoming distances with the Wasserman-Faust
    correction for unreachable nodes, as NetworkX does by default. Harmonic
    closeness sums 1/d over reachable nodes.
  - Eccentricity, diameter, radius, centre and periphery need a connected
    graph (strongly connected for a `Digraph`) and return an error otherwise.
    iFUB and Takes-Kosters apply to undirected graphs; directed graphs use an
    exact BFS from every node.
  - Weighted distances, closeness and betweenness accept strictly positive
    finite integer weights only.
  - Modularity, Louvain and Leiden take undirected graphs with non-negative
    integer weights; a graph with zero total weight has modularity 0.
- **Betweenness overflow.** Shortest-path counts σ overflow `u64` on modest
  graphs. On a 35×35 grid, corner to corner, σ is C(68,34) ≈ 2.8e19. Use
  checked `u128` and return an error on overflow. The f64 variant returns an
  error when a value stops being finite.
- **Determinism.** Every iteration runs in node-id order. Start nodes are
  chosen as maximum degree, then lowest id. Randomised steps take a seed from
  the testkit conventions. Float sums run in a fixed order.
- **Checks** (decided 2026-12-12 after the external review). Each check is a
  `check_<certificate>` method on `distance::Instance` or `pagerank::Links`.
  `campion-network` implements no `campion_core::SolutionChecker`, because its
  recorded values are summaries, not objectives of an assignment. Each check's
  documentation states what a pass establishes, split by what can be verified:
  - Diameter and eccentricity are certified: the diameter by its bound log,
    eccentricity by Takes-Kosters bounds from the searched sources plus a
    search from each node they leave uncertified.
  - Closeness and betweenness have no small certificate. Their checks are an
    explicit slower recomputation, and workspaces do not retain predecessor
    DAGs to make them checkable.
- **Float checks.**
  - PageRank is checked by its residual r = ‖x − (αPᵀx + (1−α)v)‖₁, which
    bounds ‖x − x*‖₁ ≤ r/(1−α).
  - The eigen-measures are checked by an independently computed ‖Ax − λx‖,
    the normalisation and the signs. Without the spectral gap the residual
    bounds no error in the scores, and no check claims one.
  - Leiden is checked by post-conditions: every community is connected, no
    single-node move improves modularity, and an independent evaluator
    recomputes the modularity.
- **Modularity is exact for integer weights.** With resolution p/q,
  q·4m²·Q is an integer (W, the total weight, replaces m for weighted graphs).
  Leiden compares gains exactly through it. Louvain and Leiden are heuristics:
  they report `Feasible`, and their manifests hold no `known.optimum`.
- **Formats.** Iris reader specs for the whitespace edge list (SNAP and KONECT
  style, with `#` or `%` comments and id compaction), Matrix Market coordinate
  (`symmetric` stores one triangle; `pattern` has no values) and METIS (each
  edge listed twice, counted once). They live in `crates/campion-graph/formats/`.
  Contributing them to the Iris library is outside this area.
- **Benchmark sources are fetch-only,** because SNAP and Network Repository
  have per-dataset terms. A manifest pins checksums. It records known values
  only where they are checked, by NetworkX or by our own exact computation.
- **Conventions.** The graph brief's "Settled decisions" apply: maturity
  straight to preview, one manifest per solver, the command line, ties, limits
  and licences.
- **Recorded cost.** The run record of a measure records a summary value,
  narrowed to `i64` with a checked conversion; the full result stays in the
  library result:
  - triangle count for triangles;
  - diameter for distances;
  - maximum betweenness, unnormalised, with three decimal digits through the
    runner's `digits` scaling;
  - q·4m²·Q for Louvain and Leiden, which moves to the runner's exact `i128`
    cost with its scale recorded beside it (decided 2026-12-12 after the
    external review, in the real-graph benchmark task);
  - iteration count for PageRank. This is a summary, not a solution quality:
    benchmarks never rank it. The adapters currently report a converged
    iteration as `Optimal` (`runner.rs`, `iterated_report`); the structure
    area's cross-family task on the role of runner summaries owns that fix.

  A rounded summary, such as the maximum betweenness, is not compared as an
  exact known optimum in new manifests.
- **Solver ids** are `network.<measure>` for the `campion-network` measures.
  `campion-graph` building blocks with a problem of their own use
  `graph.<measure>`.

## Bindings

Decided 2026-12-12 after the external review:

- Python and C++ follow network-026, which settles where checks live and the
  settings names. Binding names follow each language and do not wait for
  further Rust spelling changes.
- Each binding ships in two usable passes: distance measures and PageRank,
  then the spectral and community algorithms.
- Graphs cross as the existing shared `Graph` and `Digraph` handles. Exact
  rationals cross as `fractions.Fraction` in Python and numerator and
  denominator pairs in C++. Betweenness path-count overflow stays distinct
  from an unconverged iteration, which exposes residual, iteration count and
  convergence as in Rust.
- `distance::Instance`, `pagerank::Links` and `modularity::Instance` stay
  separate: minimum, multiplicity and summed weight over parallel edges. The
  binding documentation shows one small graph with a parallel edge and a loop
  under each.
- Binding tests cover what crosses the boundary, with a shared-graph example
  and an unconverged result; they do not port the Rust oracle suite.

## Order

Decided 2026-12-12 after the external review:

1. network-026: checks onto models and consistent settings names.
2. network-020 and network-021, the bindings, in the two passes above, beside
   network-027 and the closeness and betweenness recomputation checks.
3. Real-graph benchmarks: SNAP graphs for iFUB, PageRank and communities, less
   separated planted partitions with several seeds for Louvain and Leiden, and
   the exact `i128` modularity in run records.

## Open questions

None.

## Testing

Broader regression coverage, as in the graph brief:

- every measure against a brute-force or dense oracle on small generated graphs,
  including graphs with loops and parallel edges;
- property tests showing that relabelling nodes permutes the result;
- checkers tested against wrong results where a checker exists;
- Tier 2 NetworkX cross-checks through `just crosscheck`;
- counting-allocator tests for reusable workspaces.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Sources

- Ortmann and Brandes 2014: triangle listing by degree orientation,
  https://kops.uni-konstanz.de/entities/publication/cd1f5249-885a-4663-a52a-d6da19923aff/full
- Wang and Cheng: truss decomposition, https://arxiv.org/abs/1205.6693
- Crescenzi et al.: iFUB diameter, https://doi.org/10.1016/j.tcs.2012.09.018
- Takes and Kosters: eccentricity bounding, as in NetworkX `extrema_bounding`
- Brandes 2001: betweenness; rustworkx-core `centrality` for a Rust reference
- Traag, Waltman and van Eck: Leiden, https://arxiv.org/abs/1810.08473
- Gleich: PageRank computation,
  https://www.cs.purdue.edu/homes/dgleich/publications/gleich2004-parallel.pdf
- cpkb on modularity as optimisation:
  `2015-ganji-generalized-modularity-for-community-detection` and
  `2018-ganji-lagrangian-constrained-community-detection`
