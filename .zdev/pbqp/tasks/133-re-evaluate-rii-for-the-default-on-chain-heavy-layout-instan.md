+++
schema_version = 1
id = "pbqp-133"
key = "default-chains"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "search"
blocked_by = ["pbqp-123"]
+++
# Re-evaluate RII for the default on chain-heavy layout instances

## Outcome

RII during search, RII at the root only, and VAC to depth 2 are measured as default candidates against `pbqp.dfs_bab_wdeg_edac` on the pairwise, compiler and generated layout tracks by the brief's ranking rule, and brief question 13 records the result for s5b-study's promotion decision.

## Context

Question 13 in `brief.md` kept RII out of the default on 2026-11-10 because it tied on the pairwise track and the compiler track decided nothing. The second Loom report reopens it (2026-11-23; [decomposition-during-search.md](../background/decomposition-during-search.md) §1): on a 12,024-node chain component the default stops at 60 s with a 45% gap, while `pbqp.dfs_bab_wdeg_edac_rii` proves it at the root in 1.9 s and `pbqp.dfs_bab_wdeg_vac` in 227 nodes. pbqp-123's layout generator reproduces that structure, and the user made its manifest a third equally weighted track of the ranking rule (brief, 2026-11-23). Use its runnable i64 entries and report range refusals separately.

`exact::Config::rii` runs RII at every search node, and `SearchState` builds its engine from one fixed class configuration, so root propagation and later nodes share it. RII at the root only does not exist; define it as RII in the initial root fixpoint after assumptions, keeping the reconstruction data, and off at later nodes. Start from `Dfs::propagate_root`, the `SearchState` and `Engine` class setup, exact.rs's NAMED, runner.rs, campion-bench's dispatch and benchmarks/pbqp_study.py's feature metadata and ranking test, where the new id needs its features (RII at the root ranks between RII off and on in the tie order). A root RII step that creates an edge can drop today's Δ-certificate; the docs state the certificate and proof-mode policy, consistent with the `-rii` configurations and pbqp-122. VAC is an eligible candidate, not only a baseline. A change of default is a new configuration id, so earlier run records keep their meaning (brief, Chosen default).

## Boundaries

- Solver changes are limited to the root-only RII configuration and its dispatch.
- This task does not change the default; s5b-study (pbqp-089) makes the promotion decision with this result.

## Done when

- [x] `pbqp.dfs_bab_wdeg_edac_rii_root` runs RII only in the initial root fixpoint. Tests show it matches brute force on generated instances, and on a fixture where root RII eliminates a node and search continues below the root, no search node below the root runs RII.
- [x] `pbqp_study.py` knows the new id's features and its ranking-key test covers it, including the tie order between RII off, at the root and during search.
- [x] toulbar2-gap.md gains a section with proved count, PAR2 and nodes for the four configurations on the three tracks and their ranking, with commit, machine, settings and load, measured from a clean snapshot one run at a time.
- [x] `brief.md` question 13 records the result and the candidate it ranks first.

## Validation

- Run `just check`.
- Run the manifests from a clean checkout, one run at a time, and `zdev check pbqp --format json`.

## Result

RII at the root only is a benchmark configuration. The default ranks first; root-only RII is 0.5% behind and proves nothing more on these tracks. Measured under load.

Validation:

- cargo clippy on the workspace, 'campion-pbqp', CLI, bench and facade tests passed after the rebase
- Independent verifier: PASS after document corrections; 114,000 solves agreed with brute force
