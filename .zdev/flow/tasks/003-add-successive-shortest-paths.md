+++
schema_version = 1
id = "flow-003"
key = "ssp"
area = "flow"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["flow-002"]
+++
# Add successive shortest paths

## Outcome

Min-cost flow by successive shortest paths, with potentials and lower bounds, gives an optimal flow or a certificate through a reusable workspace that can warm-start from earlier potentials. It is reached as `campion flow min-cost`, with a manifest and a documentation page.

## Context

Read the min-cost flow section of [flows-and-cuts.md](../../graph/background/flows-and-cuts.md) and the brief's "Embedding" decision. vallmo's cost-GCC solves many close networks, so the workspace keeps its buffers and accepts the previous potentials as a warm start. Those potentials can be stale after costs, capacities or supplies change, so the solver repairs or discards them and never trusts them. Negative costs are handled by saturating every finite-capacity negative-cost arc up front and adjusting the supplies. Residual negative cycles can still mix infinite-capacity negative arcs with finite reverse or forward arcs (zero supplies, a→b capacity ∞ cost −2, b→a capacity 1 cost +1 has optimum −1), so initialisation then runs Bellman-Ford over the whole residual graph (the brief allows a dependency on `campion-path-search`) and cancels each negative cycle that contains a finite-capacity arc by its bottleneck, until it finds potentials or a negative cycle of infinite-capacity arcs only, which with a feasible base flow is the unboundedness certificate. Use `campion_graph::FourAryHeap` for the Dijkstra phases, as `campion_path_search::dijkstra` does. The brief allows `f64` costs for SSP only, and for costs only; the command, adapter and manifest use `i64`.

Follow the path `path-search-001` set for a crate's first solver: an adapter, a `campion flow` subcommand in `crates/campion-cli`, a match arm in `crates/campion-bench/src/main.rs` and a `Source` variant in its `manifest.rs` for the NETGEN-like generator, `benchmarks/flow-ssp.toml`, `docs/algorithms/flow-ssp.md`, and `campion::flow` in the facade behind a feature that stays out of the defaults until promotion. Apply "Benchmarks", "Recorded cost", "Witnesses" and "Command line" from the graph brief: the recorded cost is the total flow cost, and infeasibility gives infeasible status. Unboundedness follows the brief's contract: the library returns a distinct Unbounded outcome with its certificate; the runner adapter and the `campion flow` command report it as an error ("unbounded"), with the same non-zero exit and JSON error shape as invalid input; `campion_core::Status` is not extended; and manifests hold no unbounded instances. The page says so.

## Done when

- [x] SSP agrees with the oracle on outcome and optimal cost over small generated networks with lower bounds, infinite capacities and negative costs, including infeasible and unbounded ones, and every SSP result passes the checker.
- [x] A network with zero supplies and a finite-capacity negative self-loop or cycle gives an optimum that sends flow round it, the mixed cycle above (a→b ∞ cost −2, b→a capacity 1 cost +1) gives optimum −1, and a network of disconnected components solves each component.
- [x] A property test shows that permuting the arcs leaves the optimal cost unchanged.
- [x] A solve warm-started after a change of costs, capacities or supplies gives the same optimal cost as a cold solve, also from deliberately wrong potentials.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] With `f64` costs equal to integer ones, SSP gives the same optimal cost as with `i64`, and input outside the range contract gives an error.
- [x] `campion flow min-cost` works on a `p min` file, reports an unbounded network as an error with the same exit code and JSON error shape as invalid input, and `benchmarks/flow-ssp.toml` holds feasible, bounded NETGEN-like generated instances, meets the graph brief's rule for manifests and runs through `campion-bench`.
- [x] `docs/algorithms/flow-ssp.md` exists, and `campion::flow` reaches the crate with its feature on.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/flow-ssp.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-flow`.

## Result

Added successive shortest path min-cost flow (campion::flow behind the non-default flow feature) with oracle-checked tests, zero-allocation repeated solves, the campion flow min-cost CLI command, the flow-ssp benchmark manifest and docs/algorithms/flow-ssp.md.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs)
- just bench benchmarks/flow-ssp.toml: all three instances optimal, no contradiction with known optima
- git diff --check clean
- Independent verification passed against snapshot Wef6e5c559530c853
