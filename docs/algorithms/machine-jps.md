# Jackson's preemptive schedule

Maturity: preview. The modules are `campion_machine_scheduling::jps` for the model and
`campion_machine_scheduling::unary` for the embeddable workspace, and its id in run records
and `algorithms.toml` is `machine.jps`. The facade reaches it as
`campion::machine_scheduling::jps` with the default `machine-scheduling` feature. Its α|β|γ
class is 1|rj,pmtn|Lmax. Python reaches it as
`campion.machine_scheduling.jps`, and C++ as
`campion::machine_scheduling::jps`.

## What it does

Jackson's preemptive schedule solves 1|rj,pmtn|Lmax: jobs with release dates r_j,
processing times p_j and due dates d_j on one machine, where a job may be interrupted and
resumed later, minimising the maximum lateness max (C_j − d_j). Besides the schedule, it
returns a witness Ω, a set of jobs whose bound

  min r(Ω) + p(Ω) − max d(Ω)

equals the maximum lateness. No schedule of Ω, preemptive or not, has a smaller maximum
lateness: Ω cannot start before its earliest release, needs p(Ω) of work, and its last job
completes no earlier than that and is due no later than max d(Ω). The witness therefore
proves the schedule optimal.

It comes in two forms:

- `unary::JpsWorkspace::solve` takes three slices of release dates, processing times and due
  dates, one entry per job. It is a pure function of those slices, deterministic and, once
  its buffers have grown to the number of jobs, free of allocation, so a constraint solver
  can call it inside propagation and a branch-and-bound solver, such as Carlier's, can use
  it as its lower bound at every node. Times may be negative. After a solve, `schedule`
  gives the pieces in time order, `completions` each job's completion, `max_lateness` the
  maximum lateness, or `None` without jobs, and `witness` Ω in increasing order of job id.
- `jps::solve` takes a `campion_machine_scheduling::Instance` and returns a
  `PreemptiveSchedule` with the same `schedule`, its `value`, 0 without jobs, and the
  `witness`.

The workspace computes a schedule and its witness only. Rules that narrow time windows,
such as edge finding, not-first/not-last and detectable precedences, belong to a
constraint solver such as vallmo.

## The algorithm

At every time the machine runs, among the released jobs with work left, the one of
earliest due date, the lowest id among equal due dates. The workspace sorts the jobs by
release date and keeps the released jobs in a heap by due date. It runs the top job until
it completes or the next job is released, whichever comes first, and a newly released job
that is due earlier takes over. A job that keeps the machine across a release stays in one
piece. Each piece ends at a completion or a release, so there are at most 2n pieces, and
the schedule takes O(n log n) time for n jobs. Horn (1974) showed that this schedule
minimises the maximum lateness among preemptive schedules.

The witness comes from the schedule. Let k be the first job, in id order, of largest
lateness, and t the start of the longest stretch that ends at C_k in which the machine runs
only jobs due no later than d_k. Ω is the set of jobs that run in that stretch. Each of
them is released at t or later, since otherwise the machine would have run it just before
t instead of idling or running a job due later. They fill [t, C_k), so their bound is at
least t + (C_k − t) − d_k, the lateness of k. No schedule beats the bound, so it equals the
maximum lateness exactly (Carlier 1982).

## Outcomes and errors

There is no α|β|γ dispatcher, so `jps::solve` checks its own class and returns a
`ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::MaxLateness`;
- `NonPreemptive` if the instance does not allow preemption, since the schedule preempts.

`JpsWorkspace::solve` returns a `JpsError` for slices it cannot schedule safely:

- `LengthMismatch` with the three lengths unless the slices have one entry per job each;
- `NegativeProcessingTime` with the job and its time;
- `TimeRange` if the horizon, the latest release date plus the sum of the processing times,
  is not an `i64`;
- `LatenessRange` with the job if its lateness at any completion between r_j + p_j and the
  horizon would leave the `i64` range.

After an error the workspace holds the result of no jobs.

## Tests

- On generated instances of up to 60 jobs, the schedule passes the instance's checker as a
  preemptive schedule, and the bound of the witness, computed from the instance, equals the
  maximum lateness.
- On instances of up to nine jobs, generated and with times on both sides of zero through
  the slices, the maximum lateness equals the largest bound over all job subsets.
- A warm workspace gives the same result as a fresh one, and a counting-allocator test
  shows that it repeats a solve, or solves fewer jobs, without allocating.
- An instance on identical machines, with a precedence, with another objective or without
  preemption gets its `ClassError`, and slices of mismatched lengths, with a negative
  processing time, or with times or latenesses that could overflow get their `JpsError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/preemptive-lateness.machine --algorithm jps
```

```text
status: Optimal
cost: 1
assignment: 0:0-1@0 1:1-3@0 0:3-6@0 2:6-8@0 0:8-9@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the maximum lateness and the
`assignment` line each piece as `job:start-end@machine`, in time order. `--algorithm` is
required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each piece as an object of
`job`, `machine`, `start` and `end`, and the witness Ω as the job ids in increasing order,
here `[2]`. `--help` lists the exit codes. A file that cannot be read and an instance
outside the class print an error and exit with code 1. `statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_machine_scheduling::JobId;
use campion_machine_scheduling::unary::JpsWorkspace;

let mut workspace = JpsWorkspace::new();
workspace.solve(&[0, 1, 6], &[5, 2, 2], &[9, 3, 7])?;
assert_eq!(workspace.max_lateness(), Some(1));
assert_eq!(workspace.witness(), [JobId::new(2)]);
// Another solve of no more jobs reuses the buffers.
workspace.solve(&[0, 0], &[3, 1], &[2, 2])?;
assert_eq!(workspace.max_lateness(), Some(2));
```

## Python

`campion.machine_scheduling.jps` takes an `Instance`, and `jps_times` takes the release
dates, processing times and due dates as sequences, as `JpsWorkspace::solve` does. This is
the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/preemptive-lateness.machine")

result = machine_scheduling.jps(instance)
print(result.schedule.jobs, result.schedule.starts, result.schedule.ends)
print(result.value, result.witness)
assert machine_scheduling.jps_times([0, 1, 6], [5, 2, 2], [9, 3, 7]).value == result.value
```

```text
[0 1 0 2 0] [0 1 3 6 8] [1 3 6 8 9]
1 [2]
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`PreemptiveSchedule`: `schedule` is a `Schedule` whose pieces, in time order on machine 0,
are read-only NumPy `int64` arrays `jobs`, `machines`, `starts` and `ends`, `value` is the
maximum lateness, and `witness` holds the jobs of Ω in increasing order of id; all match
Rust's exactly. Everything that Rust refuses raises `ValueError` with Rust's message. Python
has no checker, so to check a result, use Rust's. The solve releases the GIL and runs to
completion.

## C++

`campion::machine_scheduling::jps` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/PreemptiveSchedule.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/preemptive-lateness.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::jps(*instance).ok().value();
// result->schedule() has the pieces of jobs 0, 1, 0, 2 and 0 from 0, 1, 3, 6 and 8 to
// 1, 3, 6, 8 and 9, value() is 1, and witness() holds job 2.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a
`PreemptiveSchedule`: `schedule` is a `Schedule` whose pieces, in time order on machine 0,
are the spans `jobs`, `machines`, `starts` and `ends`, `value` is the maximum lateness, and
`witness` holds the jobs of Ω in increasing order of id; all match Rust's exactly. An
instance outside the class gives the `SolveError` that names the reason, such as
`SolveError::WrongObjective`, and the builder reports what it refuses as a `BuildError`. C++
has no checker, so to check a result, use Rust's.

The embeddable schedule is a `machine_scheduling::JpsWorkspace`, created once with
`JpsWorkspace::create` and reused: `solve` takes spans of release dates, processing times
and due dates, as `JpsWorkspace::solve` does in Rust, and `schedule`, `completions`,
`max_lateness` and `witness` read the last solve's result. Once its buffers have grown to
the number of jobs, a solve with no more jobs allocates nothing. Spans of different lengths
give `SolveError::LengthMismatch`, and the other refusals of `JpsError` have `SolveError`
variants of the same names; after a refused solve the workspace holds the result of no jobs.

## Benchmarks

`benchmarks/machine-jps.toml` holds three preemptive instances from
`campion_machine_scheduling::generators::generate`: 100, 1,000 and 10,000 jobs on one
machine with processing times up to 100, release dates up to about half the expected total
work and due dates up to a little more than it. The manifest test solves each instance
again, checks the schedule and the bound of the witness and compares them with the run
record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-jps.toml > target/machine-jps.jsonl
```

| Instance | Jobs | Maximum lateness | Microseconds |
|---|---:|---:|---:|
| `single-machine-preemptive-lmax-100-1.machine` | 100 | 2,346 | 58.500 |
| `single-machine-preemptive-lmax-1000-1.machine` | 1,000 | 22,255 | 112.625 |
| `single-machine-preemptive-lmax-10000-1.machine` | 10,000 | 244,502 | 1,247.208 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. The manifest test computes the bound min r + Σp − max d of each witness set from the
instance, and it equals the maximum lateness, so each value is proven optimal, not only
regression evidence.

## References

- W. A. Horn, Some simple scheduling algorithms, Naval Research Logistics Quarterly 21(1),
  1974.
- J. Carlier, The one-machine sequencing problem, European Journal of Operational Research
  11(1), 1982.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on
  1|rj,pmtn|Lmax.
