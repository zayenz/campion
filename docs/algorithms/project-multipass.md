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

These figures were measured at commit `aef9ea08` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/project-multipass.toml > target/project-multipass.jsonl
```

| Instance | Activities | Makespan | Lower bound | Regression value | Microseconds |
|---|---:|---:|---:|---:|---:|
| `resource-constrained-30-1.project` | 30 | 95 | 75 | 95 | 426.166 |
| `resource-constrained-120-1.project` | 120 | 269 | 247 | 269 | 1,645.500 |
| `resource-constrained-1000-1.project` | 1,000 | 1,877 | 1,786 | 1,877 | 26,096.500 |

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

- S. Hartmann and R. Kolisch, Experimental evaluation of state-of-the-art heuristics for the
  resource-constrained project scheduling problem, European Journal of Operational Research
  127(2), 2000: the schemes, the priority rules and multi-pass methods.
- R. Kolisch, Serial and parallel resource-constrained project scheduling methods revisited:
  Theory and computation, European Journal of Operational Research 90(2), 1996: the schemes
  generate active and non-delay schedules.
