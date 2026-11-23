+++
schema_version = 1
id = "scheduling-024"
key = "interval-partitioning"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-023"]
+++
# Add interval partitioning with a maximum-depth witness

## Outcome

Interval partitioning assigns fixed intervals to as few machines as possible and returns a point covered by that many intervals as the witness, as `machine.interval_partitioning`, with a command, a manifest and a page.

## Context

It reuses the interval model, format and generator from `interval-selection`. The recorded cost is the number of machines.

## Done when

- [x] On generated instances, the assignment passes the checker and the witness point lies in as many intervals as there are machines, which the checker confirms.
- [x] The checker rejects overlapping intervals on one machine and a witness point of lower depth.
- [x] It has a command, `benchmarks/machine-interval-partitioning.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-interval-partitioning.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.

## Result

Add interval partitioning with a maximum-depth witness: greedy min-heap solver, independent minimum-partition checker, runner adapter machine.interval_partitioning at experimental, CLI, bench and docs.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs)
- just bench benchmarks/machine-interval-partitioning.toml passed: all three instances optimal with costs 8, 13 and 13 and recorded witnesses
- CLI summary matches the docs page (cost 4)
