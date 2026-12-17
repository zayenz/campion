# The parallel schedule-generation scheme

Maturity: preview. The module is `campion_project_scheduling::parallel_sgs`, and its id in run
records and `algorithms.toml` is `project.parallel_sgs`, whatever the priority rule. The facade reaches it as
`campion::project_scheduling::parallel_sgs` with the default `project-scheduling` feature. Its
α|β|γ class is PS|prec|Cmax: renewable resources, finish-to-start precedences and the
makespan.
Python reaches it as `campion.project_scheduling.parallel_sgs`, and C++ as
`campion::project_scheduling::parallel_sgs`.

## What it does

The parallel schedule-generation scheme is a heuristic for the classical resource-constrained
project scheduling problem (RCPSP), which is NP-hard. It is the time-oriented counterpart of
the [serial scheme](project-serial-sgs.md) and shares its priority rules, schedule and errors.
Given a `campion_project_scheduling::Project`:

- `parallel_sgs::solve` orders the activities by a priority `Rule` and returns an
  `SgsSchedule` of starts in activity order and the makespan;
- `parallel_sgs::priority_list` returns that order on its own: every activity from the highest
  priority to the lowest, ties to the lowest id, whatever the precedences;
- `parallel_sgs::Workspace` runs the scheme on a priority list that the caller gives, any
  permutation of the activities, and allocates nothing once its buffers have grown to the
  project's size.

`Rule`, `SgsError` and `SgsSchedule` are those of `serial_sgs`, and `parallel_sgs` re-exports
them. The rules are LFT, LST, MTS and GRPW, as the [serial scheme's page](project-serial-sgs.md)
describes, and the latest starts are those of the [critical path method](project-cpm.md). The
scheme keeps each resource's load on a `campion_project_scheduling::cumulative::Profile`, which
answers whether an activity fits at a given start.

## The algorithm

The scheme moves forward in time from 0, following Kolisch (1996). At a decision time t an
activity is eligible if all its predecessors are scheduled and its precedences let it start at
t, that is max(0, S_i + l) ≤ t over the precedences (i, j, l) into it. The scheme repeatedly
starts at t the eligible activity of highest priority that every resource has room for over
its whole duration, until none is left. An activity of duration zero may make its successors
eligible at t, and they compete at t with the rest. The next decision time is the earliest time
after t at which a scheduled activity finishes or an unscheduled activity, whose predecessors
are all scheduled, may start.

The schedule is non-delay: no activity could start earlier, keeping the others in place, at a
time its precedences allow. Non-delay schedules are active, but on some projects none of them
is optimal, which never happens to the serial scheme's active schedules. On others the
parallel scheme finds the shorter schedule, so [multipass](project-multipass.md) runs both.

There are at most 2n decision times for n activities. Each scans the unscheduled activities
and checks the eligible ones against profiles of O(n) steps, so the scheme takes O(n³ R + m)
time for R resources and m precedences. Computing the priorities takes the time the serial
scheme's page gives, plus O(n log n) to sort them.

## Outcomes and errors

The scheme accepts classical RCPSP only: a precedence (i, j, l) must have l ≥ p_i. The
functions return an `SgsError`:

- `LagBelowDuration` names the first precedence with a smaller lag, which includes every
  negative or maximum lag;
- `ListLength`, `UnknownActivity` and `RepeatedActivity` refuse a priority list that is not a
  permutation of the activities;
- `PrecedenceCycle` comes from a `Workspace` when the precedences form a cycle, which
  classical lags allow only through activities of duration zero;
- `Cpm` wraps an error of `cpm::solve`, which `solve` and `priority_list` call: a cycle of
  precedences, a deadline below the critical path duration, or times beyond its range.

The scheme ignores the deadline while it schedules, so a schedule may finish after it. A
schedule's times stay within the builder's bound on sums of times and cannot overflow.

## Tests

- Under LFT, `crates/campion-project-scheduling/tests/fixtures/rcpsp.project` gives the
  hand-worked priority list 1, 0, 2, 3, starts 2, 0, 5 and 7 and makespan 8.
- A three-activity project shows the serial scheme leaving a resource idle for a later
  activity, for 4, where the parallel scheme starts the waiting activity at once, for 3.
- On generated RCPSP projects every rule's schedule passes the project's checker and is
  non-delay: a time-by-time sum of the loads shows that no activity fits at any earlier time
  its precedences allow.
- On small generated projects no rule's makespan is below the optimum of the brute-force
  oracle.
- With every capacity raised to the sum of its demands, every rule reaches the critical path
  duration with the earliest starts.
- A chain of activities of duration zero releases its successor at the same time, ahead of a
  lower-priority competitor.
- A priority list that is not a permutation, a maximum lag and a cycle of zero lags give their
  errors.
- A counting-allocator test shows that a warm `Workspace`, with its profiles, schedules
  priority lists again without allocating.

## Command line

```sh
cargo run --release -p campion-cli -- project rcpsp crates/campion-project-scheduling/tests/fixtures/rcpsp.project --algorithm parallel-sgs
```

```text
status: Feasible
cost: 8
assignment: 2 0 5 7
lower bound: 6
```

`campion project rcpsp` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, or a PSPLIB single-mode file
if the name ends in `.sm`. Either may be compressed as `.gz`, `.xz` or `.zst`. `--rule` is
`lft`, `lst`, `mts` or `grpw`, `lft` by default. The status is `Optimal` when the makespan
meets the lower bound and `Feasible` when a gap remains. The `cost` line gives the makespan,
the `assignment` line each activity's start in file order, and the `lower bound` line max(LB0,
LB1) of `campion_project_scheduling::lower_bounds`: the critical path duration and, over the
resources, the demanded energy divided by the capacity and rounded up.

`--json` prints the run record instead of the summary, with the rule in the solver's
configuration, and `--help` lists the exit codes. A deadline below max(LB0, LB1) makes the
project infeasible, with exit code 3, and a schedule that misses a later deadline leaves the
status unknown. A file that cannot be read, a project that is not classical RCPSP and a cycle
of precedences print an error and exit with code 1. `statistics.nodes` is zero.

## Rust

Use `Heuristic::Parallel(Rule::Lft).solve(&project)` from `campion_project_scheduling`
to get the same deadline and optimality checks as the command line.
The direct call below returns the schedule.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_project_scheduling::parallel_sgs::{self, Rule, Workspace};
use campion_project_scheduling::Project;

let mut builder = Project::builder();
let crane = builder.add_resource(1)?;
let lift = builder.add_activity(3)?;
let place = builder.add_activity(2)?;
let inspect = builder.add_activity(1)?;
builder.set_demand(lift, crane, 1)?;
builder.set_demand(place, crane, 1)?;
builder.add_precedence(lift, inspect, 3)?;
let project = builder.build()?;

let schedule = parallel_sgs::solve(&project, Rule::Lft)?;
assert_eq!((schedule.starts.as_slice(), schedule.makespan), (&[0, 3, 3][..], 5));
let solution = Solution::new(schedule.starts, schedule.makespan).unwrap();
assert_eq!(project.check(&solution), Ok(()));

let mut workspace = Workspace::new();
workspace.schedule(&project, &[place, lift, inspect])?;
assert_eq!(workspace.starts(), [2, 0, 5]);
```

## Python

`campion.project_scheduling.parallel_sgs` takes a `Project` and a rule, `"lft"` by
default, or `"lst"`, `"mts"` or `"grpw"`. This is the command line's fixture:

```python
from campion import project_scheduling

project = project_scheduling.read_project("crates/campion-project-scheduling/tests/fixtures/rcpsp.project")

schedule = project_scheduling.parallel_sgs(project, "lft")
print(schedule.starts, schedule.makespan, schedule.lower_bound)
```

```text
[2 0 5 7] 8 6
```

A project is built with `project_scheduling.ProjectBuilder` or read with `read_project`
or `read_psplib`, which unlike the command line read uncompressed files only. The result's
`starts` is a read-only NumPy `int64` array in activity order, and `makespan` and
`lower_bound`, max(LB0, LB1), are `int`s; all match Rust's exactly. The deadline is ignored
while scheduling, as on the command line, but one below the critical path duration raises
`ValueError`, as do a project that is not classical RCPSP and everything else that Rust
refuses. Python has no checker, so to check a result, use Rust's. The solve releases the
GIL and runs to completion.
An unknown rule raises `ValueError` too.

## C++

`campion::project_scheduling::parallel_sgs` takes a `project_scheduling::Project` and a
`Rule`: `Lft`, `Lst`, `Mts` or `Grpw`. This is the command line's fixture:

```cpp
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/SgsSchedule.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-project-scheduling/tests/fixtures/rcpsp.project */;
auto project = project_scheduling::Project::read(bytes).ok().value();

auto schedule = project_scheduling::parallel_sgs(*project, project_scheduling::Rule::Lft).ok().value();
// schedule->starts() holds 2, 0, 5 and 7, makespan() is 8 and lower_bound() 6.
```

A project is built with `project_scheduling::ProjectBuilder`, whose ids are `size_t`
values counting from zero, or read from a file's bytes with `Project::read` or
`Project::read_psplib`, which unlike the command line read uncompressed files only. The
result's `starts` is a span of `int64_t` in activity order, and `makespan` and
`lower_bound`, max(LB0, LB1), are `int64_t`; all match Rust's exactly. The deadline is
ignored while scheduling, as on the command line, but one below the critical path duration
gives `SolveError::DeadlineBelowDuration`, and a project that is not classical RCPSP
`SolveError::NotClassical`. The builder reports what it refuses as a `BuildError`. C++ has
no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/project-parallel-sgs.toml` holds the three projects of the serial scheme's
manifest, from `campion_project_scheduling::generators::resource_constrained`, of 30, 120 and
1,000 activities on four resources, with plain finish-to-start precedences. The optima are
unknown, so each entry records as `best_bound` the makespan of multipass at the commit that
added the manifest. The manifest test solves each project again under LFT, checks the schedule
and compares it with the run record. An entry's `rule` option chooses another rule. Results
are not committed.

These figures were measured at commit `aef9ea08` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-parallel-sgs.toml > target/project-parallel-sgs.jsonl
```

| Instance | Activities | Makespan | Lower bound | `best_bound` | Microseconds |
|---|---:|---:|---:|---:|---:|
| `resource-constrained-30-1.project` | 30 | 102 | 75 | 95 | 198.541 |
| `resource-constrained-120-1.project` | 120 | 279 | 247 | 269 | 189.500 |
| `resource-constrained-1000-1.project` | 1,000 | 1,879 | 1,786 | 1,877 | 5,212.833 |

All three runs finished with a feasible schedule and no contradiction. LFT alone is within 8%
of multipass, and within 0.1% on the largest project.

## References

- R. Kolisch, Serial and parallel resource-constrained project scheduling methods revisited:
  Theory and computation, European Journal of Operational Research 90(2), 1996: the parallel
  scheme generates non-delay schedules, which may miss every optimum.
- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the schemes and the priority rules.
