+++
schema_version = 1
id = "scheduling-023"
key = "interval-selection"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-018"]
+++
# Add fixed intervals with activity selection and weighted interval scheduling

## Outcome

`campion-machine-scheduling` has a fixed-interval model with a native format. Activity selection, with a stabbing-point certificate, and weighted interval scheduling ship as `machine.activity_selection` and `machine.weighted_intervals`, with commands, manifests and pages.

## Context

Read "Fixed-interval problems" in the brief. Settle and document whether intervals are half-open. The certificate for activity selection is a set of points, as many as the chosen intervals, that together stab every interval. Weighted interval scheduling is a dynamic program over intervals sorted by end, and its oracle enumerates subsets. The interval model gets its own Iris spec, writer, generator and checker, in the style of `machine-format`.

## Done when

- [x] Activity selection returns disjoint intervals together with as many stabbing points, which a checker confirms, and the checker rejects tampered selections and points.
- [x] Weighted interval scheduling agrees with subset enumeration on small generated instances, and with activity selection under unit weights.
- [x] Generated interval files round-trip through write and read, and a malformed file gives a typed error naming the line.
- [x] Both algorithms have a command, a manifest that runs through `campion-bench` and a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-activity-selection.toml`, `benchmarks/machine-weighted-intervals.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Fixed half-open intervals with a native Iris format, writer and generator; activity selection with a stabbing-point certificate and checker, and weighted interval scheduling by a dynamic program, ship as machine.activity_selection and machine.weighted_intervals with commands, manifests and pages.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, tests including proptests and doctests, docs)
- just bench on benchmarks/machine-activity-selection.toml and benchmarks/machine-weighted-intervals.toml produced three records each with no contradiction
- git diff --check is clean
