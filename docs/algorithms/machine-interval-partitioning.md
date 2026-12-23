# Interval partitioning

Maturity: preview. The module is `campion_machine_scheduling::interval_partitioning`, and
its id in run records and `algorithms.toml` is `machine.interval_partitioning`. The facade
reaches it as `campion::machine_scheduling::interval_partitioning` with the default
`machine-scheduling` feature. Its entry in `algorithms.toml` has no α|β|γ class, since the
intervals are fixed in time; the next section states the problem. Python reaches it as
`campion.machine_scheduling.interval_partitioning`, and C++ as
`campion::machine_scheduling::interval_partitioning`.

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

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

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

## Python

`campion.machine_scheduling.interval_partitioning` takes an `IntervalInstance`. This is the
command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_intervals("crates/campion-machine-scheduling/tests/fixtures/activities.intervals")

partition = machine_scheduling.interval_partitioning(instance)
print(partition.machines, partition.machine_count, partition.point)
```

```text
[1 2 0 1 3 2 0 1] 4 3
```

`machine_scheduling.read_intervals` reads uncompressed files only, unlike the command line,
and `machine_scheduling.IntervalInstanceBuilder` builds the same instance in Python. The
result is an `IntervalPartition`: `machines` holds each interval's machine as a read-only
NumPy `int64` array, `machine_count` the number of machines, and `point` a time that lies in
that many intervals, or `None` without intervals; all match Rust's exactly. Everything that
Rust refuses raises `ValueError` with Rust's message. Python has no checker, so to check a
result, use Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::machine_scheduling::interval_partitioning` takes a
`machine_scheduling::IntervalInstance`. This is the command line's fixture:

```cpp
#include <campion/machine_scheduling/IntervalInstance.hpp>
#include <campion/machine_scheduling/IntervalPartition.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/activities.intervals */;
auto instance = machine_scheduling::IntervalInstance::read(bytes).ok().value();

auto partition = machine_scheduling::interval_partitioning(*instance).ok().value();
// partition->machines() holds 1, 2, 0, 1, 3, 2, 0 and 1, machine_count() is 4, and
// point() is 3.
```

`IntervalInstance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::IntervalInstanceBuilder` builds the same instance in C++, with interval
ids as `size_t` values counting from zero in the order of addition; its `build` reports what
it refuses as an `IntervalError`. The result is an `IntervalPartition`: `machines` is a span
of each interval's machine, in interval id order, `machine_count` the number of machines,
and `point` a time in that many intervals, or none without intervals; all match Rust's
exactly. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/machine-interval-partitioning.toml` holds the three instances of [activity
selection](machine-activity-selection.md), from
`campion_machine_scheduling::generators::generate_intervals`, of 1,000, 10,000 and 100,000
intervals, with starts up to ten times the number of intervals and lengths up to 50. They
need 8, 13 and 13 machines. The manifest test solves each instance again, checks the
partition with its point and compares them with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-interval-partitioning.toml > target/machine-interval-partitioning.jsonl
```

| Instance | Intervals | Machines | Point of maximum depth | Microseconds |
|---|---:|---:|---:|---:|
| `unit-intervals-1000-1.intervals` | 1,000 | 8 | 3,060 | 169.416 |
| `unit-intervals-10000-1.intervals` | 10,000 | 13 | 96,509 | 571.459 |
| `unit-intervals-100000-1.intervals` | 100,000 | 13 | 975,780 | 6,209.667 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. The manifest test checks that the point lies in as many intervals as there are
machines, which proves each count optimal.

## References

- J. Kleinberg and É. Tardos, Algorithm Design, Addison-Wesley, 2006, section 4.1:
  interval partitioning and the depth of a set of intervals.
