+++
schema_version = 1
id = "pbqp-095"
key = "root-lp-question"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "later"
blocked_by = ["pbqp-081"]
+++
# Classify the hard-track misses, then try a root-only TRW-S bound if root gaps dominate

## Outcome

Each instance of `benchmarks/pbqp-hard.toml` that the default leaves unsolved is classified by root gap, time to its first good incumbent and progress of the final bound, from runs matched with toulbar2. If root gaps dominate on the pairwise grids, a bounded root-only TRW-S experiment measures whether a checkable reparametrisation raises the root bound beyond VAC; otherwise a profile at fixed node counts says where propagation time goes. `brief.md` records the answer.

## Context

[hard-track.md](../background/hard-track.md) §3 reports 6 of 20 proved for `pbqp.dfs_bab_wdeg_edac`, PAR2 87.49 s, with 14 unsolved, against 17 of 20 for toulbar2 at its defaults; but the toulbar2 figure comes from a different screening run under different load, so it supports no speed claim. First rerun both on the hard manifest back to back on the same machine, with the same 60 s limit and toulbar2 at `--configuration defaults --lc-level 4` as in hard-track.md §1, and record the load. For each miss record:

- the root gap: the root lower bound against the best known cost;
- the time to the first incumbent within 1% of the best known cost (or none);
- the final bound's progress over the run: root bound, bound at the limit, best known.

Compare each with toulbar2's run on the same instance. Then decide by the classification (decided 2026-12-12 after the external review):

- If root gaps dominate, especially on pairwise grids such as grid20x20.f10, try a bounded number of sweeps of Kolmogorov's TRW-S at the root only. Accept its result only as a correctly scaled integer reparametrisation written into the Δ state, whose lower bound the existing Δ-certificate checker verifies. Reject rounded-up floating duals. D16 in `brief.md` allows a warm start written into the Δ state at the root and keeps message passing out of search; [propagation-and-bounds.md](../background/propagation-and-bounds.md) §3 explains the fractional Δ and the scaling it needs. VAC at the root (`pbqp.dfs_bab_wdeg_vac_root`) is the baseline.
- If root bounds are already close and the misses come from search, profile propagation at fixed node counts instead, with a node budget so that runs compare equal work.

This task no longer waits for pbqp-090: the classification measures the existing default and needs no S5b promotion. Its result is the trigger for the parked pbqp-091, pbqp-092, pbqp-094 and pbqp-096.

## Boundaries

- Investigation; a TRW-S prototype may stay out of the tree unless the result proposes building it.
- No commercial solver (Boundaries in `brief.md`).
- No change to the default or to search.

## Done when

- [x] hard-track.md gains a section with the matched Campion and toulbar2 runs, commit, machine, settings and load, and a table classifying every miss by root gap, time to first good incumbent and bound progress.
- [x] If root gaps dominate, the section compares root bounds and times of a bounded TRW-S prototype with root VAC on the hard and pairwise tracks, and states whether the scaled reparametrisation passes the Δ-certificate checker; otherwise it gives the fixed-node-count profile.
- [x] `brief.md` records whether to build a root TRW-S step or which propagation cost to cut, and the task result proposes the follow-up task, if any.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Run `just check` if any code under `crates/` changed.

## Result

Of the 14 hard-track misses, 9 are root gaps, 3 late incumbents and 2 slow searches. A checked root-only TRW-S prototype met the build criterion on none of the root gaps, so no TRW-S step is built. Proposed follow-up: a warm-start run on the three late incumbents.

Validation:

- zdev check pbqp ok and git diff --check clean
- independent verifier recomputed the tables from the raw records and rebuilt the prototype's self-test; its corrections are applied
- no code changed, so just check was not run
