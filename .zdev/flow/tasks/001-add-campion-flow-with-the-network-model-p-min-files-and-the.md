+++
schema_version = 1
id = "flow-001"
key = "network"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-flow with the network model, p min files and the checker

## Outcome

A new family crate, `campion-flow`, builds a `Network` with supplies, lower bounds, capacities and costs, reads and writes DIMACS `p min` files, and checks each of the three certificates without trusting a solver.

## Context

This is the crate's first task. Read the [brief](../brief.md), especially "Terms and settled decisions", and "Settled decisions" in the `graph` [brief](../../graph/brief.md). ADR 0014 (amended 2026-11-11) gives the reason for the crate, and "Family crates" in `docs/architecture.md` its contents and features. Read the min-cost flow section of [flows-and-cuts.md](../../graph/background/flows-and-cuts.md). Model the crate's `Cargo.toml` and its use of `campion-graph` on `crates/campion-path-search`. The `p min` reader and writer go in `campion-graph` beside the other DIMACS formats (an Iris spec in `crates/campion-graph/formats/`, modelled on `max.iris` and `src/formats/max.rs`, with read errors carrying line numbers and a hand-written writer), returning plain arcs with lower bound, capacity and cost plus node supplies. Graph task `circulation` reads the same files with costs ignored and reuses this reader, so it must not depend on `campion-flow`; `campion-flow` builds its `Network` from the reader's output. A `p min` file has `n ID SUPPLY` and `a FROM TO LOW CAP COST` lines and no symbol for an infinite capacity. `Cost`'s infinity on `i64` is `i64::MAX`, so decide how a file spells an infinite capacity and document it in the module.

The certificates and numerics are settled in the brief:

- Unboundedness is a feasible base flow plus a negative cycle of infinite-capacity arcs, and the checker checks both. A negative infinite cycle alone proves nothing when the supplies cannot be met.
- Infeasibility is a node set S with −Σ supply(S) > Σ upper(arcs entering S) − Σ lower(arcs leaving S), with supplies positive and demands negative, and no infinite-capacity arc entering S. A network with zero supplies can be infeasible through its lower bounds alone.
- Costs are generic over `Cost`, and `f64` applies to costs only; capacities, lower bounds and supplies are `i64`. The total cost sums products flow × cost: for integer costs each product is checked in `i128` and narrowed to the cost type; for `f64` costs products and sums are computed in a fixed order and a non-finite result is an error. Document the range contract, including the shift that removes lower bounds, and qualify `f64` certificates as the `campion-graph` and `campion-path-search` documentation does.

The checker matters most here: later solvers are trusted only through it, so test it against wrong certificates built by hand. Solvers, the oracle, generators, the command and the facade come in later tasks.

## Boundaries

- Capacities, lower bounds and supplies are `i64`; only costs are generic, and network simplex will be `i64` only.

## Done when

- [x] A tiny `p min` fixture reads to the expected network, and writing then reading a network with lower bounds, an infinite capacity and negative costs gives the same network.
- [x] A wrong arc count, a node id out of range and a malformed `n` or `a` line each give a read error with its line number.
- [x] The builder rejects supplies that do not sum to zero, a lower bound above its capacity, and input outside the documented range contract, each as its own error.
- [x] The checker recomputes the flow cost from the input with checked products, and accepts a hand-built optimal flow with potentials, an infeasibility cut, including one for a zero-supply network that is infeasible only through a lower bound, and an unboundedness certificate.
- [x] The checker rejects a flow that breaks a bound or conservation, potentials that leave a residual arc with negative reduced cost, a cut that fails the inequality above or has an infinite arc entering it, and a cycle that is not closed, not negative or uses a finite-capacity arc.
- [x] The checker rejects an infinite negative cycle offered with a base flow that does not meet the supplies, including on a network whose supplies cannot be met at all.
- [x] `crates/campion-flow/Cargo.toml` has `publish = false` and the family features from `docs/architecture.md`.

## Validation

- Run `just rust`.

## Result

Added the DIMACS p min reader and writer in campion-graph and the campion-flow crate with a validated Network builder (range contracts for amounts and costs) and a certificate checker for feasibility, optimality via potentials, Hoffman infeasibility cuts and unbounded negative infinite-capacity cycles.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, docs -D warnings)
- Independent verification pass against snapshot Wec6ba170f15f08a9: flow tests check.rs 17, network.rs 9, 6 doc-tests, dimacs_formats 34 passed
