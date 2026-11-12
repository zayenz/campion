+++
schema_version = 1
id = "pbqp-056"
key = "proof-rm"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "low"
slice = "proofs"
blocked_by = ["pbqp-055"]
+++
# Log red proofs for RM

## Outcome

Proof mode accepts RM where the engine runs it, logging each functional merge with the RII machinery, where the implications follow by RUP from the missing ∞ tuples.

## Context

D19 in `brief.md` names RII and RM for the second S6 step. [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 says RM is RII's form with the implications derivable by RUP. No named exact configuration runs RM today (`exact.rs`, Certificates); the reductions class enables it through its `Rules` (`crates/campion-pbqp/src/propagation/reductions.rs`). Read the [proofs slice](../slices/proofs.md).

## Boundaries

- No new named configuration; tests enable RM through the engine's rules.

## Done when

- [x] Proof mode accepts RM, and its eliminations are logged.
- [x] Tier-1 tests write proofs with RM on brute-forceable generated instances where it fires, and a tier-2 check runs VeriPB with every proof accepted.

## Validation

- Run `just check` and the tier-2 VeriPB check.

## Result

Proof mode accepts RM: each merge of i into its determining neighbour j is logged as an RII elimination of i per created edge (j,k), reusing the triangle facts, take_in_created_edge and entry-death clauses (log_degree_two renamed log_triangle). The RM refusal and the now-empty ProofError::Unsupported are removed; f64 is still refused as InexactCosts. A public Config::rm (false in every named configuration) lets tests enable RM; tier-1 proptests and a fixed clique test, and a tier-2 VeriPB test over 50 generated instances, cover it.

Validation:

- just check passed; just veripb passed (9 pbqp incl. the new RM test, 5 proof tests); RM fires in the tests; independent Codex verifier PASS with no findings.
