+++
schema_version = 1
id = "clustering-012"
key = "dissimilarity"
area = "clustering"
status = "open"
complexity = "advanced"
afk = true
blocked_by = ["clustering-003"]
+++
# Add dissimilarity matrices and OR-Library p-median input

## Outcome

`Dissimilarity<C>` matrices are built from points or read from OR-Library p-median files, record whether they are known metrics, and are generated for tests.

## Context

Read "Two models", "k-center" (the metric flag), "Formats" and "Parallelism" in the [brief](../brief.md). The matrix stores its upper triangle and is generic over `Cost`, with `i64` primary. Build it from `Points` with Euclidean or squared Euclidean distance. Euclidean construction sets the metric flag only when no integer rounding is applied; squared Euclidean and caller-rounded integer matrices are unqualified unless the caller explicitly declares them metric. Construction is serial; this task no longer waits for the `parallel` feature of `clustering-007` (changed 2026-11-14). A caller-supplied matrix is not a metric unless the caller declares it. OR-Library pmed files (http://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html) list n, the edge count and p, then edges; a repeated edge takes its last weight. Read them through an Iris spec, then compute all-pairs distances with `campion-path-search`'s Floyd-Warshall, which makes `campion-clustering` depend on it; the result is a metric. Random integer matrix generators go behind `generators`. Solvers on matrices arrive in later tasks; the runner gains the pmed reader for them.

## Boundaries

- No solver on dissimilarities.

## Done when

- [ ] A matrix built from points agrees entry by entry with distances computed directly; if the `parallel` feature exists when this task lands, construction also runs on its kernel and a test compares serial and parallel construction bit for bit.
- [ ] The builder rejects an asymmetric input, a non-zero diagonal and a negative entry with typed errors; the metric flag is set exactly for unrounded Euclidean, shortest-path and caller-declared matrices, and the points [0], [1.4], [2.8] rounded to integer distances 1, 1, 3 are not flagged.
- [ ] The pmed reader reads a committed small fixture with a repeated undirected edge, keeps the last weight, and gives the expected distance matrix and p.
- [ ] Generated matrices are deterministic for a seed.

## Validation

- Run `just rust`.
