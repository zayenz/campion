# Multipass

Maturity: preview. The module is `campion_project_scheduling::multipass`, and its id in run
records and `algorithms.toml` is `project.multipass`. The facade reaches it as
`campion::project_scheduling::multipass` with the default `project-scheduling` feature. Its
α|β|γ class is PS|prec|Cmax: renewable resources, finish-to-start precedences and the
makespan.
Python reaches it as `campion.project_scheduling.multipass`, and C++ as
`campion::project_scheduling::multipass`.

## What it does

Multipass is a heuristic for the classical resource-constrained project scheduling problem
(RCPSP). `multipass::solve` runs the [serial](project-serial-sgs.md) and the
[parallel](project-parallel-sgs.md) schedule-generation schemes under each of the four
priority rules, LFT, LST, MTS and GRPW, and returns a `MultipassSchedule`: the `SgsSchedule` of
least makespan, with the `Scheme` and `Rule` of the pass that built it. Its makespan is never
above that of any single pass.

Multipass is deterministic. Among passes of equal makespan it keeps the first in the order of
`Scheme::ALL` and then `Rule::ALL`: serial under LFT, LST, MTS and GRPW, then parallel under
the same rules.

## The algorithm

Multipass checks that the project is classical RCPSP and computes its critical path analysis
once, for the latest starts that LFT and LST read. For each pass it builds the rule's order,
the serial scheme's precedence-feasible activity list or the parallel scheme's priority list,
and runs the scheme on one workspace per scheme, kept across the rules. It takes the time of
the eight passes, O(n³ R + m) for n activities, R resources and m precedences, which the
parallel passes dominate.

## Outcomes and errors

Multipass accepts what the schemes accept and returns their `SgsError`: `LagBelowDuration` for
a precedence (i, j, l) with l < p_i, which includes every negative or maximum lag, and `Cpm`
for an error of `cpm::solve`, a cycle of precedences, a deadline below the critical path
duration, or times beyond its range. It ignores the deadline while it schedules, as the
schemes do.

## Tests

- On generated RCPSP projects the schedule passes the project's checker, its makespan is the
  least of the eight passes, and its scheme and rule are those of the first pass with that
  makespan.
- On small generated projects its makespan is never below the optimum of the brute-force
  oracle.
- On a project where serial LFT gives 5, multipass finds serial LST's optimum of 4.
- With every capacity raised to the sum of its demands, it reaches the critical path duration
  on the first pass, serial LFT.
- A lag below its predecessor's duration is refused.

## Command line

```sh
cargo run --release -p campion-cli -- project rcpsp crates/campion-project-scheduling/tests/fixtures/rcpsp.project --algorithm multipass
```

```text
status: Feasible
cost: 8
assignment: 2 0 5 7
lower bound: 6
```

`campion project rcpsp` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, or a PSPLIB single-mode file
if the name ends in `.sm`. Either may be compressed as `.gz`, `.xz` or `.zst`. Multipass tries
every rule, so it ignores `--rule`. The status is `Optimal` when the makespan meets the lower
bound and `Feasible` when a gap remains. The `cost` line gives the makespan, the `assignment`
line each activity's start in file order, and the `lower bound` line max(LB0, LB1) of
`campion_project_scheduling::lower_bounds`: the critical path duration and, over the
resources, the demanded energy divided by the capacity and rounded up.

`--json` prints the run record instead of the summary. The solver's configuration is empty,
and the record has no place for the scheme and rule of the best pass, which the library
returns. A deadline below max(LB0, LB1) makes the project infeasible, with exit code 3, and a
schedule that misses a later deadline leaves the status unknown. A file that cannot be read, a
project that is not classical RCPSP and a cycle of precedences print an error and exit with
code 1. `statistics.nodes` is zero.

## Rust

Use `Heuristic::Multipass.solve(&project)` from `campion_project_scheduling`
to get the same deadline and optimality checks as the command line.
The direct call below returns the schedule.

```rust
use campion_project_scheduling::multipass::{self, Scheme};
use campion_project_scheduling::serial_sgs::Rule;
use campion_project_scheduling::Project;

let mut builder = Project::builder();
let crane = builder.add_resource(2)?;
let lift = builder.add_activity(1)?;
let place = builder.add_activity(1)?;
let weld = builder.add_activity(3)?;
builder.set_demand(lift, crane, 1)?;
builder.set_demand(place, crane, 2)?;
builder.set_demand(weld, crane, 1)?;
builder.add_precedence(lift, place, 1)?;
let project = builder.build()?;

let best = multipass::solve(&project)?;
assert_eq!(best.schedule.makespan, 4);
assert_eq!((best.scheme, best.rule), (Scheme::Serial, Rule::Lst));
```

## Python

`campion.project_scheduling.multipass` takes a `Project`. This is the command line's
PSPLIB fixture:

```python
from campion import project_scheduling

project = project_scheduling.read_psplib("crates/campion-project-scheduling/tests/fixtures/small.sm")

best = project_scheduling.multipass(project)
print(best.starts, best.makespan, best.lower_bound, best.scheme, best.rule)
```

```text
[0 2 0 6 2 9] 9 7 serial lft
```

The result is a `MultipassSchedule`, whose `scheme`, `"serial"` or `"parallel"`, and `rule`
name the pass that built the schedule, which the run record has no place for.
A project is built with `project_scheduling.ProjectBuilder` or read with `read_project`
or `read_psplib`, which unlike the command line read uncompressed files only. The result's
`starts` is a read-only NumPy `int64` array in activity order, and `makespan` and
`lower_bound`, max(LB0, LB1), are `int`s; all match Rust's exactly. The deadline is ignored
while scheduling, as on the command line, but one below the critical path duration raises
`ValueError`, as do a project that is not classical RCPSP and everything else that Rust
refuses. Python has no checker, so to check a result, use Rust's. The solve releases the
GIL and runs to completion.

## C++

`campion::project_scheduling::multipass` takes a `project_scheduling::Project`. This is the
command line's PSPLIB fixture:

```cpp
#include <campion/project_scheduling/MultipassSchedule.hpp>
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-project-scheduling/tests/fixtures/small.sm */;
auto project = project_scheduling::Project::read_psplib(bytes).ok().value();

auto best = project_scheduling::multipass(*project).ok().value();
// best->starts() holds 0, 2, 0, 6, 2 and 9, makespan() is 9, lower_bound() 7, scheme()
// Scheme::Serial and rule() Rule::Lft.
```

The result is a `MultipassSchedule`, whose `scheme` and `rule` name the pass that built the
schedule, which the run record has no place for.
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

`benchmarks/project-multipass.toml` holds the three projects of the serial scheme's manifest,
from `campion_project_scheduling::generators::resource_constrained`, of 30, 120 and 1,000
activities on four resources, with plain finish-to-start precedences. The optima are unknown,
so each entry records as a regression value the makespan of multipass at the commit that
added the manifest, which is below the serial scheme's best on all three. The manifest test solves each
project again, checks the schedule and compares it with the run record. Results are not
committed.

`benchmarks/project-multipass-j30.toml` holds the 480 instances of PSPLIB's j30 set, 30 jobs
on four resources, each with its proven optimum. PSPLIB states no licence, so `campion-bench`
fetches the set's archive into its cache and takes each instance from it; nothing is
committed. A makespan above the optimum is a gap, and only one below it would contradict the
manifest.

These figures were measured at commit `aef9ea08` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-multipass.toml > target/project-multipass.jsonl
just bench benchmarks/project-multipass-j30.toml > target/project-multipass-j30.jsonl
```

| Instance | Activities | Makespan | Lower bound | Regression value | Microseconds |
|---|---:|---:|---:|---:|---:|
| `resource-constrained-30-1.project` | 30 | 95 | 75 | 95 | 426.166 |
| `resource-constrained-120-1.project` | 120 | 269 | 247 | 269 | 1,645.500 |
| `resource-constrained-1000-1.project` | 1,000 | 1,877 | 1,786 | 1,877 | 26,096.500 |

On j30, multipass reaches the optimum on 302 of the 480 instances. Its makespan is on average
2.15% above the optimum and at most 16.67% above it. A solve takes 178 microseconds on
average and at most 5.1 milliseconds. All 483 runs finished with a feasible schedule and no
contradiction.

## References

- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the schemes, the priority rules and multi-pass methods.
- R. Kolisch, Serial and parallel resource-constrained project scheduling methods revisited:
  Theory and computation, European Journal of Operational Research 90(2), 1996: the schemes
  generate active and non-delay schedules.
