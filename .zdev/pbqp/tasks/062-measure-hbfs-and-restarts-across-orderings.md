+++
schema_version = 1
id = "pbqp-062"
key = "hbfs-study"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "parallel"
blocked_by = ["pbqp-059", "pbqp-061"]
+++
# Measure HBFS and restarts across orderings

## Outcome

A recorded comparison of DFS, DFS with restarts and HBFS, each under LLVM's rule, max degree and dom/wdeg with EDAC, shows how much each makes results robust to the ordering, and names the sequential default for S3, which may stay `pbqp.dfs_bab_wdeg_edac`.

## Context

pbqp-045 found that with LLVM's rule EDAC proves CELAR6-SUB1 but misses both regalloc-30 instances, and with dom/wdeg the reverse ([toulbar2-gap.md](../background/toulbar2-gap.md) §5). toulbar2 proves CELAR6-SUB1 only with its search extras, which include HBFS. The selection rule is the one recorded in D17 of `brief.md` (BAB integration): instances proved, then PAR2 at 60 s, per track and averaged with the tracks weighted equally, ties to fewer non-default features. Use `just pbqp-study` (`benchmarks/pbqp_study.py`) and add any benchmark-only ordering variants needed as named configurations, as pbqp-045 did. Read the [parallel slice](../slices/parallel.md). `benchmarks/pbqp_study.py` ranks only ids of the form pbqp.dfs_bab[_ORDER][_CONSISTENCY][_rii]: `features` (lines 204–208) parses that pattern and exits on any other id, so it rejects the HBFS and restart ids. This task owns replacing the pattern with explicit configuration metadata: per id, its consistency, RII, ordering, search strategy and restart policy, with ties broken by fewer non-default features, so the pbqp-045 ids keep their current keys and ranking. Later studies extend the same metadata.

## Boundaries

- List the candidate configurations and their ids before running.
- Solver changes are limited to named configurations and their dispatch.
- The pbqp-045 ids keep their feature keys and ranking.

## Done when

- [ ] `pbqp_study.py` summarises every id through explicit configuration metadata, and a test of its ranking key shows the pbqp-045 ids keep their order and the HBFS and restart ids get their documented keys.
- [ ] toulbar2-gap.md gains a section with the comparison per track and aggregated, including the spread of each strategy across orderings, with commit, machine and settings.
- [ ] `brief.md` records the chosen sequential default and the evidence on ordering robustness.

## Validation

- Run `just check` and the ranking-key test.
- Run the study from a clean checkout, on the M1 Max with one run at a time, and `zdev check pbqp --format json`.
