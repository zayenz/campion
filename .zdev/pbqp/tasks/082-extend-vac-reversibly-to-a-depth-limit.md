+++
schema_version = 1
id = "pbqp-082"
key = "vac-depth"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-081"]
+++
# Extend VACε reversibly to a depth limit

## Outcome

VACε also runs at search nodes down to a depth limit, through the kernel so that backtracking undoes it exactly, as benchmark configuration `pbqp.dfs_bab_wdeg_vac`.

## Context

D14's S5b row asks for VACε at the root and to a depth limit. The vac-root task fixes the scaling contract; during search, VAC's moves must be trailed EPTs through the kernel so mark and undo restore the state (D16, D17), and pruning keeps comparing ⌈c₀/K⌉ with the unscaled cutoff. toulbar2 limits VAC by depth and by its ε thresholds ([propagation-and-bounds.md](../background/propagation-and-bounds.md) §3). Read the [search slice](../slices/search.md).

## Boundaries

- Proof mode refuses it with the typed error until the vac-proof task.
- Below the depth limit the search behaves as `pbqp.dfs_bab_wdeg_vac_root`.

## Done when

- [ ] The configuration takes a documented depth limit, and `pbqp.dfs_bab_wdeg_vac` uses it.
- [ ] A property test shows mark, a VAC pass and undo restore the working state exactly, and repeated runs give identical node counts.
- [ ] The exact-search oracle checks cover it, certificates check, and manifests run it on the gap, mid-sized and compiler manifests with proven optima agreeing with toulbar2 and the task result comparing it with `pbqp.dfs_bab_wdeg_vac_root` and the default.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
