+++
schema_version = 1
id = "flow-005"
key = "network-simplex"
area = "flow"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["flow-003"]
+++
# Add network simplex

## Outcome

Min-cost flow by primal network simplex with Block Search pivoting gives the same optima and certificates as SSP. It is reached as `campion flow min-cost --algorithm network-simplex`, with a manifest and a documentation page.

## Context

Read the brief's "Network simplex" decision and LEMON's `network_simplex.h` for the Block Search rule and its default block size; check LEMON's licence against the graph brief's "Licences" before porting code. Network simplex is `i64` only. The spanning-tree potentials certify optimality. An infeasible network must still give the Hoffman cut, and an unbounded one a feasible base flow with a negative cycle of infinite-capacity arcs, both accepted by the checker from `network`. Király and Kovács (brief "Sources") found network simplex fastest on small and dense networks, so the manifest should include dense NETGEN-like instances. SSP is the cross-check, as the brief's "Testing" says. Unboundedness follows the brief's contract: the library returns a distinct Unbounded outcome with its certificate; the runner adapter and the `campion flow` command report it as an error ("unbounded"), with the same non-zero exit and JSON error shape as invalid input; `campion_core::Status` is not extended; and manifests hold no unbounded instances.

## Done when

- [x] Network simplex agrees with the oracle on outcome and optimal cost over small generated networks, and every result passes the checker.
- [x] It agrees with SSP on optimal cost over generated networks too large for the oracle, including NETGEN-like ones.
- [x] Degenerate networks, with many equal costs and zero supplies, solve without cycling, shown by a test on generated instances.
- [x] A property test shows that permuting the arcs leaves the optimal cost unchanged, and input that could overflow gives an error.
- [x] `campion flow min-cost --algorithm network-simplex` works on a `p min` file and reports an unbounded network as the contract says, and `benchmarks/flow-network-simplex.toml` and `docs/algorithms/flow-network-simplex.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/flow-network-simplex.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-flow`.

## Result

Network simplex min-cost flow solver ported from LEMON (Block Search pivots, strongly feasible trees), exposed via campion flow min-cost --algorithm network-simplex, runner adapter, bench dispatch, manifest and docs

Validation:

- just rust passes (fmt, clippy -D warnings, all tests, rustdoc)
- just bench benchmarks/flow-network-simplex.toml: all three instances optimal at known optima
- git diff --check clean
