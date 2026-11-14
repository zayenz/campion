+++
schema_version = 1
id = "pbqp-061"
key = "restarts"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "parallel"
blocked_by = ["pbqp-053", "pbqp-056", "pbqp-054", "pbqp-057"]
+++
# Add a restart policy to DFS

## Outcome

DFS can restart on a deterministic node-count schedule, keeping its incumbent and dom/wdeg weights, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_luby`, with proofs that still check.

## Context

D12 in `brief.md` says portfolio diversity comes mainly from restart policy and value choice, and pbqp-045 proposed restarts for ordering robustness after the CELAR6-SUB1 exception, where the ordering alone decided which instances were proved ([toulbar2-gap.md](../background/toulbar2-gap.md) §5). [portfolio-lessons.md](../background/portfolio-lessons.md) §2 cites Luby restarts with solution-guided values. Value order already prefers the incumbent's option (D17, BAB integration), and dom/wdeg weights are search statistics that survive backtracking (pbqp-039). The search loop is in `crates/campion-pbqp/src/search/dfs.rs`. Closed subtrees of an abandoned run are still valid nogoods, so proof logging continues across restarts (D9). Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Restarts count nodes or failures, never time, so runs stay deterministic (D18).
- Proof mode logs the restarted search, or refuses it explicitly.

## Done when

- [x] `exact::Config` can select a Luby restart schedule with a stated unit, and `pbqp.dfs_bab_wdeg_edac_luby` uses it.
- [x] The exact-search oracle checks cover the configuration, repeated runs give identical node counts, and a focused test shows weights and the incumbent surviving a restart.
- [x] VeriPB accepts its proofs on the brute-forceable fixtures and the proof manifest's finishing instances.
- [x] Manifests run it on the gap, mid-sized and compiler manifests, and the task result compares it with `pbqp.dfs_bab_wdeg_edac`.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

DFS restarts on a Luby schedule (exact::Strategy::LubyDfs { unit: NonZeroU64 }). Run i ends after unit x luby(i) failed search nodes, so no time is involved. The incumbent and the dom/wdeg weights and last conflict carry over. Benchmark configuration pbqp.dfs_bab_wdeg_edac_luby uses a unit of 100, which is untuned, and the CLI gains dfs-bab-wdeg-edac-luby. On a restart, the proof log undoes to the root, deletes the abandoned run's frames and scoped constraints, and keeps the root's D and the logged solutions. The last, complete run alone derives the conclusion. Existing configurations keep their node counts, and 62 proofs are byte-identical. Against pbqp.dfs_bab_wdeg_edac at 60 s (PAR2 counts an unproved instance as 120 s): gap 7/8 solved, PAR2 15.26 (DFS 8/8, 5.15); mid 15/16, 10.07 (DFS 16/16, 0.57); compiler 25/30, 20.33 (DFS 25/30, 20.44). Restarts lose CELAR6-SUB1 (lb 0, cost 2669) and regalloc-30-2 (lb -1640, cost -846). On the compiler instances both leave unproved, final bounds and incumbents are equal. The Luby runs went under load 560-700 against the pbqp-059 baseline's 40-207, so timings are unreliable; pbqp-062 owns the clean comparison.

Validation:

- cargo fmt check, just check, just veripb (including the new restart VeriPB tests) and git diff --check passed. just proof-check, run alone at load 271: 75 accepted, 0 rejected, 3 timeouts. One timeout is CELAR6-SUB0 under luby, whose proof and OPB are byte-identical (cmp) to the dfs-bab-wdeg-edac files accepted in the same run, so load caused it. The others are hbfs-wdeg-edac (accepted earlier in pbqp-060) and dfs-bab-rii, which was stopped. just bench ran on the three luby manifests one at a time, reusing the pbqp-059 DFS runs as the baseline. The independent Codex verifier failed the first round on a zero unit that never terminated. It was fixed by making the unit a NonZeroU64, and the re-check passed after clippy and the campion-pbqp and CLI tests.
