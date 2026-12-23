# Forward-backward improvement

Maturity: preview. The module is `campion_project_scheduling::forward_backward`, and its id in
run records and `algorithms.toml` is `project.forward_backward`. The facade reaches it as
`campion::project_scheduling::forward_backward` with the default `project-scheduling` feature.
Its α|β|γ class is PS|prec|Cmax: renewable resources, finish-to-start precedences and the
makespan.
Python reaches it as `campion.project_scheduling.forward_backward`, and C++ as
`campion::project_scheduling::forward_backward`.

## What it does

Forward-backward improvement is a heuristic for the classical resource-constrained project
scheduling problem (RCPSP). It shortens a schedule by double justification, repeated while
that helps:

- `forward_backward::improve` takes the starts of a schedule and returns an `SgsSchedule` that
  is never longer, if the starts meet the precedences and the capacities, and that meets them
  whatever the starts;
- `forward_backward::solve` improves the best schedule of [multipass](project-multipass.md).

Both are deterministic. The run records of every RCPSP heuristic, the
[serial](project-serial-sgs.md) and [parallel](project-parallel-sgs.md) schemes, multipass and
forward-backward, carry max(LB0, LB1) of `campion_project_scheduling::lower_bounds` as their
lower bound. LB0 is the critical path duration, and LB1 the largest, over the resources, of the
demanded energy, the sum of demand times duration, divided by the capacity and rounded up.

## The algorithm

Justifying a schedule to the right takes its activities from the latest finish to the earliest
and starts each as late as the precedences and the resources allow, given those already moved,
without passing the makespan. Justifying it to the left then takes them from the earliest start
to the latest and starts each as early as possible. Neither step lengthens the schedule: an
activity can always stay where it was, given those moved before it.

Both steps are the [serial scheme](project-serial-sgs.md). The right step runs on the reversed
project, in which time runs backwards from the makespan and each precedence (i, j, l) becomes
(j, i, l + p_j − p_i), classical again. Each step's activity list is the other step's
activities from the latest finish to the earliest, ties to the lowest id among the activities
whose predecessors are all listed. A round of both steps repeats until it no longer shortens
the schedule, and the shortest schedule is returned. Each round decodes two lists in
O(n² R + m) time for n activities, R resources and m precedences, and there are at most as
many rounds as the first makespan minus the critical path duration, plus two.

## Outcomes and errors

Forward-backward accepts what the schemes accept and returns their `SgsError`:
`LagBelowDuration` for a precedence (i, j, l) with l < p_i, which includes every negative or
maximum lag. `improve` refuses starts that are not one per activity as `ScheduleLength`, and a
cycle of precedences, which classical lags allow only through activities of duration zero, as
`PrecedenceCycle`. `solve` returns the errors of `multipass::solve`, among them `Cpm` for a
cycle, a deadline below the critical path duration or times beyond its range. It ignores the
deadline while it schedules, as the schemes do.

## Tests

- On generated RCPSP projects, improving the multipass schedule and the schedule of each scheme
  under each rule gives a schedule that passes the project's checker and is no longer.
- `solve` is never longer than multipass, never below max(LB0, LB1), and shorter on some
  generated projects.
- On small generated projects, its makespan is never below the optimum of the brute-force
  oracle, and LB0 and LB1 are never above it.
- LB0 and LB1 match hand-computed values on the `rcpsp.project` fixture and on a project with
  several resources, and the run records of serial, parallel, multipass and forward-backward
  all carry their maximum.
- Starts of the wrong length and a cycle through activities of duration zero are refused.

## Command line

```sh
cargo run --release -p campion-cli -- project rcpsp crates/campion-project-scheduling/tests/fixtures/rcpsp.project --algorithm forward-backward
```

```text
status: Feasible
cost: 8
assignment: 2 0 5 7
lower bound: 6
```

`campion project rcpsp` reads Campion's native project format, which
`crates/campion-project-scheduling/formats/project.md` specifies, or a PSPLIB single-mode file
if the name ends in `.sm`. Either may be compressed as `.gz`, `.xz` or `.zst`.
Forward-backward starts from multipass, which tries every rule, so it ignores `--rule`. The
status is `Optimal` when the makespan meets the lower bound and `Feasible` when a gap remains.
The `cost` line gives the makespan, the `assignment` line each activity's start in file order,
and the `lower bound` line max(LB0, LB1).

`--json` prints the run record instead of the summary. The solver's configuration is empty. A
deadline below max(LB0, LB1) makes the project infeasible, with exit code 3, and a schedule
that misses a later deadline leaves the status unknown, with the same bound. A file that
cannot be read, a project that is not classical RCPSP and a cycle of precedences print an
error and exit with code 1. `statistics.nodes` is zero.

## Rust

Use `Heuristic::ForwardBackward.solve(&project)` from `campion_project_scheduling`
to get the same deadline and optimality checks as the command line.
The direct call below returns the schedule.

```rust
use campion_project_scheduling::serial_sgs::{self, Rule};
use campion_project_scheduling::{Project, forward_backward, lower_bounds};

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

let serial = serial_sgs::solve(&project, Rule::Lft)?;
let improved = forward_backward::improve(&project, &serial.starts)?;
assert!(improved.makespan <= serial.makespan);
assert!(improved.makespan >= lower_bounds::lower_bound(&project)?);
```

## Python

`campion.project_scheduling.forward_backward` takes a `Project` and improves its
multipass schedule. This is the command line's fixture:

```python
from campion import project_scheduling

project = project_scheduling.read_project("crates/campion-project-scheduling/tests/fixtures/rcpsp.project")

schedule = project_scheduling.forward_backward(project)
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

## C++

`campion::project_scheduling::forward_backward` takes a `project_scheduling::Project` and
improves its multipass schedule. This is the command line's fixture:

```cpp
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/SgsSchedule.hpp>
#include <campion/project_scheduling/free_functions.hpp>

namespace project_scheduling = campion::project_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-project-scheduling/tests/fixtures/rcpsp.project */;
auto project = project_scheduling::Project::read(bytes).ok().value();

auto schedule = project_scheduling::forward_backward(*project).ok().value();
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

### Multipass, forward-backward and sampling on PSPLIB

This section is the same on the [multipass](project-multipass.md),
[forward-backward](project-forward-backward.md) and [sampling](project-sampling.md) pages. Each
method has a manifest per PSPLIB set: `benchmarks/project-multipass-j30.toml`,
`benchmarks/project-forward-backward-j30.toml` and `benchmarks/project-sampling-j30.toml`, and
the same three for j60 and j120. They hold the 480 instances of the j30 set, the 480 of j60 and
the 600 of j120, of 30, 60 and 120 jobs on four resources. Each j30 entry records its proven
optimum. Each j60 and j120 entry records PSPLIB's best heuristic makespan as `best_known`, or
as `known.optimum` where PSPLIB's published lower bound meets it: 382 j60 and 90 j120
instances. PSPLIB states no licence, so `campion-bench` fetches each set's archive into its
cache and takes each instance from it; nothing is committed. A makespan below an optimum, or a
lower bound above an entry's value, would contradict the manifest.

These figures were measured with the change that added `project.sampling`, on top of commit
`44ad59b0`, on an Apple M1 Max with 10 logical cores and 64 GiB of memory, running macOS, with
rustc 1.98.1 and the manifests' 60-second time limit. The sweep ran five rounds in turn. Each
round ran, on each set, multipass, forward-backward, and sampling with budgets of 1, 10 and 100
decodes, with seed s in round s, for s from 0 to 4. Multipass and forward-backward gave the same
makespans in every round.

The deviation is the makespan's excess over the entry's optimum or `best_known`, in percent,
averaged over the set. Reached counts the entries whose value the makespan meets. For sampling,
both are the means over the five seeds, with the range over the seeds in brackets. Other jobs
kept the load average between about 370 and 400, so the times were measured under load: each is the
median, with the range in brackets, over the five rounds of the mean solve time, and the ratio
to multipass is taken within each round. The deviations and counts do not depend on the load.
A sampling row's time includes the forward-backward start, but its budget counts only the
decodes after the start.

| Set | Method | Mean deviation | Reached | Mean time (ms) | Time / multipass |
|---|---|---:|---:|---:|---:|
| j30 | multipass | 2.15% | 302 of 480 | 0.26 (0.12–0.34) | 1.0 |
| j30 | forward-backward | 1.74% | 318 of 480 | 0.43 (0.26–0.52) | 2.0 (0.8–2.9) |
| j30 | sampling, 1 decode | 1.72% (1.71–1.73) | 319.6 (318–321) | 0.47 (0.33–0.52) | 1.8 (1.5–3.1) |
| j30 | sampling, 10 decodes | 1.51% (1.47–1.54) | 330.0 (325–334) | 0.40 (0.28–0.53) | 1.8 (1.1–2.5) |
| j30 | sampling, 100 decodes | 1.00% (0.96–1.03) | 361.6 (358–367) | 1.54 (1.14–1.81) | 6.3 (4.4–10.1) |
| j60 | multipass | 3.13% | 305 of 480 | 0.60 (0.28–0.86) | 1.0 |
| j60 | forward-backward | 2.37% | 314 of 480 | 0.74 (0.48–1.05) | 1.2 (0.6–3.7) |
| j60 | sampling, 1 decode | 2.36% (2.36–2.37) | 314.6 (314–315) | 1.00 (0.80–1.25) | 1.7 (1.0–4.4) |
| j60 | sampling, 10 decodes | 2.22% (2.21–2.26) | 321.4 (318–327) | 0.96 (0.89–1.80) | 1.6 (1.0–4.0) |
| j60 | sampling, 100 decodes | 1.90% (1.87–1.92) | 339.4 (338–341) | 2.77 (1.95–2.99) | 4.7 (3.2–8.1) |
| j120 | multipass | 8.25% | 120 of 600 | 2.03 (1.21–2.20) | 1.0 |
| j120 | forward-backward | 6.40% | 148 of 600 | 2.65 (2.49–3.08) | 1.3 (1.2–2.1) |
| j120 | sampling, 1 decode | 6.39% (6.39–6.40) | 148.0 (148–148) | 2.46 (2.35–3.56) | 1.2 (1.1–2.5) |
| j120 | sampling, 10 decodes | 6.23% (6.20–6.24) | 154.6 (152–157) | 3.96 (3.18–5.24) | 1.8 (1.6–3.4) |
| j120 | sampling, 100 decodes | 5.83% (5.80–5.85) | 168.0 (166–170) | 11.48 (10.71–14.10) | 5.5 (5.2–11.1) |

All 39,000 runs finished with a feasible or optimal schedule and no contradiction, and each
sampling run used its whole budget unless its schedule met the lower bound. Forward-backward
lowers multipass's mean deviation by 0.41, 0.76 and 1.85 percentage points on j30, j60 and
j120. Sampling with 100 decodes lowers forward-backward's by a further 0.74, 0.47 and 0.57
points; one decode changes it by less than 0.02 points.

To reproduce the figures, run this from a clean checkout for each set, here j30:

```sh
just bench benchmarks/project-multipass-j30.toml > target/project-multipass-j30.jsonl
just bench benchmarks/project-forward-backward-j30.toml > target/project-forward-backward-j30.jsonl
just bench benchmarks/project-sampling-j30.toml > target/project-sampling-j30.jsonl
```

Each sampling entry has `options = { seed = 0, max_schedules = 100 }`, which gives the seed-0
run of the 100-decode rows. The other seeds and budgets come from rewriting that line, as
`perl -pe 's/seed = 0, max_schedules = 100/seed = 3, max_schedules = 10/'` does for seed 3
with 10 decodes.

## References

- V. Valls, F. Ballestín and S. Quintanilla, Justification and RCPSP: A technique that pays,
  European Journal of Operational Research 165(2), 2005: double justification and the LB0 and
  LB1 bounds it is measured against.
- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the serial scheme and the priority rules that multipass uses.
