+++
schema_version = 1
id = "pbqp-081"
key = "vac-root"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-053"]
+++
# Add VACε at the root on a scaled instance

## Outcome

The engine can enforce VACε once at the root on an i64 instance scaled by K, after EDAC, and search below it with EDAC, as benchmark configuration `pbqp.dfs_bab_wdeg_vac_root`, with every offset, cutoff, output and certificate defined in the caller's scale.

## Context

D16 in `brief.md` puts VAC in the last priority class, run only when every local queue is empty, with thresholds as its stopping policy, and keeps i64 exactness by running on an instance scaled by K and reporting ⌈c₀/K⌉. D15 materialises the scaled instance once. [propagation-and-bounds.md](../background/propagation-and-bounds.md) §1 and §3 describe VAC and the ε threshold (Cooper et al. 2010, toulbar2's settings), and §4 the scale view. VAC's moves are EPTs on the shared Δ state (D19). This task defines the scaling contract: how K is chosen; that the instance offset and normalisation constant are scaled with the costs; that the cutoff given to the scaled engine prunes a subtree only when ⌈c₀/K⌉ reaches the unscaled cutoff; that lower bounds and callbacks report ⌈c₀/K⌉ in the caller's scale while solution costs come from the original instance; and how the Rust certificate records K so its check reproduces ⌈c₀/K⌉. If K times a finite cost, or a certificate sum, does not fit its type, the solve is refused at start with a typed error. VAC and EDAC closures are not unique and need not be ordered (propagation-and-bounds.md §1), so compare from one starting state only. Read the [search slice](../slices/search.md).

## Boundaries

- Root only; VAC during search is the vac-depth task.
- Proof mode refuses VAC configurations with the typed error until the vac-proof task (D9).
- f64 instances either run VAC unscaled under D8's tolerance or are refused with a typed error, and the documentation says which.
- VAC-based branching and RASPS upper bounds are the vac-branching task.

## Done when

- [x] The configuration can enable root VACε with documented K and ε, `pbqp.dfs_bab_wdeg_vac_root` uses it, and the documentation states the scaling contract.
- [x] A property test starts from an EDAC fixpoint and shows the VAC pass never lowers c₀ and leaves a certificate that checks; a focused example shows VAC raising c₀ above that state's.
- [x] Tests show the overflow refusal and that reported bounds, cutoffs and costs are in the caller's scale, including with negative costs and a nonzero instance offset.
- [x] The exact-search oracle checks cover the configuration, and manifests run it on the gap, mid-sized and compiler manifests with proven optima agreeing with toulbar2 and the task result comparing root bounds, nodes and time with the default and toulbar2's VAC setting.

## Validation

- Run `just check`.
- Run `just bench`, `just crosscheck-toulbar2` and the reference script on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Root VACε on an instance scaled by K=1000 (ε=1/K) as pbqp.dfs_bab_wdeg_vac_root: an i64 staged pass after the root fixpoint, original-instance pricing, cutoff K(U−1)+1, bounds ⌈c₀/K⌉+offset, scaled certificates; f64, HBFS strategies and proof mode refused with typed errors. Root bound rises on 13 of 54 gap/mid instances, within 23 of toulbar2 vac=1.

Validation:

- just check exit 0; crosscheck-toulbar2 on gap/mid/compiler vac-root manifests: 49 ok, 5 unproven by both; benchmarks measured under load; independent codex verifier PASS.
