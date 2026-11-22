+++
schema_version = 1
id = "pbqp-127"
key = "lexicographic-proofs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
slice = "proofs"
blocked_by = ["pbqp-126", "pbqp-125"]
+++
# Log VeriPB proofs for lexicographic PBQP solves

## Outcome

Proof mode accepts `Lex<K>` costs. Sequential DFS writes VeriPB proofs under a scalar encoding of the priority vectors, and VeriPB accepts them, so lexicographic results are certified as D2 plans.

## Context

D2 (user, 2026-11-22) certifies lexicographic costs only once this task lands. VeriPB needs scalar weights. Folding the components with weights derived from per-component bounds gives one scalar objective, but folding the objective alone proves nothing: every logged reparametrisation, pruning and bound step must be justified under the same encoding. Folded coefficients can exceed i64, so this builds on the wide coefficients from i128-proofs. VeriPB's arbitrary-precision arithmetic does not make Campion's writer arbitrary precision.

## Boundaries

- campion-proof stays family-free (ADR 0010).
- i64 and i128 proofs are unchanged.

## Done when

- [ ] The module docs define the scalar encoding and the supported component and coefficient ranges, and show why each logged step stays valid under it. Out-of-range vectors are a typed error before any file is written.
- [ ] VeriPB accepts the proofs, including RII and RM steps, of brute-forceable lexicographic fixtures, including negative trailing components and limit-stopped results.
- [ ] D2's certification sentence and the proofs slice boundary name the lexicographic type.

## Validation

- Run `just check` and `just veripb`.
