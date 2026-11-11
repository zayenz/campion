+++
schema_version = 1
id = "scheduling-023"
key = "interval-selection"
area = "scheduling"
status = "open"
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

- [ ] Activity selection returns disjoint intervals together with as many stabbing points, which a checker confirms, and the checker rejects tampered selections and points.
- [ ] Weighted interval scheduling agrees with subset enumeration on small generated instances, and with activity selection under unit weights.
- [ ] Generated interval files round-trip through write and read, and a malformed file gives a typed error naming the line.
- [ ] Both algorithms have a command, a manifest that runs through `campion-bench` and a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-activity-selection.toml`, `benchmarks/machine-weighted-intervals.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
