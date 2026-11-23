+++
schema_version = 1
id = "graph-057"
key = "circulation"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-001"]
+++
# Find feasible circulations and b-flows with lower bounds

## Outcome

`campion graph circulation` finds a flow that meets arc lower and upper bounds and node supplies, or a Hoffman barrier set proving that none exists.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Reduce to one maximum flow on the Dinic workspace (`crates/campion-graph/src/flow/dinic.rs`), as LEMON's `Circulation` does: shift lower bounds into supplies, join a super source and sink, and read the barrier from the minimum cut when the flow falls short. The barrier is a node set whose required inflow exceeds the capacity of the arcs entering it net of the lower bounds of the arcs leaving it. The flow area keeps cost-free feasibility here and may reuse it for its feasibility phase (`.zdev/flow/brief.md`, Boundaries). Input is DIMACS `p min` with costs ignored, read by the `p min` reader that flow task `network` (flow-001) adds to `crates/campion-graph/formats/`; that task is a blocker. Supplies must sum to zero, infinite upper bounds are allowed, and totals are checked on entry ("Overflow" and "Infinity" in the brief). Recorded cost is 0 for a feasible instance, because different feasible flows have different totals; the flow itself is the certificate in the library result. An infeasible instance is `Infeasible` with the barrier as the library witness, so manifest instances are feasible. Solver id `graph.circulation`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: flows are not unique, so check feasibility only, with NetworkX's `network_simplex` at zero cost after shifting lower bounds into demands.

## Done when

- [x] An independent checker confirms a flow (bounds respected, conservation with supplies) and a barrier set (requirement above its cut capacity), and refuses deliberately wrong ones.
- [x] Feasibility agrees with a brute-force oracle over integer flows on tiny generated networks.
- [x] It reads `p min` files through the shared campion-graph reader from flow-001, and supplies that do not sum to zero give an error.
- [x] A property test shows that permuting the input edges leaves feasibility unchanged.
- [x] `campion graph circulation` works on a `p min` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-circulation.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add a feasible-circulation solver with lower bounds and supplies: it reduces to one Dinitz max flow, returns flows or a Hoffman barrier, and has an independent checker, a brute-force oracle, a runner adapter, a CLI command, a bench manifest, docs, a crosscheck case and an experimental registry entry.

Validation:

- just rust passed (fmt, clippy, workspace tests, experimental-feature clippy and tests, rustdoc -D warnings)
- just bench benchmarks/graph-circulation.toml matched every known optimum
- just crosscheck reported 0 mismatches, all six graph-circulation checks ok
- git diff --check clean
