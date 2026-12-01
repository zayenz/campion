+++
schema_version = 1
id = "scheduling-025"
key = "jps"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-018"]
+++
# Add Jackson's preemptive schedule as an embeddable workspace

## Outcome

The `unary` module computes Jackson's preemptive schedule for 1|rj,pmtn|Lmax over plain slices of release dates, processing times and due dates, with a reusable workspace. It returns the schedule, Lmax and a set Ω of jobs that proves Lmax optimal, and ships as `machine.jps` with a command, a manifest and a page.

## Context

Read the vallmo boundary and the "Shared-crate rule" in the brief. JPS is a pure function over fixed task data and a solver and bound in its own right, which vallmo will call inside propagation. So it takes slices rather than the model, does not allocate once warm and is deterministic. Its sources are Horn 1974 and Carlier 1982. Lmax is at least min r(Ω) + p(Ω) − max d(Ω) for every job set Ω, and JPS reaches that bound for its witness. `carlier` uses JPS as its lower bound, so keep the interface fit for that.

## Boundaries

- Do not add edge-finding, not-first/not-last, detectable precedences or any other domain-narrowing rule; those are vallmo's.

## Done when

- [x] On generated instances, JPS's Lmax equals the bound of its Ω, which a checker confirms from the input. On small instances it equals the largest bound over all job subsets.
- [x] The schedule passes the model's checker as a preemptive schedule.
- [x] A counting-allocator test shows that the workspace repeats a solve without allocating.
- [x] The model-level solver refuses precedences, parallel machines and other objectives, and the slice API refuses mismatched lengths and values that could overflow, each with a typed error.
- [x] It runs from `campion machine`, `benchmarks/machine-jps.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-jps.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Added Jackson's preemptive schedule for 1|rj,pmtn|Lmax as an allocation-free unary::JpsWorkspace over slices with typed refusals and an optimality witness, plus the model-level machine.jps solver, CLI variant, runner and bench wiring, manifest, experimental algorithms.toml entry and page.

Validation:

- just rust: fmt, clippy, cargo test --workspace and clustering-feature clippy passed; clustering-feature tests passed on re-run with --no-fail-fast after a stale shared-target binary; cargo doc with -D warnings passed
- Property tests: witness bound equals Lmax on up to 60 jobs and equals the max subset bound on up to 9 jobs; checker accepts schedules; counting-allocator test shows warm solves do not allocate
- just bench benchmarks/machine-jps.toml exited 0; 100, 1000 and 10000-job instances optimal and matched known optima
