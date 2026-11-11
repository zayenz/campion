+++
schema_version = 1
id = "pbqp-079"
key = "dee"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-053", "pbqp-078", "pbqp-097"]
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

- [ ] The configuration can enable DEEr, and `pbqp.dfs_bab_wdeg_edac_dee` uses it; the documentation states the dominance test and when the class runs.
- [ ] A property test shows every removed option has a witness that is no worse in every completion, on brute-forceable instances.
- [ ] The exact-search oracle checks cover it for i64 and dyadic f64, certificates check, and manifests run it on the gap, mid-sized and compiler manifests with proven optima agreeing with toulbar2 and the task result comparing it with the default.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
