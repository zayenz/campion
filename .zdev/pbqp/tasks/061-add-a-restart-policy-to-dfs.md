+++
schema_version = 1
id = "pbqp-061"
key = "restarts"
area = "pbqp"
status = "open"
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

- [ ] `exact::Config` can select a Luby restart schedule with a stated unit, and `pbqp.dfs_bab_wdeg_edac_luby` uses it.
- [ ] The exact-search oracle checks cover the configuration, repeated runs give identical node counts, and a focused test shows weights and the incumbent surviving a restart.
- [ ] VeriPB accepts its proofs on the brute-forceable fixtures and the proof manifest's finishing instances.
- [ ] Manifests run it on the gap, mid-sized and compiler manifests, and the task result compares it with `pbqp.dfs_bab_wdeg_edac`.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
