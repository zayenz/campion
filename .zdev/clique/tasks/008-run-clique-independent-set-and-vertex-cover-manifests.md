+++
schema_version = 1
id = "clique-008"
key = "manifests"
area = "clique"
status = "done"
complexity = "standard"
afk = true
blocked_by = ["clique-005", "clique-007", "clique-003"]
+++
# Run clique, independent set and vertex cover manifests

## Outcome

`campion-bench` checks known values in the direction of a maximised objective, and fetch-only manifests run `clique.max_clique` on DIMACS clique instances, `clique.min_vertex_cover` on PACE 2019 vertex cover instances and `clique.max_independent_set` on suitable vertex cover inputs, with checksums and cited known optima.

## Context

The brief requires agreement with known optima on DIMACS clique and PACE 2019 vertex cover instances; [algorithm-catalogue.md](../../graph/background/algorithm-catalogue.md) (Hard exact solvers) points to the sets. `crates/campion-bench/src/known.rs` checks a run as minimisation: a cost below an optimum, an `Optimal` cost above a known value, or a lower bound above it is a contradiction. That is right for vertex cover, whose recorded cover size is minimised, and wrong for clique and independent set. Make the check follow the objective's direction, with recorded costs staying positive sizes: for a maximised objective a stopped run below the optimum is fine, a `Feasible` or `Optimal` size above the optimum is a contradiction, an `Optimal` size unequal to a proven optimum is a contradiction, and a proven upper bound below a known value is one too. The independent set manifest reuses vertex cover inputs whose complement fits the kernel's limit, with optimum n − τ for a graph of n vertices and cover number τ. Instances are fetched by URL and checksum into the cache and never committed (`docs/architecture.md`, Benchmarking).

## Boundaries

- Never commit fetched instances; record each source's licence or terms in the manifest.
- The minimising check of existing manifests is unchanged.

## Done when

- [x] `known.rs` takes the objective's direction from the run or the manifest, documents where it comes from, and unit tests cover each maximised case above and show the minimising cases unchanged.
- [x] `benchmarks/clique-max-clique.toml`, `benchmarks/clique-min-vertex-cover.toml` and `benchmarks/clique-max-independent-set.toml` list instances with checksums and known optima cited from their sources, the last giving n − τ for each reused cover instance, and each runs with no contradiction.

## Validation

- Run `just rust`.
- Run `just bench` on the three manifests; a dirty-checkout warning is expected, and the recorded run belongs to promote.

## Result

Add an Objective (Minimise default, Maximise) to campion-bench known-optimum checks, read from an optional manifest objective field, and add fetch-only pinned DIMACS max-clique and PACE vertex-cover/independent-set benchmark manifests with cited or MILP-proven optima.

Validation:

- cargo fmt --check, clippy -D warnings, cargo test --workspace and cargo doc -D warnings (the steps of just rust) pass
- just bench on all three clique manifests exits 0 with no contradictions: max clique 26/26 optimal; vertex cover and independent set 7 optimal, 017 and 019 feasible at the optimal size
