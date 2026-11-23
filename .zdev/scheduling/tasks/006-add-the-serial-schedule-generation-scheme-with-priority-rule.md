+++
schema_version = 1
id = "scheduling-006"
key = "serial-sgs"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-003"]
+++
# Add the serial schedule-generation scheme with priority rules

## Outcome

`campion-project-scheduling` schedules RCPSP instances with the serial schedule-generation scheme under the LFT, LST, MTS and GRPW priority rules, on a reusable timetable-profile workspace in the `cumulative` module. It ships as `project.serial_sgs`, with `campion project rcpsp`, a manifest and a page.

## Context

Read the vallmo boundary and the "Shared-crate rule" in the brief. The timetable profile is an embeddable building block: a caller-owned workspace, no allocation per call once warm, deterministic results, and no filtering rule. For the scheme and the rules, read the brief's Kolisch and Hartmann source, cpkb `2000-hartmann-experimental-evaluation-of-state-of-the-art-heur`. LFT and LST come from the CPM latest times. The scheme also decodes a caller's precedence-feasible activity list, which `project-oracle` and `forward-backward` reuse. The schemes accept classical RCPSP only: renewable resources and finish-start precedences with a non-negative extra lag. Lags are start-to-start (brief, "Model semantics (2026-11-11)"), so that means every precedence (i, j, l) has l ≥ p_i, and l = p_i is a plain precedence. Any smaller lag, and so any negative or maximum lag, is refused with a typed error. Heuristics report `Feasible` (brief, "Conventions"). `campion project rcpsp` takes `--algorithm` and `--rule`, LFT by default.

## Boundaries

- Keep domain-narrowing rules such as time-table edge finding out of `cumulative`; they are vallmo's.

## Done when

- [x] Every schedule from every rule passes the checker on generated resource-constrained projects, and decoding a given list gives the schedule of a hand-worked example.
- [x] A list that breaks a precedence gives a typed error, and so do a project with a maximum lag and a project with a lag below its predecessor's duration.
- [x] With unlimited capacities, the serial scheme reaches the CPM duration.
- [x] A counting-allocator test (`campion_testkit::allocations_in`) shows that the timetable workspace repeats a schedule without allocating.
- [x] `campion project rcpsp --algorithm serial-sgs` works on a native file. `benchmarks/project-serial-sgs.toml` holds at least three generated instances with `best_bound` values, says where they come from and runs through `campion-bench`. `docs/algorithms/project-serial-sgs.md` exists.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-serial-sgs.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.

## Result

Added the serial schedule-generation scheme with LFT, LST, MTS and GRPW priority rules on a caller-owned cumulative timetable profile, shipped as project.serial_sgs at experimental with campion project rcpsp --algorithm serial-sgs --rule, a benchmark manifest and an algorithm page.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, clustering-feature clippy and tests, docs with -D warnings)
- just bench benchmarks/project-serial-sgs.toml exited 0 with 3 feasible records and best_bound values matching the minimum over the four rules
- git diff --check clean
