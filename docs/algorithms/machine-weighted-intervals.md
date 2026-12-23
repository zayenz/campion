# Weighted interval scheduling

Maturity: preview. The module is `campion_machine_scheduling::weighted_intervals`, and its
id in run records and `algorithms.toml` is `machine.weighted_intervals`. The facade reaches
it as `campion::machine_scheduling::weighted_intervals` with the default
`machine-scheduling` feature. Its entry in `algorithms.toml` has no α|β|γ class, since the
intervals are fixed in time; the next section states the problem. Python reaches it as
`campion.machine_scheduling.weighted_intervals`, and C++ as
`campion::machine_scheduling::weighted_intervals`.

## What it does

Weighted interval scheduling chooses pairwise disjoint intervals of the largest total
weight among fixed intervals. The intervals come in a
`campion_machine_scheduling::intervals::IntervalInstance`. Each interval is half-open, the
integer times t with start ≤ t < end, so two intervals that only share an endpoint are
disjoint. Every interval is non-empty, starts at 0 or later and has a non-negative weight.
`weighted_intervals::solve` returns a `WeightedSelection`:

- `intervals`, the selected interval ids in increasing order of end;
- `value`, their total weight, or 0 when none is selected;
- `points`, `WeightedPoint`s of a time and a positive weight, in increasing order of time,
  which prove the value optimal.

The points weigh `value` in all, and the points in each interval weigh at least as much as
the interval. Pairwise disjoint intervals hold disjoint points, so no selection weighs more
than all the points. `IntervalInstance` implements `SolutionChecker`, which recomputes the
value of a selection from the instance alone and rejects unknown, repeated and overlapping
intervals. `IntervalInstance::check_weighted_points` confirms the proof from the instance
alone: it checks the selection, then that no point has a negative weight, that the points
weigh as much in all as the selection, and that the points in each interval weigh at least
as much as the interval. Each failure is a `SelectionViolation`: `NegativePointWeight`,
`PointTotal` or `Undercovered`.

## The algorithm

The dynamic program takes the intervals in non-decreasing order of end, ties broken by id.
The best weight of the first k is the larger of the best weight of the first k − 1, which
leaves the k-th out, and the weight of the k-th plus the best weight of those that end by
its start, which a binary search over the ends finds (Kleinberg and Tardos). It takes
O(n log n) time for n intervals and O(n) space.

The selection is traced back from the last interval, leaving out an interval whenever that
keeps the best weight, so it holds no interval of weight 0. `IntervalInstance::new` refuses
weights that add up to more than 2^63 − 1, so no value overflows.

The points are a dual solution of the linear program for the problem. Let F(e) be the best
weight of the intervals that end by e. For each distinct end e, the point e − 1, the last
time of the intervals that end at e, weighs F(e) − F(e'), where e' is the previous distinct
end; points of weight 0 are left out. Each weight is non-negative because F never decreases.
The points in an interval [s, e) are those of the ends in (s, e], so they weigh
F(e) − F(s), which is at least the interval's weight because the recurrence considers it.
The weights add up to the last F, the value. For example, [0, 3) and [3, 5) are disjoint,
and the point 2 lies only in the first.

## Outcomes and errors

`solve` accepts every instance and always returns an optimal selection. `IntervalInstance::new`
refuses a negative start, an end no later than its start, a negative weight and weights
that add up to more than 2^63 − 1, each with an `IntervalError`.

## Proof logging

With the `proof` feature of `campion-machine-scheduling`,
`campion_machine_scheduling::weighted_intervals::proof::solve` runs the same dynamic
program and also writes an OPB model of the instance and a VeriPB proof that the selection
is optimal. The facade does not turn the feature on, so depend on
`campion-machine-scheduling` with `features = ["proof"]`. No other machine scheduling
solver writes proofs.

The model has a variable `x{i}` per interval and the objective minus the selection's
weight, so a selection of weight v appears as `-v`. It has one constraint per distinct end
e: at most one interval holds the time e − 1. Two overlapping intervals both hold the time
before the earlier of their ends, so these constraints forbid every overlap. The model
depends on the instance alone. Its size is the total number of intervals that hold these
times, which is quadratic in the number of intervals when all of them overlap.

The weighted points lie at these times, so each point has its constraint. The proof logs
the selection, from which VeriPB derives that a better selection weighs at least v + 1.
One `pol` step then adds this bound, each point's constraint multiplied by the point's
weight, and the axiom x ≥ 0 of each interval whose points weigh more than it does,
multiplied by the difference. The sum is the contradiction 0 ≥ 1, and the proof concludes
`BOUNDS -v : id -v`. This is how Demirović et al. certify a dynamic program with its dual
solution. The rustdoc of `proof` gives the model and the proof steps.

`just veripb` installs the pinned VeriPB and runs the crate's ignored VeriPB tests. VeriPB
must accept the proofs of hand-made instances with equal ends, touching intervals and
weights of 0, and of generated instances of 5 to 150 intervals. It must reject a proof
whose logged selection adds an interval to the optimum, since the selection then breaks a
constraint of the model.

## Tests

- On small generated instances with weights the value agrees with an enumeration of every
  subset, and the selection passes the instance's checker.
- On small generated instances with many equal ends and touching intervals the points pass
  `check_weighted_points`, and they weigh the value, which equals the enumerated optimum.
- The check rejects a point of negative weight, a total that differs from the selection's
  weight and an interval whose points weigh less than it.
- On generated instances of up to 200 intervals of weight 1 the value equals the number of
  intervals that [activity selection](machine-activity-selection.md) selects.

## Command line

```sh
cargo run --release -p campion-cli -- machine intervals crates/campion-machine-scheduling/tests/fixtures/weighted.intervals --algorithm weighted-intervals
```

```text
status: Optimal
cost: 14
assignment: 1 3 7
```

`campion machine intervals` reads Campion's native fixed-interval format, which
`crates/campion-machine-scheduling/formats/intervals.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.intervals`. The `cost` line gives the total weight of the
selection and the `assignment` line the selected interval ids in increasing order of end.
`--algorithm` is required; `activity-selection` chooses activity selection.

`--json` prints the run record instead of the summary, with the points as the `witness`, a
list of objects such as `{"time": 3, "weight": 2}`, and `--help` lists the exit codes. A
file that cannot be read prints an error and exits with code 1. `statistics.nodes` is
zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance, WeightedPoint};
use campion_machine_scheduling::weighted_intervals;

let instance = IntervalInstance::new(vec![
    Interval { start: 0, end: 3, weight: 2 },
    Interval { start: 2, end: 5, weight: 5 },
    Interval { start: 3, end: 6, weight: 2 },
])?;
let selection = weighted_intervals::solve(&instance);
assert_eq!(selection.intervals, [IntervalId::new(1)]);
assert_eq!(selection.value, 5);
let points = [WeightedPoint { time: 2, weight: 2 }, WeightedPoint { time: 4, weight: 3 }];
assert_eq!(selection.points, points);
assert_eq!(instance.check_weighted_points(&selection.intervals, &selection.points), Ok(()));
let solution = Solution::new(selection.intervals, selection.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.weighted_intervals` takes an `IntervalInstance`. This is the
command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_intervals("crates/campion-machine-scheduling/tests/fixtures/weighted.intervals")

selection = machine_scheduling.weighted_intervals(instance)
print(selection.intervals, selection.value, selection.point_times, selection.point_weights)
```

```text
[1 3 7] 14 [ 3  4  6 10] [2 2 7 3]
```

`machine_scheduling.read_intervals` reads uncompressed files only, unlike the command line,
and `machine_scheduling.IntervalInstanceBuilder` builds the same instance in Python. The
result is a `WeightedSelection`: `intervals` holds the selected ids in increasing order of
end, `value` their total weight, and `point_times` and `point_weights` the weighted points,
as read-only NumPy `int64` arrays that match Rust's exactly. Everything that Rust refuses
raises `ValueError` with Rust's message. Python has no checker, so to check a result, use
Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::machine_scheduling::weighted_intervals` takes a
`machine_scheduling::IntervalInstance`. This is the command line's fixture:

```cpp
#include <campion/machine_scheduling/IntervalInstance.hpp>
#include <campion/machine_scheduling/WeightedSelection.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/weighted.intervals */;
auto instance = machine_scheduling::IntervalInstance::read(bytes).ok().value();

auto selection = machine_scheduling::weighted_intervals(*instance).ok().value();
// selection->intervals() holds 1, 3 and 7, value() is 14, point_times() holds 3, 4, 6
// and 10, and point_weights() 2, 2, 7 and 3.
```

`IntervalInstance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::IntervalInstanceBuilder` builds the same instance in C++, with interval
ids as `size_t` values counting from zero in the order of addition; its `build` reports what
it refuses as an `IntervalError`. The result is a `WeightedSelection`: `intervals` is a span
of the selected ids in increasing order of end, `value` their total weight, and
`point_times` and `point_weights` spans of the weighted points; all match Rust's exactly.
Proof logging stays in Rust and the command line. C++ has no checker, so to check a result,
use Rust's.

## Benchmarks

`benchmarks/machine-weighted-intervals.toml` holds three instances from
`campion_machine_scheduling::generators::generate_intervals`, of 1,000, 10,000 and 100,000
intervals with weights up to 100, starts up to ten times the number of intervals and lengths
up to 50, so an interval overlaps about five others. The manifest test solves each instance
again, checks the selection with its points and compares them with the run record. Results
are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-weighted-intervals.toml > target/machine-weighted-intervals.jsonl
```

| Instance | Intervals | Total weight | Microseconds |
|---|---:|---:|---:|
| `weighted-intervals-1000-1.intervals` | 1,000 | 22,630 | 146.583 |
| `weighted-intervals-10000-1.intervals` | 10,000 | 223,583 | 632.917 |
| `weighted-intervals-100000-1.intervals` | 100,000 | 2,193,270 | 78,980.792 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. The manifest test checks the weighted points of each run, which weigh the value and
cover every interval's weight, so each value is proven optimal.

## References

- J. Kleinberg and É. Tardos, Algorithm Design, Addison-Wesley, 2006, section 6.1:
  weighted interval scheduling.
- E. Demirović, C. McCreesh, M. J. McIlree, J. Nordström, A. Oertel and K. Sidorov,
  Pseudo-Boolean reasoning about states and transitions to certify dynamic programming and
  decision diagram algorithms, CP 2024, <https://doi.org/10.4230/LIPIcs.CP.2024.9>:
  proof logging for dynamic programs.
