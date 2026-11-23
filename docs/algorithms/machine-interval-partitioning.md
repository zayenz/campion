# Interval partitioning

Maturity: experimental, on its way to preview. The module is
`campion_machine_scheduling::interval_partitioning`, which is its final path, and its id in
run records and `algorithms.toml` is `machine.interval_partitioning`. A later task records
its benchmark results and promotes it with the other machine-scheduling algorithms. The
facade reaches it as `campion::machine_scheduling::interval_partitioning` with the
`machine-scheduling` feature, which is not a default feature. It has no Python or C++
interface yet.

## What it does

Interval partitioning puts every one of a set of fixed intervals on a machine, so that no
two intervals on a machine overlap, with as few machines as possible. The intervals come in
a `campion_machine_scheduling::intervals::IntervalInstance`. Each interval is half-open,
the integer times t with start ≤ t < end, so two intervals that only share an endpoint can
share a machine. The weights play no part. `interval_partitioning::solve` returns an
`IntervalPartition`:

- `machines`, the `MachineId` of each interval in interval id order, with the machines
  numbered from 0 in the order in which they are first needed;
- `machine_count`, the number of machines;
- `point`, a time that lies in `machine_count` intervals, or `None` without intervals.

The intervals that hold one time pairwise overlap, so each needs its own machine, and no
partition uses fewer machines than the number of intervals at the point: the point proves
the partition optimal. `IntervalInstance::check_minimum_partition` confirms that proof from
the instance alone and returns the number of machines, one more than the largest machine
number.

## The algorithm

The algorithm takes the intervals in non-decreasing order of start, ties broken by id. It
puts each one on the machine that became free first, if that machine is free by the
interval's start, and opens a new machine otherwise. A binary heap of the machines by the
end of their last interval finds that machine, so the algorithm takes O(n log n) time for
n intervals.

The point is the start of the interval that opened the last machine. At that moment every
other machine was busy: its last interval started no later and ends after that start. So
the point lies in as many intervals as there are machines. This is the depth argument of
Kleinberg and Tardos, turned into a certificate.

## Outcomes and errors

`solve` always succeeds. `IntervalInstance::new` refuses a negative start, an end no later
than its start, a negative weight and weights that add up to more than 2^63 − 1, each with
an `IntervalError`. An instance without intervals needs no machine and has no point.

`check_minimum_partition` reports a `PartitionViolation`: an assignment without exactly
one machine per interval, two overlapping intervals on one machine, or a point that lies in
fewer intervals than there are machines, an absent point lying in none.

## Tests

- On generated instances of up to 200 intervals the partition and its point pass
  `check_minimum_partition` with the reported number of machines.
- The checker rejects an assignment of the wrong length, overlapping intervals on one
  machine, a point of lower depth than the number of machines, a missing point and an
  unneeded extra machine.
- The runner and command line record the machines and the point on a fixture.

## Command line

```sh
cargo run --release -p campion-cli -- machine intervals crates/campion-machine-scheduling/tests/fixtures/activities.intervals --algorithm interval-partitioning
```

```text
status: Optimal
cost: 4
assignment: 1 2 0 1 3 2 0 1
```

`campion machine intervals` reads Campion's native fixed-interval format, which
`crates/campion-machine-scheduling/formats/intervals.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.intervals`. The `cost` line gives the number of machines
and the `assignment` line the machine of each interval in interval id order.

`--json` prints the run record instead of the summary, with the point as the `witness`, or
`null` without intervals, and `--help` lists the exit codes. A file that cannot be read
prints an error and exits with code 1. `statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`machine-scheduling` feature.

```rust
use campion_machine_scheduling::MachineId;
use campion_machine_scheduling::interval_partitioning;
use campion_machine_scheduling::intervals::{Interval, IntervalInstance};

let instance = IntervalInstance::new(vec![
    Interval { start: 0, end: 3, weight: 1 },
    Interval { start: 2, end: 5, weight: 1 },
    Interval { start: 3, end: 6, weight: 1 },
])?;
let partition = interval_partitioning::solve(&instance);
assert_eq!(partition.machines, [0, 1, 0].map(MachineId::new));
assert_eq!(partition.machine_count, 2);
assert_eq!(partition.point, Some(2));
assert_eq!(instance.check_minimum_partition(&partition.machines, partition.point), Ok(2));
```

## Benchmarks

`benchmarks/machine-interval-partitioning.toml` holds the three instances of
[activity selection](machine-activity-selection.md), from
`campion_machine_scheduling::generators::generate_intervals`, of 1,000, 10,000 and 100,000
intervals, with starts up to ten times the number of intervals and lengths up to 50. They
need 8, 13 and 13 machines. The manifest test solves each instance again, checks the
partition with its point and compares them with the run record. Results are not
committed. The task that promotes machine scheduling records the figures here. To run
them:

```sh
just bench benchmarks/machine-interval-partitioning.toml > target/machine-interval-partitioning.jsonl
```

## References

- J. Kleinberg and É. Tardos, Algorithm Design, Addison-Wesley, 2006, section 4.1:
  interval partitioning and the depth of a set of intervals.
