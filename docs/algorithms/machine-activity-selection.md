# Activity selection

Maturity: preview. The module is `campion_machine_scheduling::activity_selection`, and its
id in run records and `algorithms.toml` is `machine.activity_selection`. The facade reaches
it as `campion::machine_scheduling::activity_selection` with the default
`machine-scheduling` feature. Its entry in `algorithms.toml` has no α|β|γ class, since the
intervals are fixed in time; the next section states the problem. Python reaches it as
`campion.machine_scheduling.activity_selection`, and C++ as
`campion::machine_scheduling::activity_selection`.

## What it does

Activity selection chooses the most pairwise disjoint intervals among fixed intervals,
which is interval scheduling on one machine with unit weights. The intervals come in a
`campion_machine_scheduling::intervals::IntervalInstance`. Each interval is half-open, the
integer times t with start ≤ t < end, so two intervals that only share an endpoint are
disjoint. Every interval is non-empty and starts at 0 or later. `activity_selection::solve`
returns an `ActivitySelection`:

- `intervals`, the selected interval ids in increasing order of end;
- `points`, one stabbing point per selected interval, in the same order.

Every interval of the instance holds one of the points. A point lies in at most one
interval of a disjoint set, so no selection has more intervals than there are points, and
the points prove the selection optimal. `IntervalInstance::check_maximum_selection`
confirms that proof from the instance alone.

## The algorithm

The algorithm takes the intervals in non-decreasing order of end, ties broken by id, and
selects each one that starts no earlier than the last selected one ends. Sorting takes
O(n log n) time for n intervals, and the scan O(n).

The point of a selected interval is its last time, end − 1. An interval that is not
selected starts before the end of the last interval selected before it, and ends no
earlier than that one, so it holds that interval's point. This is the classical exchange
argument for the earliest-end rule (Cormen, Leiserson, Rivest and Stein; Kleinberg and
Tardos), turned into a certificate.

## Outcomes and errors

A selection's value is its total weight, so `solve` returns a `NonUnitWeight` with the
first interval whose weight is not 1, and its weight. Weighted instances belong to
[weighted interval scheduling](machine-weighted-intervals.md), which gives the same value on
unit weights.

`IntervalInstance::new` refuses a negative start, an end no later than its start, a
negative weight and weights that add up to more than 2^63 − 1, each with an
`IntervalError`. An instance without intervals selects none.

## Tests

- On small generated instances the number of selected intervals agrees with an
  enumeration of every subset, and the stabbing points pass
  `check_maximum_selection`.
- The checker rejects a selection with an unknown, repeated or overlapping interval or a
  wrong value, and stabbing points that are too few or miss an interval.
- Weighted interval scheduling finds the same value on generated instances of up to 200
  intervals of weight 1.
- An instance with a weight other than 1 gets its `NonUnitWeight`.

## Command line

```sh
cargo run --release -p campion-cli -- machine intervals crates/campion-machine-scheduling/tests/fixtures/activities.intervals --algorithm activity-selection
```

```text
status: Optimal
cost: 3
assignment: 0 3 7
```

`campion machine intervals` reads Campion's native fixed-interval format, which
`crates/campion-machine-scheduling/formats/intervals.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.intervals`. The `cost` line gives the number of selected
intervals and the `assignment` line their ids in increasing order of end.
`--algorithm` is required; `weighted-intervals` chooses weighted interval scheduling.

`--json` prints the run record instead of the summary, with the stabbing points as the
`witness`, and `--help` lists the exit codes. A file that cannot be read and an instance
with a weight other than 1 print an error and exit with code 1. `statistics.nodes` is
zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_machine_scheduling::activity_selection;
use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance};

let instance = IntervalInstance::new(vec![
    Interval { start: 0, end: 3, weight: 1 },
    Interval { start: 2, end: 5, weight: 1 },
    Interval { start: 3, end: 6, weight: 1 },
])?;
let selection = activity_selection::solve(&instance)?;
assert_eq!(selection.intervals, [IntervalId::new(0), IntervalId::new(2)]);
assert_eq!(selection.points, [2, 5]);
assert_eq!(instance.check_maximum_selection(&selection.intervals, &selection.points), Ok(()));
```

## Python

`campion.machine_scheduling.activity_selection` takes an `IntervalInstance`. This is the
command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_intervals("crates/campion-machine-scheduling/tests/fixtures/activities.intervals")

selection = machine_scheduling.activity_selection(instance)
print(selection.intervals, selection.points)
```

```text
[0 3 7] [ 3  6 10]
```

`machine_scheduling.read_intervals` reads uncompressed files only, unlike the command line,
and `machine_scheduling.IntervalInstanceBuilder` builds the same instance in Python. The
result is an `ActivitySelection`: `intervals` holds the selected ids in increasing order of
end and `points` one stabbing point per selected interval, both read-only NumPy `int64`
arrays that match Rust's exactly. Everything that Rust refuses raises `ValueError` with
Rust's message. Python has no checker, so to check a result, use Rust's. The solve releases
the GIL and runs to completion.

## C++

`campion::machine_scheduling::activity_selection` takes a
`machine_scheduling::IntervalInstance`. This is the command line's fixture:

```cpp
#include <campion/machine_scheduling/IntervalInstance.hpp>
#include <campion/machine_scheduling/ActivitySelection.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/activities.intervals */;
auto instance = machine_scheduling::IntervalInstance::read(bytes).ok().value();

auto selection = machine_scheduling::activity_selection(*instance).ok().value();
// selection->intervals() holds 0, 3 and 7, and points() 3, 6 and 10.
```

`IntervalInstance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::IntervalInstanceBuilder` builds the same instance in C++, with interval
ids as `size_t` values counting from zero in the order of addition; its `build` reports what
it refuses as an `IntervalError`. The result is an `ActivitySelection`: `intervals` is a
span of the selected ids in increasing order of end, and `points` a span of one stabbing
point per selected interval; both match Rust's exactly. An instance with a weight other than
1 gives `SolveError::NonUnitWeight`. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/machine-activity-selection.toml` holds three instances from
`campion_machine_scheduling::generators::generate_intervals`, of 1,000, 10,000 and 100,000
intervals of weight 1, with starts up to ten times the number of intervals and lengths up to
50, so an interval overlaps about five others. The manifest test solves each instance again,
checks the stabbing points and compares them with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-activity-selection.toml > target/machine-activity-selection.jsonl
```

| Instance | Intervals | Selected | Microseconds |
|---|---:|---:|---:|
| `unit-intervals-1000-1.intervals` | 1,000 | 373 | 129.167 |
| `unit-intervals-10000-1.intervals` | 10,000 | 3,611 | 424.042 |
| `unit-intervals-100000-1.intervals` | 100,000 | 35,496 | 4,731.875 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. The manifest test checks one stabbing point per selected interval, which proves no
larger disjoint set exists, so each count is proven optimal.

## References

- T. H. Cormen, C. E. Leiserson, R. L. Rivest and C. Stein, Introduction to Algorithms,
  MIT Press: the greedy activity selector.
- J. Kleinberg and É. Tardos, Algorithm Design, Addison-Wesley, 2006: interval scheduling
  by earliest finish time and the depth of a set of intervals.
