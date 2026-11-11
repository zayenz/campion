+++
schema_version = 1
id = "pbqp-051"
key = "veripb-questions"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "proofs"
blocked_by = ["pbqp-050"]
+++
# Answer the open VeriPB questions

## Outcome

Open question 11 is answered with evidence: whether RUP derives the RII triangle marginals in both directions, the OPB size on CELAR-sized and large-domain instances and whether pure-constraint edges need the sparser per-edge encoding, and that VeriPB checks the coefficients and accumulated sums Campion needs.

## Context

`brief.md` open question 11 lists these three unknowns; they block the RII and RM proofs, and the coefficient and size answers also decide what the first proof tasks must refuse. [primal-and-proofs.md](../background/primal-and-proofs.md) gives the concrete RII form in Q2 (Variable elimination, marked unverified), the per-edge variant in Q1, and the list under Unverified or open items. Costs are i64 and certificate sums i128 (D19, Exact arithmetic), so the range proofs need is the largest finite normalised i64 cost as a coefficient and i128 sums in `pol` accumulations. The gap manifest has CELAR instances; no ProteinDesign instance is in a manifest, so use a generated instance with domains of 100 or more for the large-domain case. Use the encoder and VeriPB from the opb-encoding task. Read the [proofs slice](../slices/proofs.md).

## Boundaries

- Investigation only: prototype proofs may be scripted or hand-written, but no solver proof logging lands here.
- A change to the D19 encoding decision goes to the user, not into the brief directly.

## Done when

- [x] For a small instance with one RII elimination, a checked proof shows whether VeriPB accepts each triangle marginal by `rup` in both directions, with a `pol` derivation where it does not.
- [x] Literal, constraint and byte counts of the encoding are recorded for the gap manifest's CELAR instances, a large-domain generated instance and the compiler track, with and without clause encoding of pure-constraint edges, with a recommendation on whether proof mode needs the variant.
- [x] A tier-2 check has VeriPB accept proofs whose coefficients reach the largest finite normalised i64 cost and whose `pol` accumulations reach the i128 range of D19's certificate sums, and reject a deliberately wrong proof at that size; the record states VeriPB's documented precision or resource limits and the time and memory these checks took.
- [x] `brief.md` question 11 and primal-and-proofs.md record the answers with the VeriPB version used, and question 11 is marked answered.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.

## Result

Open question 11 is answered with VeriPB 3.0.2 evidence. RUP derives the coverage RII triangle marginals M2-M4 but not M1 in general nor any at-most direction; pol or red-introduced at-most marginals cover those, and a 180-step RII proof checks. CELAR and a 100-label grid have no pure-constraint pairs, while every compiler-track pair is 0/inf: D19 gives 1,693 MB there (8.5 GB VeriPB load for the largest), and clause encoding 34 MB, recorded as a recommendation to the user. VeriPB arithmetic is arbitrary precision; a new ignored tier-2 test checks proofs at plus and minus (i64::MAX-1) and rejects a factor one short.

Validation:

- just check passed; just veripb passed (11 tier-2 tests, including the new cost-range test); git diff --check and zdev check pbqp passed; independent Codex verification PASS, reproducing the RII table and proofs, the CELAR, grid and a compiler size row, and VeriPB's BigInt arithmetic
