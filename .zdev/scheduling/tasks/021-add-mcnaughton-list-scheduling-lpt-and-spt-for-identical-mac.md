+++
schema_version = 1
id = "scheduling-021"
key = "parallel-machines"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018"]
+++
# Add McNaughton, list scheduling, LPT and SPT for identical machines

## Outcome

McNaughton's wrap-around solves P|pmtn|Cmax, list scheduling and LPT approximate P‖Cmax, and SPT solves P‖ΣCj, as `machine.mcnaughton`, `machine.list`, `machine.lpt` and `machine.spt`, with commands, manifests and pages.

## Context

Read "Testing" in the brief for the guaranteed bounds: 2 − 1/m for list scheduling (Graham) and 4/3 − 1/(3m) for LPT. List scheduling and LPT are heuristics: they report `Feasible` with the lower bound max(pmax, ⌈Σp/m⌉), and their manifests record `best_bound`. With integral time, that bound is also the optimum of P|pmtn|Cmax, and wrap-around reaches it with integral split points.

## Done when

- [x] McNaughton's makespan equals max(pmax, ⌈Σp/m⌉), its schedule passes the checker, and each job is split at most once.
- [x] On small generated instances, list scheduling stays within 2 − 1/m of the oracle's optimum and LPT within 4/3 − 1/(3m), and their reported lower bound never exceeds that optimum.
- [x] SPT agrees with the oracle on P‖ΣCj.
- [x] Each algorithm refuses instances outside its class with a typed error.
- [x] All four run from `campion machine`, each has a manifest `benchmarks/machine-<algorithm>.toml` that runs through `campion-bench`, and each has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-mcnaughton.toml`, `benchmarks/machine-list.toml`, `benchmarks/machine-lpt.toml`, `benchmarks/machine-spt.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Add the identical-parallel-machine rules McNaughton wrap-around (P|pmtn|Cmax, optimal), list scheduling and LPT (P||Cmax, approximations reporting the makespan lower bound) and SPT (P||sum Cj, optimal), each refusing instances outside its class with a typed ClassError, runnable from campion machine, registered at experimental in algorithms.toml, benchmarked through campion-bench and documented.

Validation:

- just rust exited 0 (fmt check, clippy -D warnings incl. feature variant, workspace tests, rustdoc -D warnings)
- just bench on the four machine manifests ran 12 entries with no contradictions
- git diff --check clean
