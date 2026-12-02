+++
schema_version = 1
id = "graph-067"
key = "bottleneck-assignment"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add bottleneck assignment

## Outcome

`campion graph bottleneck-assignment` finds an assignment that minimises its largest pair cost, certified by the matching at the threshold and a Hall violator or König cover below it.

## Context

A4 in the [roadmap note](../../_notes/roadmap-2026-11.md), section 2, in `campion_graph::assignment`. Binary-search the sorted distinct finite costs for the threshold, running Hopcroft-Karp on a `View` that shows the pairs at or below it. Warm-start from the previous matching: `MatchingWorkspace::repair` (`crates/campion-graph/src/matching/hopcroft_karp.rs`) restores a maximum matching when a lower threshold hides pairs, and it also augments from a matching found at a lower threshold when a higher one shows more pairs, so reuse `repair` in both directions rather than adding an entry point. Below the optimal threshold no complete assignment exists, proved by a Hall violator or a König cover smaller than the side to cover. Covering follows `graph.assignment`: the smaller side, rectangular input allowed, infinite costs forbidden. Reads `p asn`. Recorded cost is the bottleneck value. Solver id `graph.bottleneck_assignment`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: a threshold search with SciPy's `maximum_bipartite_matching` gives the reference.

## Done when

- [x] An independent checker confirms the assignment's largest cost and that the certificate rules out every smaller threshold, and refuses deliberately wrong ones.
- [x] The bottleneck value agrees with a brute-force oracle on small generated instances, square and rectangular.
- [x] An instance with no complete assignment is infeasible with a Hall violator that `check_violator` accepts.
- [x] A property test shows that permuting the input edges leaves the bottleneck value unchanged.
- [x] `campion graph bottleneck-assignment` works on a `p asn` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-bottleneck-assignment.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add bottleneck assignment by threshold search with repair warm starts, an independent checker returning the largest cost or a Hall violator, a brute-force oracle, the BottleneckThreshold adapter, the campion graph bottleneck-assignment command, a benchmark manifest, an algorithm page, a SciPy crosscheck case and an experimental algorithms.toml entry.

Validation:

- just rust: fmt, workspace clippy and tests, clustering-experimental clippy and tests, and doc build with warnings denied all pass
- just bench benchmarks/graph-bottleneck-assignment.toml: 4 records, no contradictions
- just crosscheck: 0 mismatches; all four bottleneck instances agree with SciPy
- Independent verification of snapshot Wcbf2465e5e7d7164 passed with no findings
