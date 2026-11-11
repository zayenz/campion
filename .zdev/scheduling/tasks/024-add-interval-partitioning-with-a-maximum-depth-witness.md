+++
schema_version = 1
id = "scheduling-024"
key = "interval-partitioning"
area = "scheduling"
status = "open"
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

- [ ] On generated instances, the assignment passes the checker and the witness point lies in as many intervals as there are machines, which the checker confirms.
- [ ] The checker rejects overlapping intervals on one machine and a witness point of lower depth.
- [ ] It has a command, `benchmarks/machine-interval-partitioning.toml` runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/machine-interval-partitioning.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-machine`.
