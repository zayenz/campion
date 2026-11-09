+++
schema_version = 1
id = "pbqp-024"
key = "cost-propagation"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["pbqp-023"]
+++
# Add NC, AC* and Δ certificates

## Outcome

NC with UB buckets and AC* with residual supports raise c₀ through EPTs and prune against the incumbent, and each i64 lower bound comes with a Δ-certificate that an independent check accepts.

## Context

Read D9, D16 and open question 8 in `.zdev/pbqp/brief.md`, and §1–§3 of [propagation and bounds](../background/propagation-and-bounds.md). NC projects unary minima into c₀ and removes an option, with the bound reason, when c₀ + c̃ᵢ(a) reaches top = min(UB, ∞); it buckets nodes by their largest unary cost so a c₀ rise or UB drop revisits only nodes that can now prune. AC* projects each edge's row minima into the unary costs and repairs supports lost to removed options, which it finds through per-endpoint pending sets of removed options that this task adds to the engine; seed a new endpoint with a full revision rather than a full pending set. An f64 solve prunes only when a bound reaches UB + ε·max(1, |UB|), with ε a solver parameter defaulting to 1e-9. The certificate (D9) covers the live options: its Δ leaves every reparametrised cost over them non-negative, which proves every assignment within the current domains costs at least c₀; removed options are justified by their prune reasons. Certificates are i64 only. Write the check independently of the engine, next to `src/check.rs`, summing in i128 so it cannot overflow, so a solver mistake cannot hide in it.

## Boundaries

- S2 baseline only: no DAC, EAC, DEE or VAC.

## Done when

- [x] On generated instances, c₀ after propagation never exceeds the brute-force optimum, and with UB above the optimum no option of an optimal solution is removed.
- [x] The independent check accepts every certificate the engine produces and rejects one with an entry perturbed to make a cost negative.
- [x] An f64 test on instances with costs `draw / 10.0` and UB just above the optimum shows that rounding does not prune the optimum with the default ε.
- [x] Propagation results are identical across two runs on the same input.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added unary projection (NC* with UB pruning and a trailed bucket index) and edge projection (AC* with per-endpoint pending sets and untrailed residual supports) as engine classes, the f64 ε pruning top, and an i64 Δ-certificate with an independent i128 check. Classes are named for what their propagators do; NC and AC* name the fixpoints in the docs.

Validation:

- just check
- just msrv
- independent verification pass (codex gpt-6.1-sol, third focused recheck after user-authorized corrections)
