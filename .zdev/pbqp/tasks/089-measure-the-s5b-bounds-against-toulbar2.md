+++
schema_version = 1
id = "pbqp-089"
key = "s5b-study"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "search"
blocked_by = ["pbqp-080", "pbqp-083", "pbqp-084", "pbqp-085", "pbqp-086", "pbqp-088", "pbqp-099", "pbqp-100", "pbqp-101", "pbqp-102", "pbqp-106", "pbqp-133", "pbqp-137"]
+++
# Measure the S5b contenders against the default and toulbar2

## Outcome

A recorded comparison of the S5b contenders against the current default and toulbar2, on the pairwise, compiler and generated layout tracks weighted equally, chooses the configuration to promote. The choice may be the current default, a new global default or a compiler-specific preview. The hard set is reported separately as a stress test.

## Context

The S5b exit criterion in D14 of `brief.md` is measured gap closure against toulbar2. The contenders are, each on the cost types where it runs (decided 2026-12-12 after the external review):

- `pbqp.dfs_bab_wdeg_edac`, the current default;
- `pbqp.dfs_bab_wdeg_edac_lap`, the LAP clique bound (pbqp-100);
- `pbqp.dfs_bab_wdeg_edac_rii_root`, RII in the root fixpoint only (pbqp-133);
- `pbqp.dfs_bab_wdeg_edac_rii`, RII at every search node;
- `pbqp.dfs_bab_wdeg_vac`, VACε at the root and to depth 2.

Do not assume that switches compose. A combination such as LAP with RII is a contender only if it exists as its own id and is measured as one.

Why these: on the compiler track at 60 s, LAP proves 30 of 30 at PAR2 0.40 s where the default proves 25 at 20.06 s (measured under load; [toulbar2-gap.md](../background/toulbar2-gap.md) §11). On sqlite3GenerateConstraintChecks the default ran 359,771 nodes without finishing and LAP proved it in 3,809. On the 12,024-node layout component of the second Loom report the default stopped at incumbent 48,838 and bound 26,897 after 319,541 nodes, RII proved 44,842 at one node in 1.9 s and VAC in 227 nodes in 2.3 s ([decomposition-during-search.md](../background/decomposition-during-search.md) §1). That supports elimination on chains; it does not show that one layout generalises. Keep the five original compiler failures visible in the per-track report, and check that the layout track (pbqp-123) varies hub degree, domain width and matrix fill; if it does not, report that limit beside the ranking.

Rank by the brief's rule (D17, ranking): instances proved, then PAR2 at the 60 s limit, per track, averaged with the pairwise, compiler and layout tracks weighted equally (user decision, 2026-11-23). `benchmarks/pbqp-hard.toml` (pbqp-107, [hard-track.md](../background/hard-track.md)) is a separate stress report. It does not enter the ranking as a fourth weight. Record, per contender and track, proved count, PAR2, root gap (root lower bound against the best known cost), nodes, and whether proof mode checks it on each cost type (i64, i128, `Lex<K>`). A contender that needs pbqp-137's LAP proof takes its proof status from that task's result.

Run each contender on each track through pbqp-106's `--solver` override, not through manifest copies. Use the gap study's toulbar2 settings ([toulbar2-gap.md](../background/toulbar2-gap.md) §1) and extend `benchmarks/pbqp_study.py`'s configuration metadata with each contender's id and option values.

pbqp-132 (decomposition during search) and pbqp-134 (register symmetry during DFS) are optional experiments and no longer block this study (decided 2026-12-12 after the external review). If either has landed when the study runs, add its id as a contender; otherwise run without it. pbqp-087 (CABS/DP) was closed without implementation. The earlier S5b tasks this study waited for (pbqp-080 to pbqp-086, pbqp-088, pbqp-099 to pbqp-102) are done; a task closed on a no-go counts as evaluated. Read the [search slice](../slices/search.md).

## Boundaries

- List the contenders and their ids before running.
- Solver changes are limited to named configurations and their dispatch.
- No new combined id is built for this study.

## Done when

- [x] `pbqp_study.py` summarises every contender with its option values, and its ranking-key test covers them; the hard track is summarised in a separate report that the ranking does not read.
- [x] toulbar2-gap.md gains a section giving, per track and contender and for toulbar2, proved count, PAR2, root gap, nodes and proof-mode availability per cost type, with commit, machine, settings and load readings.
- [x] `brief.md` records the S5b result and the choice for promotion: a new global default, a compiler-specific preview, or no change.

## Validation

- Run `just check` and the ranking-key test.
- Run the study from a clean checkout, on the M1 Max with one run at a time and contenders back to back, recording the one-minute load as the brief's Evaluation section requires, and run `zdev check pbqp --format json`.

## Result

pbqp.dfs_bab_wdeg_edac_lap wins the ranking with and without refused entries: 30 of 30 compiler instances against 25 for every other contender and toulbar2, all of the pairwise and layout tracks. The win rests on the compiler track alone. It becomes the default for i64 and i128; f64 and lexicographic costs keep pbqp.dfs_bab_wdeg_edac, f64 until pbqp-090 measures it. Ten of the twenty hard-track entries did not run because their host was down; the hard track does not enter the ranking.

Validation:

- Independent review recomputed all figures and both rankings from the raw records; PASS after three corrections
- just rust exit 0, just cpp exit 0 (implementer); just python exit 0 on the final commit; study tests 22 passed
- zdev check ok
