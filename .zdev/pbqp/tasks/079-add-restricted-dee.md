+++
schema_version = 1
id = "pbqp-079"
key = "dee"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-053", "pbqp-097"]
+++
# Add restricted DEE

## Outcome

The engine can remove dominated options by restricted dead-end elimination as a propagation class after the soft consistencies, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_dee`, with proof mode refusing it until its proof step lands.

## Context

D16 in `brief.md` places DEE after AC* and its variants in the priority classes and names restricted DEE (DEEr) as the next bound step after EDAC; [propagation-and-bounds.md](../background/propagation-and-bounds.md) §3 (The S5 path) notes its gains are largest on large domains (de Givry et al. 2013). The gap study found DEE gave at most about 2× once EDAC was on (D16, Measured after S2). Removals carry the dominance prune reason that D19 reserves, with the witness option. Classes live in `crates/campion-pbqp/src/propagation.rs` and `propagation/`; follow pbqp-040 and pbqp-041 for a new class, its configuration field, property checks and a benchmark-only id. Read the [search slice](../slices/search.md). pbqp-097 first measures how much partial optimality outside the tree (persistency, DEE) can add, so this task can use its result.

## Boundaries

- Proof mode refuses DEE with the typed error until the dee-proof task (D9).
- DEE removes options only; it never moves cost, so certificates keep checking.

## Done when

- [x] The configuration can enable DEEr, and `pbqp.dfs_bab_wdeg_edac_dee` uses it; the documentation states the dominance test and when the class runs.
- [x] A property test shows every removed option has a witness that is no worse in every completion, on brute-forceable instances.
- [x] The exact-search oracle checks cover it for i64 and dyadic f64, certificates check, and manifests run it on the gap, mid-sized and compiler manifests with proven optima agreeing with toulbar2 and the task result comparing it with the default.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Restricted dead-end elimination (DEEr) is propagation class 7 and a root every-pair pass (SNS) extends it. They are reachable as the benchmark ids pbqp.dfs_bab_wdeg_edac_dee and pbqp.dfs_bab_wdeg_edac_dee_sns, the text setting dee=off|restricted|sns, and the CLI. DEE removes options only, with the D19 dominance reason and its witness, and proof mode refuses it with ProofError::DeadEndElimination before writing. Under load 600-700 both ids prove the same sets as the default (42/43 pairwise, 25/30 compiler). They cut nodes on gap and grid instances (cap131 580/314/240) but cost up to 1.24x instructions on regalloc, and they never lower a root bound. The default stays pbqp.dfs_bab_wdeg_edac; PAR2 waits for a quiet machine (pbqp-115).

Validation:

- just check on the combined tree failed only on the pre-existing phbfs observer race, which pbqp-116 fixes. The verifier reran cargo test -p campion-pbqp in release and debug, clippy with and without default features, fmt and git diff --check: all pass. just bench on the gap, mid and compiler DEE manifests: no contradictions. crosscheck-toulbar2 on 127 instances: 114 ok, 13 unproven, 0 mismatch. Existing generated manifests keep their node totals.
