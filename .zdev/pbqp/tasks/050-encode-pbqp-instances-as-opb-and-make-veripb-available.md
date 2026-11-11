+++
schema_version = 1
id = "pbqp-050"
key = "opb-encoding"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = ["pbqp-049"]
+++
# Encode PBQP instances as OPB and make VeriPB available

## Outcome

A new `campion-proof` crate writes OPB models and VeriPB proof steps, campion-pbqp's `proof` feature encodes an i64 instance in the local-polytope encoding from the caller's original tables, `campion pbqp convert` writes it, and a pinned VeriPB confirms that the encoding accepts exactly the finite-cost assignments at their cost.

## Context

ADR 0010 and `docs/architecture.md` (Proofs and certificates, and the family feature table) make `campion-proof` a foundation crate created when the first family needs it, with families opting in through a `proof` feature, and put proof checking in tier 2 (ADR 0008). D19 in `brief.md` fixes the encoding: a literal per option with exactly-one per node, a literal per finite matrix entry with marginal constraints, no literal for an ∞ pair, and the objective from the caller's original tables. [primal-and-proofs.md](../background/primal-and-proofs.md) Q1(a) gives the constraints and size, and recommends generating the encoding in a module independent of the solver, next to the checker in `crates/campion-pbqp/src/check.rs`, skipping all-zero edges. Its VeriPB section says to write equalities as two `>=` lines. Later proof steps must name literals by original (node, option) and (edge, a, b), and parallel edges keep one literal set per edge id or are aggregated with a recorded mapping (D19, Original identities). VeriPB is the required checker. Install a pinned version as a tool, the way the justfile installs `diplomat-tool` into `target/tools`, or through a uv dependency group like `toulbar2`, whichever the published VeriPB supports. Read the [proofs slice](../slices/proofs.md). It waits for perf-record so that S6 starts on the faster engine (D14 order, step 2 before step 3).

## Boundaries

- i64 only (D2); an f64 instance is refused with a typed error.
- `campion-proof` holds only family-free OPB and proof-step writing; the PBQP encoding lives in campion-pbqp behind `proof`.
- No solver proof logging yet.
- If VeriPB cannot be installed unattended on macOS arm64 and Linux, stop and report instead of vendoring it.

## Done when

- [x] `campion-proof` exists as a foundation crate as `docs/architecture.md` describes it, on the workspace version, and the PBQP encoder is behind campion-pbqp's `proof` feature.
- [x] `campion pbqp convert` writes an `.opb` file for an i64 instance in any format it reads, and the encoder's documentation states the literal naming and the constraint layout.
- [x] Tier-1 tests on brute-forceable generated instances show that every finite-cost assignment extends to a satisfying literal assignment whose objective equals its original cost, and that an assignment with an ∞ unary or ∞ pair has no satisfying extension.
- [x] A `just` recipe installs the pinned VeriPB, and a tier-2 check shows VeriPB accepting a proof that `soli`-logs a fixture's brute-force optimum and rejecting one that logs an infeasible assignment.

## Validation

- Run `just check`.
- Run the new VeriPB recipe on the fixtures.

## Result

New family-free campion-proof crate (OPB and VeriPB proof-step writers); campion-pbqp proof feature encodes i64 instances in the local-polytope encoding from the original tables (f64 refused with a typed error); campion pbqp convert writes .opb; just veripb installs pinned VeriPB 3.0.2 and checks fixtures. Follow-up: pre-existing formats doc links in campion-pbqp lib.rs fail rustdoc without default features.

Validation:

- just check exit 0; just veripb exit 0 (accepts brute-force optimum, rejects infeasible soli on 6 fixtures + inline ∞ instance); Codex verifier: one low doc-link finding, corrected; focused recheck confirmed the fix (remaining no-default-features formats links predate the task, e343d6e)
