# Simple temporal networks

Maturity: preview. The module is `campion_project_scheduling::stn`, and its id in run
records and `algorithms.toml` is `project.stn`. The facade reaches it as
`campion::project_scheduling::stn` with the default `project-scheduling` feature. Its α|β|γ
class is PS∞|temp|ΣS_j: no resources, minimum and maximum lags, and the sum of the earliest
starts.
Python reaches it as `campion.project_scheduling.stn`, and C++ as
`campion::project_scheduling::stn`.

## What it does

A simple temporal network asks whether a project's minimum and maximum lags admit a
schedule, ignoring its resources. Given a `campion_project_scheduling::Project`,
`stn::solve` returns a `Consistency`:

- `Consistent` with an `Analysis`: each activity's earliest start, the sum of the earliest
  starts, and on request the minimal network;
- `Inconsistent` with a cycle of precedences whose lags have a positive total, which no
  schedule can meet.

A precedence (i, j, l) means S_j ≥ S_i + l, for a lag l of either sign, and every start is
at least 0. A maximum lag d from i to j is the precedence (j, i, −d), so maximum lags close
cycles, which the critical path method (`cpm`) refuses and this solver accepts.

The minimal network gives, for each ordered pair of activities (i, j), the tightest lag that
the precedences imply: every schedule has S_j − S_i at least the length of a longest path of
lags from i to j. A pair that no path joins has no implied lag. The lags from j to i bound
S_j − S_i from above, so the two together are the window that the network leaves the pair.
`Options { minimal_network: true }` asks for it. It is a flag on the one solver, not a
solver of its own.

## The algorithm

1. A time origin joins every activity with an arc of weight zero, which says S_j ≥ 0. The
   earliest starts are then the longest paths from the origin, and a schedule exists if and
   only if no cycle of lags has a positive total. The origin reaches every activity, so a
   positive cycle is found in whichever component it lies, joined to the rest or not.
2. `campion_path_search::bellman_ford::shortest_paths` runs from the origin over the negated
   lags, where a longest path is a shortest one and a positive cycle a negative one. No arc
   enters the origin, so the negative cycle it may return is a cycle of the project's
   precedences, and maps back to them edge for edge.
3. A deadline below the duration, the largest earliest finish, is an error, since the
   earliest starts are the earliest.
4. On request, `campion_path_search::floyd_warshall::shortest_paths` runs over the same
   negated lags, and the minimal network is the negated distances between activities. The
   origin adds no path between two activities, because no arc enters it.

Bellman-Ford takes O(nm) time for n activities and m precedences, and Floyd-Warshall
O(n³ + m) time with two (n + 1) × (n + 1) matrices.

## Outcomes and errors

`stn::solve` returns the `Consistency`, or an `StnError`:

- `DeadlineBelowDuration` holds the deadline and the earliest duration, when the lags are
  consistent but no schedule meets the deadline.
- `TimeRange` is a project whose lags fit the builder's range but not the path searches'
  [range rule](path-search-bellman-ford.md#range): four times one more than the activity
  count, rounded up to a power of two, times the largest lag magnitude must stay below
  `i64::MAX`.
  The minimal network needs that factor twice, as Floyd-Warshall's
  [all-pairs rule](path-search-floyd-warshall.md#range) says.
- `StartSumOverflow` is a sum of earliest starts that reaches `i64::MAX`.
- `TooLarge` is a project with too many activities or precedences for a `campion-graph`
  digraph, or a minimal network that does not fit in memory.

The earliest starts, their sum, the minimal network and whether the project is consistent
are functions of the project. The cycle found can change with the order of the precedences.

## Checking a result

`Project::check_stn` confirms a `Consistency` from the project alone and shares no code with the
solve. For a consistent project it requires, in this order:

1. A start per activity.
2. Earliest starts at 0 or later that meet every lag.
3. Tight lags joining every activity to one that starts at 0.
4. Earliest finishes by the deadline, if there is one.
5. A start sum equal to the sum of the earliest starts.
6. If there is a minimal network, n × n lags, and for each activity i: lag 0 from i to
   itself; for every precedence (a, b, l) whose a has a lag from i, a lag from i to b of at
   least that lag plus l; and tight lags joining each activity that has a lag from i back to
   i.

Step 2 makes the earliest starts a schedule, and step 3 makes each the length of a path of
lags from time 0, which every schedule must allow, so each is the least. A feasible schedule
that starts an activity later fails step 3. Step 6 proves each row of the minimal network
the longest path lengths from its activity the same way, and each missing lag one that no
path gives.

For an inconsistent project it requires a cycle of at least one precedence, each existing
and leaving the activity where the one before it ends, the last ending where the first
starts, whose lags total more than zero. Adding the cycle's inequalities then gives 0 > 0,
so no schedule exists. The check computes in `i128`, so no claimed value can overflow it.
Tests show it rejecting a feasible but later schedule, a broken lag, a wrong sum, tampered
minimal-network lags and broken, open or non-positive cycles.

## Tests

- A hand-computed window network matches its earliest starts and minimal network, and a pair
  that no path joins has no implied lag.
- On generated precedence-only projects the earliest starts agree with `cpm`.
- Contradictory lags give a checked positive cycle, also when the cycle lies in a component
  joined to nothing else.
- On generated projects with maximum lags every answer checks, and the minimal network
  agrees with `campion_path_search::bellman_ford` run from every activity.
- A deadline below the earliest duration and lags beyond the range give their errors, and a
  project without activities is consistent.

## Command line

```sh
cargo run --release -p campion-cli -- project stn crates/campion-project-scheduling/tests/fixtures/small.sch --minimal-network
```

```text
status: Feasible
summary: 19
assignment: 0 0 4 6 9
minimal network: 0 0 4 6 9; -inf 0 4 6 9; -inf -6 0 2 5; -inf -inf -inf 0 3; -inf -inf -inf -inf 0
```

`campion project stn` reads an RCPSP/max file in the ProGen/max layout when the file ends in
`.sch`, and otherwise Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies. Either may be compressed
as `.gz`, `.xz` or `.zst`. The `summary` line gives the sum of the earliest starts and the
`assignment` line each activity's earliest start in file order. They meet every lag and the
deadline, but not the resources, which this solver ignores.

`--minimal-network` adds a `minimal network` line with one row per activity, separated by
semicolons: entry j of row i is the implied lag from activity i to activity j, and `-inf`
where no path of lags joins them. Without it the line is left out.

`--json` prints the run record instead of the summary. Its certificate is an object with
`earliest_starts`, and with `minimal_network` as a list of rows when it was asked for, with
`null` where no lag is implied. The solver configuration holds `minimal_network`, `true` or
`false`. `--help` lists the exit codes. The start sum is a summary, so a consistent network
records the status feasible, without a bound. A positive cycle of lags, or a deadline below the
earliest duration, makes the project infeasible, with exit code 3, and the run record has no
place for the cycle, which the library returns. A file that cannot be read, times beyond the
range and a start sum that overflows print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`project-scheduling` feature.

```rust
use campion_project_scheduling::stn::{self, Consistency, Options};
use campion_project_scheduling::Project;

let mut builder = Project::builder();
let pour = builder.add_activity(2)?;
let strip = builder.add_activity(1)?;
// The formwork comes off at least 3 and at most 5 after the pour starts.
builder.add_precedence(pour, strip, 3)?;
builder.add_maximum_lag(pour, strip, 5)?;
let project = builder.build()?;

let consistency = stn::solve(&project, Options { minimal_network: true })?;
let Consistency::Consistent(analysis) = &consistency else {
    panic!("the window from 3 to 5 is open");
};
assert_eq!(analysis.earliest_starts, [0, 3]);
assert_eq!(analysis.start_sum, 3);
let network = analysis.minimal_network.as_ref().unwrap();
assert_eq!(network.lag(pour, strip), Some(3));
assert_eq!(network.lag(strip, pour), Some(-5));
assert_eq!(project.check_stn(&consistency), Ok(()));
```

## Python

`campion.project_scheduling.stn` takes a `Project`, built with
`project_scheduling.ProjectBuilder` or read with `read_project` or `read_rcpsp_max`, and
`minimal_network=True` to ask for the minimal network. This is the consistent project of the
Rust example:

```python
from campion import project_scheduling

builder = project_scheduling.ProjectBuilder()
pour = builder.add_activity(2)
strip = builder.add_activity(1)
builder.add_precedence(pour, strip, 3)
builder.add_maximum_lag(pour, strip, 5)

analysis = project_scheduling.stn(builder.build(), minimal_network=True)
print(analysis.earliest_starts, analysis.start_sum)
print(analysis.minimal_network)
```

```text
[0 3] 3
[[ 0  3]
 [-5  0]]
```

A consistent project gives a `StnAnalysis`, whose `earliest_starts` is a read-only NumPy
`int64` array and whose `minimal_network` is a read-only n × n `int64` array, with
`-campion.graph.INF` where the precedences imply no lag, or `None` unless asked for. An
inconsistent project gives a `PositiveCycle`, whose `precedences` are a read-only `int64`
array of precedence ids in cycle order. Both match Rust's exactly. Every `StnError` raises
`ValueError` with Rust's message, and so does everything the builder refuses. Python has no
checker, so to check a result, use Rust's. The solve releases the GIL and runs to
completion.

## C++

`campion::project_scheduling::stn` takes a `project_scheduling::Project`, built by a
`ProjectBuilder` or read from a file's bytes with `Project::read` or
`Project::read_rcpsp_max`, and whether to find the minimal network. This is the consistent
project of the Rust example:

```cpp
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/ProjectBuilder.hpp>
#include <campion/project_scheduling/StnOutcome.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

auto builder = project_scheduling::ProjectBuilder::create();
size_t pour = builder->add_activity(2).ok().value();
size_t strip = builder->add_activity(1).ok().value();
builder->add_precedence(pour, strip, 3);
builder->add_maximum_lag(pour, strip, 5);

auto project = builder->build().ok().value();
auto outcome = project_scheduling::stn(*project, true).ok().value();
// outcome->status() is StnStatus::Consistent, earliest_starts() holds 0 and 3,
// start_sum() is 3, and minimal_network() holds 0, 3, -5 and 0.
```

After `StnStatus::Consistent`, `earliest_starts` is a span of `int64_t` in activity order,
and `minimal_network` the n × n implied lags row by row, the lag from i to j at i · n + j,
with `-campion::graph::INF` where the precedences imply none, or empty unless asked for.
After `StnStatus::Inconsistent`, only `cycle` has meaning: a span of precedence ids in cycle
order whose lags have a positive total. Both match Rust's exactly. Every `StnError` gives
the `SolveError` of the same name. The builder reports what it refuses as a `BuildError`.
C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/project-stn.toml` holds three projects from
`campion_project_scheduling::generators::maximum_lags`, of 30, 300 and 3,000 activities,
with minimum lags of either sign, maximum lags that close cycles, and no resources. Every
project is consistent, because the generator draws each maximum lag to leave room in the
earliest schedule of the minimum lags. The manifest measures the default mode, without the
minimal network. Its test solves each project again, checks the answer and compares it with
the run record. Results are not committed.

These figures were measured at commit `eb5f629a` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-stn.toml > target/project-stn.jsonl
```

| Instance | Activities | Sum of starts | Microseconds |
|---|---:|---:|---:|
| `maximum-lags-30-1.project` | 30 | 845 | 68.542 |
| `maximum-lags-300-1.project` | 300 | 14,090 | 63.000 |
| `maximum-lags-3000-1.project` | 3,000 | 995,827 | 2,851.584 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known value, a regression value from the solver's own earlier run.

## References

- R. Dechter, I. Meiri and J. Pearl, Temporal constraint networks, Artificial Intelligence
  49, 1991: simple temporal networks, their consistency and their minimal network.
- K. Neumann, C. Schwindt and J. Zimmermann, Project Scheduling with Time Windows and Scarce
  Resources, Springer, 2nd edition 2003: generalised precedences and positive cycles.
