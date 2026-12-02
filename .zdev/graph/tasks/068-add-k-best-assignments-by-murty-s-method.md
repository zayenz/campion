+++
schema_version = 1
id = "graph-068"
key = "k-best-assignment"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-065"]
+++
# Add k-best assignments by Murty's method

## Outcome

`campion graph k-best-assignment` returns the k cheapest distinct assignments in order of cost, by Murty's partitioning with Miller-Stone-Cox dual inheritance.

## Context

A5 in the [roadmap note](../../_notes/roadmap-2026-11.md), section 2, in `campion_graph::assignment`. Each subproblem forces some pairs and forbids one. On sparse input, forcing and forbidding concern edges, and two assignments are distinct when their edge-id sets differ, so parallel edges give distinct assignments. Miller-Stone-Cox (IEEE TAES 33(3), 1997) re-solves a child from its parent's potentials, which the workspace from `assignment-workspace` provides, and forced-pair costs from `forced-pair-costs` bound children cheaply; the whole is O(kN^3). The roadmap's partition certificate is design inference, so the page states what the checker proves. `--k` sets k, with a default stated on the page so manifests need no solver parameters; fewer than k assignments is not an error. Record the sum of the k costs, checked for overflow, as a summary under "Recorded cost"; the results line holds every assignment. Reads `p asn`. Solver id `graph.k_best_assignment`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: compare the first cost with SciPy's `min_weight_full_bipartite_matching`; the later ones rest on the brute-force oracle. fastmurty is not a dependency.

## Done when

- [x] A checker confirms that the returned assignments are complete, distinct and in non-decreasing order of correctly summed cost, and refuses deliberately wrong lists.
- [x] On small generated instances the k costs equal the k smallest found by brute-force enumeration, ties included.
- [x] Asking for more assignments than exist returns all of them.
- [x] A property test shows that permuting the input edges leaves the list of costs unchanged.
- [x] `campion graph k-best-assignment` works on a `p asn` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.
- [x] A sparse instance with unequal-cost parallel edges lists the assignments that differ only in the chosen parallel edge separately.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-k-best-assignment.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add k-best assignment enumeration by Murty's partition search, with a k-best checker, brute-force oracle, Murty runner adapter, campion graph k-best-assignment command, benchmark manifest, crosscheck case and docs

Validation:

- just rust: fmt, clippy, workspace tests, clustering-experimental clippy and tests, and rustdoc passed
- just bench on benchmarks/graph-k-best-assignment.toml: all four instances optimal, no contradictions
- just crosscheck: 0 mismatches; four k-best instances agree with SciPy
- Independent verification against snapshot W3b696b64bb6e46da passed with no findings
