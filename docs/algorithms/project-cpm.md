# The critical path method

Maturity: preview. The module is `campion_project_scheduling::cpm`, and its id in run
records and `algorithms.toml` is `project.cpm`. The facade reaches it as
`campion::project_scheduling::cpm` with the default `project-scheduling` feature. Its α|β|γ
class is PS∞|temp, acyclic|Cmax: no resources, minimum lags of either sign in an acyclic
network, and the project duration.
Python reaches it as `campion.project_scheduling.cpm`, and C++ as
`campion::project_scheduling::cpm`.

## What it does

The critical path method analyses the time of a project, ignoring its resources. Given a
`campion_project_scheduling::Project`, `cpm::solve` returns an `Analysis`:

- the project duration, the least makespan of any schedule that meets every lag;
- each activity's earliest start, the earliest it can start in such a schedule;
- each activity's latest start, the latest it can start in a schedule that finishes by the
  horizon: the project's deadline if it has one, and otherwise the duration;
- each activity's slack, its latest start minus its earliest start, which is zero for a
  critical activity when there is no deadline;
- a critical path, a chain of tight lags whose length is the duration.

A precedence (i, j, l) means S_j ≥ S_i + l, for a lag l of either sign, and every start is
at least 0. A plain finish-to-start precedence from an activity of duration p has lag p.
CPM accepts any lag network whose precedences form no cycle, whatever the signs of the
lags. A maximum lag d from i to j is the precedence (j, i, −d), which usually closes a
cycle, so projects with maximum lags belong to the simple temporal network solver, `stn`.

## The algorithm

1. The earliest starts are longest paths from a source with an arc of weight zero to every
   activity, over the network of the precedences weighted by their lags.
   `campion_path_search::dag_paths::longest_paths` finds them in topological order, or
   returns a cycle.
2. The duration is the largest earliest finish, or 0 for a project with no activities.
3. A deadline below the duration is an error. Otherwise the horizon is the deadline, or the
   duration if there is none.
4. The tail of an activity is the longest path from it to a sink, with an arc from each
   activity to the sink weighted by its duration. The same search over the reversed network,
   from the sink, finds the tails, and each latest start is the horizon minus the tail.
5. The critical path follows the parents of the first search back from the activity of
   lowest id among those that finish last.

Both searches take O(n + m) time for n activities and m precedences.

The latest starts form a schedule too: they meet every lag, because each tail is at least a
lag plus the tail after it, and finish by the horizon, because each tail is at least the
activity's duration. No schedule that finishes by the horizon can start an activity later,
since its tail must still fit.

## Outcomes and errors

`cpm::solve` returns the analysis, or a `CpmError`:

- `Cyclic` holds the precedences of a cycle in cycle order. Its message points to `stn`,
  which handles cyclic lag networks.
- `DeadlineBelowDuration` holds the deadline and the duration.
- `TimeRange` is a project whose durations and lags fit the builder's range but not the
  longest-path search's [range rule](path-search-dag-paths.md#range): four times one more
  than the activity count, rounded up to a power of two, times the largest duration or lag
  magnitude must stay below `i64::MAX`. A single activity of duration 2⁶² is refused.
- `TooLarge` is a project with too many activities or precedences for a `campion-graph`
  digraph.

The duration, starts and slacks are functions of the project, so permuting the activities
or the precedences permutes them along and changes nothing else. The critical path can
change among tight lags with the order of the precedences.

## Checking a result

`Project::check_cpm` confirms an analysis from the project alone and shares no code with the solve.
It requires, in this order:

1. A start and a slack per activity.
2. Earliest starts that start at 0 or later, finish by the duration and meet every lag.
3. A critical path for a project with activities and none without. It starts with an
   activity at time 0, each precedence leaves the activity the chain has reached and is
   tight under the earliest starts, and its last activity finishes at the duration. Without
   activities, the duration is 0.
4. Tight lags joining every activity to one that starts at 0.
5. A deadline, if any, of at least the duration.
6. Latest starts that finish by the horizon and meet every lag.
7. Tight lags joining every activity to one that finishes at the horizon.
8. Slacks equal to the latest minus the earliest starts.

Steps 2 and 3 prove the duration optimal: the earliest starts achieve it, and every schedule
starts the chain's activities at least as late, since each lag along it is tight. Step 4
makes each earliest start the length of a path from time 0, so with step 2 it is the
longest, and steps 6 and 7 do the same for the latest starts from the horizon. The check
computes in `i128`, so no claimed value can overflow it. Tests show it rejecting tampered
starts, slacks and chains.

## Tests

- The textbook project of `crates/campion-project-scheduling/tests/fixtures/textbook.project`
  matches hand-computed starts, slacks and critical path, with and without a deadline.
- On generated projects the duration agrees with `campion_path_search::bellman_ford`, and
  every analysis passes the check.
- A property test shows that adding the activities in another order leaves the duration and
  the slacks unchanged.
- A cyclic network, a deadline below the duration and a duration beyond the range give their
  errors, an acyclic network with negative lags is accepted, and a single activity of
  duration 5 has duration 5 and a critical path that checks.

## Command line

```sh
cargo run --release -p campion-cli -- project cpm crates/campion-project-scheduling/tests/fixtures/textbook.project
```

```text
status: Optimal
cost: 9
assignment: 0 0 3 3 7 6
```

`campion project cpm` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.project`. The `cost` line gives the duration and the
`assignment` line each activity's earliest start in file order. They meet every lag and the
deadline, but not the resources, which CPM ignores.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes. A
deadline below the duration makes the project infeasible, with exit code 3. A file that
cannot be read, a cyclic lag network and times beyond the range print an error and exit
with code 1. `statistics.nodes` is zero. The run record has no place for the latest starts,
the slacks or the critical path, which the library returns.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`project-scheduling` feature.

```rust
use campion_project_scheduling::cpm::{self, CriticalPath};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project};

let mut builder = Project::builder();
let design = builder.add_activity(3)?;
let order = builder.add_activity(1)?;
let build = builder.add_activity(4)?;
builder.add_precedence(design, build, 3)?;
builder.add_precedence(order, build, 1)?;
builder.set_deadline(9)?;
let project = builder.build()?;

let analysis = cpm::solve(&project)?;
assert_eq!(analysis.duration, 7);
assert_eq!(analysis.earliest_starts, [0, 0, 3]);
assert_eq!(analysis.latest_starts, [2, 4, 5]);
assert_eq!(analysis.slacks, [2, 4, 2]);
assert_eq!(
    analysis.critical_path,
    Some(CriticalPath { first: ActivityId::new(0), precedences: vec![PrecedenceId::new(0)] })
);
assert_eq!(project.check_cpm(&analysis), Ok(()));
```

## Python

`campion.project_scheduling.cpm` takes a `Project`, built with
`project_scheduling.ProjectBuilder` or read with `read_project`. This is the project of the
Rust example:

```python
from campion import project_scheduling

builder = project_scheduling.ProjectBuilder()
design = builder.add_activity(3)
order = builder.add_activity(1)
build = builder.add_activity(4)
builder.add_precedence(design, build, 3)
builder.add_precedence(order, build, 1)
builder.set_deadline(9)

analysis = project_scheduling.cpm(builder.build())
print(analysis.duration, analysis.earliest_starts, analysis.latest_starts, analysis.slacks)
print(analysis.critical_path.first, analysis.critical_path.precedences)
```

```text
7 [0 0 3] [2 4 5] [2 4 2]
0 [0]
```

The starts and slacks are read-only NumPy `int64` arrays in activity order, and the
`critical_path` is a `CriticalPath` whose `precedences` are a read-only `int64` array of
precedence ids, or `None` for a project without activities. All match Rust's exactly. Every
`CpmError` raises `ValueError` with Rust's message, so a cyclic network points to
`project_scheduling.stn`, and so does everything the builder refuses. Python has no
checker, so to check a result, use Rust's. The solve releases the GIL and runs to
completion.

## C++

`campion::project_scheduling::cpm` takes a `project_scheduling::Project`, built by a
`ProjectBuilder` or read from a file's bytes with `Project::read`. This is the project of
the Rust example:

```cpp
#include <campion/project_scheduling/CpmAnalysis.hpp>
#include <campion/project_scheduling/CriticalPath.hpp>
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/ProjectBuilder.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

auto builder = project_scheduling::ProjectBuilder::create();
size_t design = builder->add_activity(3).ok().value();
size_t order = builder->add_activity(1).ok().value();
size_t build = builder->add_activity(4).ok().value();
builder->add_precedence(design, build, 3);
builder->add_precedence(order, build, 1);
builder->set_deadline(9);

auto project = builder->build().ok().value();
auto analysis = project_scheduling::cpm(*project).ok().value();
// analysis->duration() is 7, earliest_starts() holds 0, 0 and 3, latest_starts() 2, 4
// and 5, and slacks() 2, 4 and 2. analysis->critical_path()->first() is 0, and its
// precedences() hold precedence 0.
```

Ids are `size_t` values counting from zero in the order of addition. The starts and slacks
are spans of `int64_t` in activity order, and `critical_path` points to a `CriticalPath`,
whose `precedences` are a span of precedence ids, or is null for a project without
activities. All match Rust's exactly. A cyclic network gives `SolveError::Cyclic`, for which
`stn` is the solver, and a deadline below the duration
`SolveError::DeadlineBelowDuration`. The builder reports what it refuses as a `BuildError`.
C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/project-cpm.toml` holds three projects from
`campion_project_scheduling::generators::precedence_only`, of 30, 300 and 3,000 activities,
with lags of either sign and no resources. The manifest test analyses each project again,
checks the analysis and compares it with the run record. Results are not committed.

These figures were measured at commit `eb5f629a` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-cpm.toml > target/project-cpm.jsonl
```

| Instance | Activities | Duration | Microseconds |
|---|---:|---:|---:|
| `precedence-only-30-1.project` | 30 | 90 | 122.292 |
| `precedence-only-300-1.project` | 300 | 157 | 106.333 |
| `precedence-only-3000-1.project` | 3,000 | 771 | 3,139.083 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known value, a regression value from the solver's own earlier run.

## References

- J. E. Kelley and M. R. Walker, Critical-path planning and scheduling, Proceedings of the
  Eastern Joint Computer Conference, 1959.
- K. Neumann, C. Schwindt and J. Zimmermann, Project Scheduling with Time Windows and Scarce
  Resources, Springer, 2nd edition 2003: generalised precedences and their longest-path
  analysis.
