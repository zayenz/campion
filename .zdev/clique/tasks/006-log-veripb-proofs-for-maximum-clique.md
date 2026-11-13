+++
schema_version = 1
id = "clique-006"
key = "clique-proof"
area = "clique"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clique-005", "clique-004"]
+++
# Log VeriPB proofs for maximum clique

## Outcome

With campion-clique's `proof` feature, `clique.max_clique` writes the standard OPB encoding and a VeriPB proof that logs each improving clique, colour-bound prune and closed subtree, concluding optimality when the search finishes and the bounds reached when a limit stops it, and VeriPB accepts the proofs.

## Context

The brief fixes the encoding (one 0-1 variable per vertex, a constraint per non-adjacent pair, maximising the vertex count) and the method of Gocht, McCreesh and Nordström (CP 2020; cpkb `2020-gocht-certifying-solvers-for-clique-and-maximum-common`): a colour class is an at-most-one derived by cutting planes from the non-edge constraints, a colour bound sums them, and a backtrack is a RUP clause. OPB minimises, so the model's objective is the negated vertex count: a clique of reported size k is logged with `soli` at value −k, and bounds in the conclusion are negated sizes, while results keep reporting the positive size. Logging is opt-in because Gocht et al. report mean slowdowns of 28.6–298.9×. Build on proof-writers, and follow campion-pbqp's encoder and tier-2 test (`crates/campion-pbqp/src/proof.rs`, `tests/veripb.rs`): the encoding is written independently of the solver, names use original vertex ids, and ignored tests run under `just veripb`. Every pruning the solver does, k-core pruning included, gets its own step or is switched off in proof mode.

## Boundaries

- Clique only; a proof request for independent set or vertex cover is refused with a typed error (brief).
- A stopped solve concludes no stronger bound than the solver reports.

## Done when

- [x] `campion clique solve` can write the OPB and proof files, a finished proof-mode solve concludes optimality and a stopped one concludes bounds, and the documentation states the mapping between reported sizes and the OPB objective, `soli` values and conclusion bounds.
- [x] Tier-1 tests write proofs on small G(n,p) graphs at several densities and check the `soli` values against the reported sizes, and a tier-2 test run by `just veripb` has VeriPB accept every proof and reject one with a tampered bound step.
- [x] A test shows a proof request for independent set or vertex cover returns the typed error.
- [x] The task result reports solve time with and without proof mode, proof size and VeriPB check time on generated graphs of increasing size.

## Validation

- Run `just rust` and `just veripb`.

## Result

With the proof feature, maximum clique branch and bound writes the OPB model (a variable per node, a constraint per non-adjacent pair, objective minus the clique size) and a VeriPB proof logging improving cliques as soli -k, colour-settled solves, k-core pruning, colour-bound prunes and closed subtrees; a finished solve concludes BOUNDS -k : id -k and a stopped one BOUNDS -n : id -k. campion clique solve takes --opb and --proof, independent set and vertex cover get ProofError::Unsupported. Measured on G(n,0.5) with the release CLI (solve time plain / with proof, proof size, VeriPB 3.0.2 check time; all verified optimal): n=100 0.03s/0.04s, 128K, 0.04s; n=200 0.06s/0.12s, 3.3M, 0.24s; n=300 0.17s/0.78s, 33M, 2.6s; n=400 0.61s/3.9s, 192M, 17s; n=500 1.9s/13.6s, 688M, 71s.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs)
- just veripb passed, including 3 campion-clique tier-2 tests
- clippy on campion-clique with no features, runner only and proof only was clean
