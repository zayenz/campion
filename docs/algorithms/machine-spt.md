# The shortest processing time rule

Maturity: preview. The module is `campion_machine_scheduling::spt`, and its id in run
records and `algorithms.toml` is `machine.spt`. The facade reaches it as
`campion::machine_scheduling::spt` with the default `machine-scheduling` feature. Its α|β|γ
class is P‖ΣCj. Python reaches it as
`campion.machine_scheduling.spt`, and C++ as
`campion::machine_scheduling::spt`.

## What it does

The shortest processing time (SPT) rule solves P‖ΣCj: jobs with processing times p_j on m
identical machines, minimising the total completion Σ C_j. The model has no plain ΣCj
objective, so the rule takes the weighted completion `Objective::WeightedCompletion` with
equal weights, which default to 1. Given a `campion_machine_scheduling::Instance`,
`spt::solve` returns a `ParallelSchedule`:

- `schedule`, one piece per job in job order;
- `value`, the weighted completion of the schedule, or 0 without jobs.

## The algorithm

SPT is [list scheduling](machine-list.md) with the jobs in non-decreasing order of
processing time, ties broken by job id: each job starts on the machine that becomes free
first, the one of lowest id among machines free at once. Sorting dominates, so the rule
takes O(n log n) time for n jobs.

On a machine, the k-th last job delays itself and the k − 1 jobs after it, so it adds
k·p_j to the sum. An optimum therefore pairs the smallest multipliers with the longest
jobs, using each multiplier at most m times, and starting the shortest remaining job
whenever a machine becomes free gives such a pairing (Conway, Maxwell and Miller). With equal weights w,
the weighted completion is w·Σ C_j, so the same schedule is optimal. On one machine, SPT is
[Smith's rule](machine-smith.md) with unit weights.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::WeightedCompletion`;
- `UnequalWeights` if some jobs have different weights, since P‖ΣwjCj is NP-hard.

A preemptive instance is accepted, since preemption cannot lower the total completion
here, and the schedule does not preempt.

## Tests

- On small generated P‖ΣCj instances, the value agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- One machine counts as one identical machine.
- An instance on uniform machines, with a release date, with a precedence, with another
  objective or with unequal weights gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-completion.machine --algorithm spt
```

```text
status: Optimal
cost: 7
assignment: 1@0 0@0 0@1
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the total completion and the
`assignment` line each job's placement in file order as `start@machine`. `--algorithm` is
required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object of
`machine` and `start`, and `--help` lists the exit codes. A file that cannot be read and an
instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, spt};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::WeightedCompletion);
for time in [3, 1, 2] {
    builder.add_job(time)?;
}
let instance = builder.build()?;

let result = spt::solve(&instance)?;
assert_eq!(result.value, 7);
let solution = Solution::new(result.schedule, result.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.spt` takes an `Instance`. This is the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/identical-completion.machine")

result = machine_scheduling.spt(instance)
print(result.schedule.starts, result.schedule.machines, result.value)
```

```text
[1 0 0] [0 0 1] 7
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`ParallelSchedule`: `schedule` is a `Schedule`, whose pieces are read-only NumPy `int64`
arrays `jobs`, `machines`, `starts` and `ends`, and `value` is the objective value; all
match Rust's exactly. Everything that Rust refuses raises `ValueError` with Rust's message.
Python has no checker, so to check a result, use Rust's. The solve releases the GIL and runs
to completion.

## C++

`campion::machine_scheduling::spt` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/ParallelSchedule.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/identical-completion.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::spt(*instance).ok().value();
// result->schedule().starts() holds 1, 0 and 0, machines() 0, 0 and 1, and value() is 7.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a
`ParallelSchedule`: `schedule` is a `Schedule`, whose pieces are the spans `jobs`,
`machines`, `starts` and `ends`, and `value` is the objective value; all match Rust's
exactly. An instance outside the class gives the `SolveError` that names the reason, such as
`SolveError::WrongObjective`, and the builder reports what it refuses as a `BuildError`. C++
has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/machine-spt.toml` holds three instances from
`campion_machine_scheduling::generators::generate`: 100 jobs on 5 machines, 1,000 on 20 and
10,000 on 100, with processing times up to 100 and unit weights. SPT is exact, and each
known value is a regression value, its own result. The manifest test solves each instance
again, checks the schedule and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-spt.toml > target/machine-spt.jsonl
```

| Instance | Jobs | Machines | Total completion | Microseconds |
|---|---:|---:|---:|---:|
| `identical-sum-c-100-5-1.machine` | 100 | 5 | 34,587 | 39.750 |
| `identical-sum-c-1000-20-1.machine` | 1,000 | 20 | 880,182 | 101.875 |
| `identical-sum-c-10000-100-1.machine` | 10,000 | 100 | 16,975,709 | 1,104.209 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the exchange argument and on agreement with the
brute-force oracle on small instances in the crate's tests, not on an independent check of
these values.

## References

- R. W. Conway, W. L. Maxwell and L. W. Miller, Theory of Scheduling, Addison-Wesley,
  1967.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter, on P‖ΣCj.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the SPT rule.
