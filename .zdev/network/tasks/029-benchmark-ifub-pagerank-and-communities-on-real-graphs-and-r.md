+++
schema_version = 1
id = "network-029"
key = "network-real-graph-benchmarks"
area = "network"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Benchmark iFUB, PageRank and communities on real graphs and record exact modularity

## Outcome

iFUB, PageRank, Louvain and Leiden have benchmark results on SNAP graphs and on harder planted partitions with several seeds, and Louvain and Leiden run records carry their exact i128 quality with its scale.

## Context

The network manifests use generated graphs only (`benchmarks/network-*.toml`: gnm, ring of cliques, series-parallel, well-separated planted partitions). The largest recorded betweenness runs are 307 ms unweighted and 580 ms weighted on gnm-1000 (`docs/algorithms/network-betweenness.md:254-255`). Real-graph structure is what iFUB and community search are designed for.

Do:

- Reuse the SNAP sources already pinned in `benchmarks/graph-triangles-public.toml` (ca-GrQc, ca-HepTh, facebook_combined; fetch-only, never committed). ca-GrQc and ca-HepTh are disconnected and the distance measures require a connected graph, so state which component each manifest uses and how it is extracted.
- For iFUB (`network.diameter`), report the number of searches it needed beside the time.
- Run PageRank on the same graphs.
- For Louvain and Leiden, add less separated planted partitions (the existing `generators::planted_partition` with `between` closer to `within` than in `benchmarks/network-louvain.toml`) and run several fixed seeds. Report the quality on the original graph and whether every community is connected. LFR stays deferred, as the brief says.
- Keep Leiden's documented platform limitation: its refinement draws with f64 `exp`, so a seed repeats on one platform only.

Exact quality: the Louvain and Leiden adapters narrow the exact i128 scaled quality to i64 (`crates/campion-network/src/runner.rs:~881` and `~961`, `finite_cost(found.modularity.scaled, ...)`). Record it as an i128 cost through the runner's existing i128 path, and record the scale (q·4W² for resolution p/q and total weight W) so a reader can recover Q exactly. `campion-bench` today accepts i128 only for PBQP solvers (`crates/campion-bench/src/main.rs:~103-145`); extend that to these two adapters.

Recorded summaries: `iterated_report` (`runner.rs:~1004-1010`) maps a converged PageRank, Katz, eigenvector or HITS run to `Optimal` with the iteration count as cost, so fewer iterations would look like a better solution. The structure area's cross-family task on giving runner summaries an explicit role owns that fix; here, do not rank or compare iteration counts as solution quality. Likewise do not use the rounded maximum betweenness as an exact known optimum in any new manifest or comparison.

Parallel closeness and Brandes stay deferred (see the brief).

## Boundaries

- Do not commit SNAP files.
- Do not add LFR, KADABRA or new graph generators beyond planted-partition parameters.
- Do not change `iterated_report`; that belongs to the structure task on summary roles.
- Keep benchmark runs out of the default check.

## Done when

- [x] Manifests run iFUB and PageRank on the SNAP graphs, naming the component used, and the diameter documentation reports searches and time.
- [x] Louvain and Leiden have results on less separated planted partitions over several fixed seeds, with original-graph quality and community connectivity, on their documentation pages.
- [x] Louvain and Leiden run records carry the exact i128 scaled quality and its scale, `campion-bench` accepts them, and a test round-trips a value beyond i64 through the record reader.
- [x] The runner module docs and the Louvain and Leiden documentation pages describe the recorded i128 value and its scale.

## Validation

- cargo test -p campion-network -p campion-bench -p campion-cli --locked
- just rust

## Result

Louvain and Leiden record their exact i128 cost and scale, iFUB records its search count, and four new manifests cover SNAP graphs and less separated planted partitions, using a new largest_component source.

Validation:

- cargo test -p campion-network -p campion-bench -p campion-cli --locked passed; clippy with -D warnings and cargo doc --workspace passed
- just crosscheck: 1,150 ok lines and 0 mismatches
- Independent verifier: PASS after four documentation and test corrections
