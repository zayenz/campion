+++
schema_version = 1
id = "pbqp-058"
key = "restore-rerun"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-049", "pbqp-056", "pbqp-054", "pbqp-057"]
+++
# Rerun the restoration comparison before HBFS

## Outcome

The cost of restoring an open node by batched path replay, by a complete fork and by a mix is measured under the default configuration on real corpora, and the restoration HBFS will use, with any snapshot-cache policy, is recorded.

## Context

Open question 6 in `brief.md` and [state-restoration.md](../background/state-restoration.md) §7 ask for the comparison to be rerun once EDAC lands, on real corpora, before the frontier work. The first study used synthetic instances under AC*. D17 settles trailing for DFS and leaves frontier strategies to choose path replay, complete forks or both, under the contracts of state-restoration.md §5.4 and §5.5. `SearchState::replay` and `fork` are in `crates/campion-pbqp/src/search.rs` and `search/replay.rs`. HBFS replays open nodes from the root in toulbar2, with Z adapted to keep recomputation at 5–10% of nodes ([search-and-state.md](../background/search-and-state.md) §1). Measure on the pairwise and compiler tracks with `pbqp.dfs_bab_wdeg_edac`. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Investigation: prototype code may stay out of the tree; the record must say how to reproduce it.
- No change to DFS restoration.

## Done when

- [ ] state-restoration.md gains a section with replay, fork and mixed restoration cost (time, nodes replayed, peak memory) per instance class, with commit, machine and settings.
- [ ] `brief.md` question 6 records the restoration HBFS will use and its snapshot-cache policy, if any.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Measure on the M1 Max with one run at a time.
