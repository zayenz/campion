+++
schema_version = 1
id = "pbqp-127"
key = "lexicographic-proofs"
area = "pbqp"
status = "done"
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

User decisions of 2026-12-09: proof mode logs the `Lex<K>` search itself through one linear fold, checking the order facts about working quantities as it logs them and failing with a typed error where one does not hold. The proof uses its own zero-inclusive weights, so that no normalised entry folds negative; they may differ from `convert --fold`, and the docs say so. HBFS and DEE are supported for `Lex<K>` proofs too; VAC stays refused. A limit-stopped proof certifies the folded root bound, and the docs state when that implies the lexicographic bound.

## Boundaries

- campion-proof stays family-free (ADR 0010).
- i64 and i128 proofs are unchanged.

## Done when

- [x] The module docs define the scalar encoding and the supported component and coefficient ranges, and show why each logged step stays valid under it. Out-of-range vectors are a typed error before any file is written.
- [x] VeriPB accepts the proofs, including RII and RM steps, of brute-forceable lexicographic fixtures, including negative trailing components and limit-stopped results.
- [x] D2's certification sentence and the proofs slice boundary name the lexicographic type.

## Validation

- Run `just check` and `just veripb`.

## Result

Proof mode accepts Lex<K> costs. The proof models the instance folded by Fold::covering (zero-inclusive weights, so every normalised entry folds to at least 0) and logs the lexicographic search itself in folded numbers; LoggedCost carries the fold, and every order fact about working quantities is checked through require_order, stopping with ProofError::FoldReach where the fold does not keep it (debug assertions for i64/i128). DFS with RII and RM, HBFS and DEE are supported; VAC stays refused. FoldRange refuses before any file is written. UncertifiedCosts is removed. Docs, D2 and the proofs slice name Lex<K>.

Validation:

- Second independent review PASS after one FAIL round (two doc findings fixed). just check and just veripb pass; 4,172 baseline i64/i128 model and proof files byte-identical; generated C++ headers unchanged. layout-470-lex and layout-3153-lex solved optimal with DFS and HBFS and verified by VeriPB, FoldReach 0 (VeriPB 202 s and 409 s on 3153, measured under load).
