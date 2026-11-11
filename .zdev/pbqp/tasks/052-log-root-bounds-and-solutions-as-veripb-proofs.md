+++
schema_version = 1
id = "pbqp-052"
key = "proof-root"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = ["pbqp-050", "clique-004"]
+++
# Log root bounds and solutions as VeriPB proofs

## Outcome

An i64 exact solve in proof mode writes an OPB file and a VeriPB proof that logs every incumbent with `soli`, justifies normalisation, root prunes and the root Δ-certificate, and concludes the root lower bound and the incumbent's cost, and VeriPB accepts it.

## Context

D19 in `brief.md` settles each step: a Δ-certificate is one `pol` combination proving objective ≥ c₀, intermediate EPTs need no logging, UB pruning uses `soli` and `pol` then `rup`, and RI is an EPT. In proof mode a warm start must be a solution and assumptions are unit constraints. [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 gives the identity behind the `pol` and how removed options are handled: ∞ removals follow by RUP from the marginals, and bound removals by `pol` and `rup`. D3 normalisation becomes the first checked step. The root certificate exists today: `Certificate` in `crates/campion-pbqp/src/certificate.rs`, taken in `exact.rs` through `root_certificate`. Prune reasons are typed in `crates/campion-pbqp/src/working/explanation.rs`, and kernel events are in `working/events.rs`. The RN seed and warm start reach the incumbent in `search/incumbent.rs`. Use the first VeriPB evidence of the veripb-questions task if it has landed. Read the [proofs slice](../slices/proofs.md). The family-free `rup`, `pol` and `red` writers come from clique-004 in `campion-proof` (`.zdev/clique/brief.md`, "Proofs"); use and extend that API rather than writing PBQP-specific ones.

## Boundaries

- Proof mode is opt-in, behind campion-pbqp's `proof` feature; a solve without it pays nothing (D19 observer).
- Proof mode refuses f64, RII and RM, and any configuration or input it cannot justify, with a typed error rather than a wrong proof.
- The proof concludes nothing stronger than the root bound and the incumbent; search steps are the next task.

## Done when

- [x] Exact solve accepts a proof destination for i64, and `campion pbqp solve` can write the OPB and proof files.
- [x] The proof logs each incumbent, including an RN seed or warm start, with `soli`, and justifies the root's removed options and its Δ-certificate, ending in a `conclusion BOUNDS` of the root bound and the incumbent's cost in the caller's scale.
- [x] Solving with RII, RM, f64 or another unsupported feature in proof mode returns the typed error, and tests cover it.
- [x] Tier-1 tests write proofs on brute-forceable generated instances with assumptions, negative costs and ∞ entries, and a tier-2 check runs VeriPB on them and on the gap manifest's small instances with every proof accepted.
- [x] A `just` recipe solves each instance of a manifest in proof mode and runs VeriPB on the result, reporting accepted, rejected and timed-out proofs, and a benchmark-subset manifest for proofs exists.

## Validation

- Run `just check`.
- Run the proof-check recipe on the new manifest.

## Result

i64 exact solves can write an OPB model and a VeriPB proof (proof::solve_exact, ProvedExact runner, campion pbqp solve --opb/--proof/--time-limit). The proof logs every improving incumbent with soli (RN seed and warm start included), justifies normalisation, root removals and the root Δ-certificate with pol and rup on campion-proof's Pol API, and concludes BOUNDS in the caller's scale. RII, RM and f64 are refused with typed errors. The encoding now sums parallel edges per node pair and encodes all-zero pairs (D19's recorded mapping). Normal solves pass a NoObserver: node counts and timing unchanged. just proof-check and benchmarks/pbqp-proof.toml added.

Validation:

- just check, just veripb, just proof-check (9/9 accepted); Codex verifier: proofs sound (960 extra generated proofs accepted, mutations rejected, node counts and timing unchanged) with three edge defects, corrected by the coordinator with regressions; focused recheck confirmed all three fixed; its last finding (stale ProvedExact doc on cleanup) fixed by the coordinator, checked with rustdoc -D warnings, clippy and fmt
