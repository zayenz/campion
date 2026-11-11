+++
schema_version = 1
id = "pbqp-056"
key = "proof-rm"
area = "pbqp"
status = "open"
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

- [ ] Proof mode accepts RM, and its eliminations are logged.
- [ ] Tier-1 tests write proofs with RM on brute-forceable generated instances where it fires, and a tier-2 check runs VeriPB with every proof accepted.

## Validation

- Run `just check` and the tier-2 VeriPB check.
