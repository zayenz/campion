+++
schema_version = 1
id = "pbqp-080"
key = "dee-proof"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-079"]
+++
# Log dominance proofs for DEE

## Outcome

Proof mode accepts DEE, logging each dominance removal with a `red` or `dom` step whose witness maps the removed option to its dominating one, and VeriPB accepts the proofs of `pbqp.dfs_bab_wdeg_edac_dee` on the benchmark subset.

## Context

D14 in `brief.md` lists restricted DEE with its dominance proof step. [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 (Branching, backtracking and dominance) says dominance is not implied and needs `red` or `dom`: witness x_{i,a} → 0, x_{i,b} → 1 with the y literals remapped, plus a proof that the objective does not worsen (Bogaerts et al. 2023), and flags it as research. Read the [search slice](../slices/search.md).

## Boundaries

- If VeriPB cannot check the dominance step on some removals, keep proof mode refusing DEE, record what fails in primal-and-proofs.md, and report it.

## Done when

- [x] Proof mode accepts DEE and logs each dominance removal.
- [x] Tier-1 tests write proofs with DEE on brute-forceable instances where it fires, and a tier-2 check runs VeriPB with every proof accepted.
- [x] VeriPB accepts the proofs on the proof manifest's finishing instances, and the task result reports the overhead.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

DFS with DEE now logs proofs: each dominated-value removal is a red step with a witness under strengthening_to_core, and proof mode refuses DEE with Luby, HBFS, RII or RM.

Validation:

- just check exit 0; just veripb exit 0; just proof-check 104/104 accepted (13 DEE instances optimal, matching node counts); independent codex verifier PASS.
