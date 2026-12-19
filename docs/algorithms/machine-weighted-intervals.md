# Weighted interval scheduling

Maturity: experimental, on its way to preview. The module is
`campion_machine_scheduling::weighted_intervals`, which is its final path, and its id in
run records and `algorithms.toml` is `machine.weighted_intervals`. A later task records its
benchmark results and promotes it with the other machine-scheduling algorithms. The facade
reaches it as `campion::machine_scheduling::weighted_intervals` with the
`machine-scheduling` feature, which is not a default feature. It has no Python or C++
interface yet.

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

The crate is not published yet, so depend on it by path, or on the facade with the
`machine-scheduling` feature.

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

## Benchmarks

`benchmarks/machine-weighted-intervals.toml` holds three instances from
`campion_machine_scheduling::generators::generate_intervals`, of 1,000, 10,000 and 100,000
intervals with weights up to 100, starts up to ten times the number of intervals and
lengths up to 50, so an interval overlaps about five others. The manifest test solves each
instance again, checks the selection with its points and compares them with the run
record. Results are not committed. The task that promotes machine scheduling records the
figures here. To run them:

```sh
just bench benchmarks/machine-weighted-intervals.toml > target/machine-weighted-intervals.jsonl
```

## References

- J. Kleinberg and É. Tardos, Algorithm Design, Addison-Wesley, 2006, section 6.1:
  weighted interval scheduling.
