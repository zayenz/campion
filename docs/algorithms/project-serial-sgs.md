# The serial schedule-generation scheme

Maturity: preview. The module is `campion_project_scheduling::serial_sgs`, and its id in run
records and `algorithms.toml` is `project.serial_sgs`, whatever the priority rule. The facade reaches it as
`campion::project_scheduling::serial_sgs` with the default `project-scheduling` feature. Its
α|β|γ class is PS|prec|Cmax: renewable resources, finish-to-start precedences and the
makespan.
Python reaches it as `campion.project_scheduling.serial_sgs`, and C++ as
`campion::project_scheduling::serial_sgs`.

## What it does

The serial schedule-generation scheme is a heuristic for the classical resource-constrained
project scheduling problem (RCPSP), which is NP-hard. Given a
`campion_project_scheduling::Project`:

- `serial_sgs::solve` orders the activities by a priority `Rule` and returns a
  `SgsSchedule` of starts in activity order and the makespan;
- `serial_sgs::activity_list` returns that order on its own;
- `serial_sgs::decode` schedules an activity list that the caller gives, in which every
  activity comes after its predecessors, as later improvement heuristics and the brute-force
  oracle do;
- `serial_sgs::Workspace` decodes lists again and again, and allocates nothing once its
  buffers have grown to the project's size.

The four rules, each with ties to the activity of lowest id, are:

| Rule | Picks first |
|---|---|
| `Lft`, latest finish time | the smallest latest start plus duration |
| `Lst`, latest start time | the smallest latest start |
| `Mts`, most total successors | the activity that precedes the most others, directly or not |
| `Grpw`, greatest rank positional weight | the largest own duration plus immediate successors' durations |

The latest starts are those of the [critical path method](project-cpm.md). The
[parallel scheme](project-parallel-sgs.md) shares the rules, `SgsSchedule` and `SgsError`, and
[multipass](project-multipass.md) keeps the best schedule of both schemes under every rule.

The scheme schedules each resource on a `campion_project_scheduling::cumulative::Profile`,
the timetable of one renewable resource: the load that placed activities put on it over time,
and the earliest start at which another activity fits. A profile is a caller-owned building
block with no allocation per call once warm and no rule that narrows time windows, which
belongs to a constraint solver.

## The algorithm

The scheme makes one stage per activity. Stage k takes the k-th activity j of the list and
computes the earliest start its precedences allow, max(0, S_i + l) over the precedences
(i, j, l) into it, all of whose activities are already scheduled. From there it moves the
start to the first time at which every resource's profile has room for j's demand over j's
whole duration, passing over the profiles until none moves it further. It then adds j to the
profiles. The schedule is active: no activity can start earlier without delaying another.

`solve` picks, at each stage, the eligible activity, one whose predecessors are all
scheduled, with the best priority. The priorities do not depend on the partial schedule, so
this equals decoding the list of `activity_list`, which a heap of the eligible activities
builds in O(n log n + m) time. Computing the priorities takes O(n + m) time for LFT, LST and
GRPW and O(n (n + m)) for MTS, which searches from each activity. Each stage scans profiles
of O(n) steps, so decoding takes O(n² R + m) time for n activities, R resources and m
precedences.

## Outcomes and errors

The scheme accepts classical RCPSP only. Lags are start-to-start, so a precedence (i, j, l)
must have l ≥ p_i, and l = p_i is a plain finish-to-start precedence. The functions return an
`SgsError`:

- `LagBelowDuration` names the first precedence with a smaller lag, which includes every
  negative or maximum lag;
- `ListLength`, `UnknownActivity` and `RepeatedActivity` refuse a list that is not a
  permutation of the activities;
- `ListBreaksPrecedence` names a precedence whose second activity the list puts first;
- `Cpm` wraps an error of `cpm::solve`, which `solve` and `activity_list` call: a cycle of
  precedences, which classical lags allow only through activities of duration zero, a
  deadline below the critical path duration, or times beyond its range.

The scheme ignores the deadline while it schedules, so a schedule may finish after it. A
schedule's times stay within the builder's bound on sums of times and cannot overflow.

## Tests

- Decoding the list 1, 0, 2, 3 of
  `crates/campion-project-scheduling/tests/fixtures/rcpsp.project` gives the hand-worked
  starts 2, 0, 5 and 7 and makespan 8, and LFT takes that order.
- A small project shows each rule's order.
- On generated RCPSP projects every rule's schedule passes the project's checker and equals
  the decoding of its list.
- With every capacity raised to the sum of its demands, every rule reaches the critical path
  duration with the earliest starts.
- A list that breaks a precedence or is not a permutation, a project with a maximum lag, one
  with a lag below its predecessor's duration and a cycle of zero lags give their errors.
- A counting-allocator test shows that a warm `Workspace`, with its profiles, decodes lists
  again without allocating.

## Command line

```sh
cargo run --release -p campion-cli -- project rcpsp crates/campion-project-scheduling/tests/fixtures/rcpsp.project --algorithm serial-sgs
```

```text
status: Feasible
cost: 8
assignment: 2 0 5 7
lower bound: 6
```

`campion project rcpsp` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, or a PSPLIB single-mode file
if the name ends in `.sm`. Either may be compressed as `.gz`, `.xz` or `.zst`. `--algorithm`
is `serial-sgs`, which is the default, and `--rule` is `lft`, `lst`, `mts` or `grpw`, `lft` by
default. The status is `Optimal` when the makespan meets the lower bound and `Feasible` when a
gap remains. The `cost` line gives the makespan, the `assignment` line each activity's start
in file order, and the `lower bound` line max(LB0, LB1) of
`campion_project_scheduling::lower_bounds`: the critical path duration and, over the
resources, the demanded energy divided by the capacity and rounded up.

`--json` prints the run record instead of the summary, with the rule in the solver's
configuration, and `--help` lists the exit codes. A deadline below max(LB0, LB1) makes the
project infeasible, with exit code 3, and a schedule that misses a later deadline leaves the
status unknown. A file that cannot be read, a project that is not classical RCPSP and a cycle
of precedences print an error and exit with code 1. `statistics.nodes` is zero.

## Rust

Use `Heuristic::Serial(Rule::Lft).solve(&project)` from `campion_project_scheduling`
to get the same deadline and optimality checks as the command line.
The direct call below returns the schedule.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_project_scheduling::serial_sgs::{self, Rule};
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

let schedule = serial_sgs::solve(&project, Rule::Lft)?;
assert_eq!((schedule.starts.as_slice(), schedule.makespan), (&[0, 3, 3][..], 5));
let solution = Solution::new(schedule.starts, schedule.makespan).unwrap();
assert_eq!(project.check(&solution), Ok(()));

let other = serial_sgs::decode(&project, &[place, lift, inspect])?;
assert_eq!(other.starts, [2, 0, 5]);
```

## Python

`campion.project_scheduling.serial_sgs` takes a `Project` and a rule, `"lft"` by
default, or `"lst"`, `"mts"` or `"grpw"`. This is the command line's fixture:

```python
from campion import project_scheduling

project = project_scheduling.read_project("crates/campion-project-scheduling/tests/fixtures/rcpsp.project")

schedule = project_scheduling.serial_sgs(project, "lft")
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

`campion::project_scheduling::serial_sgs` takes a `project_scheduling::Project` and a
`Rule`: `Lft`, `Lst`, `Mts` or `Grpw`. This is the command line's fixture:

```cpp
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/SgsSchedule.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-project-scheduling/tests/fixtures/rcpsp.project */;
auto project = project_scheduling::Project::read(bytes).ok().value();

auto schedule = project_scheduling::serial_sgs(*project, project_scheduling::Rule::Lft).ok().value();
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

The timetable of one resource is a `project_scheduling::Profile`, a caller-owned workspace
with `add`, `load_at`, `earliest_fit` and `fits` as in Rust. It refuses negative durations
and demands, starts and durations above 2^61 in magnitude, and demands that add up past
`INT64_MAX`, as a `ProfileError`, so that no sum overflows. `earliest_fit` gives no value
when the demand is above the capacity.

## Benchmarks

`benchmarks/project-serial-sgs.toml` holds three projects from
`campion_project_scheduling::generators::resource_constrained`, of 30, 120 and 1,000
activities on four resources, with plain finish-to-start precedences. The optima are
unknown, so each entry records as `best_bound` the smallest makespan of the four rules at
the commit that added the manifest. The manifest test solves each project again under LFT,
checks the schedule and compares it with the run record. An entry's `rule` option chooses
another rule. Results are not committed.

These figures were measured at commit `aef9ea08` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-serial-sgs.toml > target/project-serial-sgs.jsonl
```

| Instance | Activities | Makespan | Lower bound | `best_bound` | Microseconds |
|---|---:|---:|---:|---:|---:|
| `resource-constrained-30-1.project` | 30 | 101 | 75 | 96 | 2,694.125 |
| `resource-constrained-120-1.project` | 120 | 284 | 247 | 274 | 115.375 |
| `resource-constrained-1000-1.project` | 1,000 | 1,917 | 1,786 | 1,886 | 1,623.209 |

All three runs finished with a feasible schedule and no contradiction. LFT alone is 1.6 to 5.2%
above the best of the four rules.

## References

- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the schemes and the priority rules.
- R. Kolisch, Serial and parallel resource-constrained project scheduling methods
  revisited: Theory and computation, European Journal of Operational Research 90(2), 1996:
  the serial scheme generates active schedules.
