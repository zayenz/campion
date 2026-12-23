# The assignment reduction for R‖ΣCj

Maturity: preview. The module is `campion_machine_scheduling::assignment`, and its id in run
records and `algorithms.toml` is `machine.assignment`. The facade reaches it as
`campion::machine_scheduling::assignment` with the default `machine-scheduling` feature. Its
α|β|γ class is R‖ΣCj. Python reaches it as
`campion.machine_scheduling.assignment`, and C++ as
`campion::machine_scheduling::assignment`.

## What it does

The reduction solves R‖ΣCj: jobs with their own processing time p_ij on each of m unrelated
machines, minimising the total completion Σ C_j. The model has no plain ΣCj objective, so it
takes the weighted completion `Objective::WeightedCompletion` with equal weights, which
default to 1. One, identical and uniform machines are special cases of unrelated machines
and are accepted, with p_ij the job's duration on machine i. Given a
`campion_machine_scheduling::Instance`, `assignment::solve` returns an
`AssignmentSchedule`:

- `schedule`, one piece per job in job order;
- `value`, the weighted completion of the schedule, or 0 without jobs;
- `certificate`, the `campion_graph::assignment::DenseAssignment` of jobs to slots, with
  its row and column potentials, which prove the schedule optimal.

`assignment::slot_costs` returns the cost matrix that the certificate refers to, and
`assignment::slot_count` its number of columns.

## The algorithm

A job in the k-th last position on machine i delays itself and the k − 1 jobs after it, so
it adds k·p_ij to the total completion (Brucker). The reduction builds an n × mn matrix for
n jobs: one row per job and one column per slot (i, k), the k-th last position on machine
i, at column i·n + k − 1, where job j costs k·p_ij. Every schedule fills some slots and
costs what its assignment costs, so a least-cost assignment, which
`campion_graph::assignment::dense_minimum_assignment` finds, is an optimal schedule. Each
machine then runs its jobs back to back from 0, from the highest position down. A job of
zero duration may leave a gap in a machine's positions, which changes nothing, because
such a job costs 0 in every slot. With equal weights w, the weighted completion is
w·Σ C_j, so the same schedule is optimal and `value` is w times the assignment's cost.

The assignment takes O(n²·mn) time and O(mn²) space.

## Certificate

The certificate's row and column potentials satisfy the conditions of
`DenseInstance::check_potentials` on the slot cost matrix: no pair costs less than the sum
of its potentials, every chosen pair costs exactly that sum, and every slot has a
potential of at most 0, with 0 on every empty slot. Any assignment then costs at least the
sum of all potentials, which the chosen one reaches, so the schedule is optimal. The check
reads only the matrix, so it is independent of the solve:

```rust
use campion_graph::assignment::DenseInstance;

let costs = assignment::slot_costs(&instance)?;
let job_count = u32::try_from(instance.job_count())?;
let matrix = DenseInstance::new(job_count, assignment::slot_count(&instance), &costs)?;
let certificate = &result.certificate;
let proof = matrix.check_potentials(
    &certificate.columns,
    &certificate.row_potentials,
    &certificate.column_potentials,
);
assert_eq!(proof, Ok(()));
```

## Outcomes and errors

There is no α|β|γ dispatcher, so the reduction checks its own class and returns an
`AssignmentError`:

- `OutsideClass` with a `ClassError` naming the first reason it finds:
  - `ReleaseDates` if some job has a release date after 0;
  - `Precedences` if the instance has precedences;
  - `Preemption` if the instance allows preemption;
  - `Objective` with the required and the found objective for anything but
    `Objective::WeightedCompletion`;
  - `UnequalWeights` if some jobs have different weights, since R‖ΣwjCj is NP-hard;
- `MatrixTooLarge` with the number of cells if n·mn exceeds `MAX_MATRIX_CELLS`, 2²⁴, which
  takes 128 MiB;
- `CostRange` if the largest slot cost, n·p_ij, does not fit in an `i64`, or is too large
  for the assignment's arithmetic, as the range section of `campion_graph::assignment`
  describes.

## Tests

- On small generated R‖ΣCj instances, the value agrees with the brute-force oracle
  `machine.brute_force`, the schedule passes the instance's checker and the potentials
  pass `DenseInstance::check_potentials`.
- On generated P‖ΣCj instances, the value agrees with [SPT](machine-spt.md).
- Equal weights scale the value but not the assignment's cost.
- An instance with a release date, a precedence, preemption, another objective or unequal
  weights gets its `ClassError`, and one with too large costs or matrix its error.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/unrelated-completion.machine --algorithm assignment
```

```text
status: Optimal
cost: 6
assignment: 0@0 0@1 1@1
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the total completion and the
`assignment` line each job's placement in file order as `start@machine`. `--algorithm` is
required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object of
`machine` and `start`, and the potentials as the `witness`: `jobs`, one per job, and
`slots`, one per slot, numbered as above. `--help` lists the exit codes. A file that cannot
be read and an instance the reduction refuses print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, assignment};

let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::WeightedCompletion);
for times in [[1, 4], [2, 1], [3, 3]] {
    builder.add_unrelated_job(&times)?;
}
let instance = builder.build()?;

let result = assignment::solve(&instance)?;
assert_eq!(result.value, 6);
let solution = Solution::new(result.schedule, result.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.assignment` takes an `Instance`. This is the command line's
fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/unrelated-completion.machine")

result = machine_scheduling.assignment(instance)
print(result.schedule.starts, result.schedule.machines, result.value)
```

```text
[0 0 1] [0 1 1] 6
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`ParallelSchedule`: `schedule` is a `Schedule`, whose pieces are read-only NumPy `int64`
arrays `jobs`, `machines`, `starts` and `ends`, and `value` is the objective value; all
match Rust's exactly. The potentials that prove the schedule optimal are available from Rust
and the command line only. Everything that Rust refuses raises `ValueError` with Rust's
message. Python has no checker, so to check a result, use Rust's. The solve releases the GIL
and runs to completion.

## C++

`campion::machine_scheduling::assignment` takes a `machine_scheduling::Instance`. This is
the command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/ParallelSchedule.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/unrelated-completion.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::assignment(*instance).ok().value();
// result->schedule().starts() holds 0, 0 and 1, machines() 0, 1 and 1, and value() is 6.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a
`ParallelSchedule`: `schedule` is a `Schedule`, whose pieces are the spans `jobs`,
`machines`, `starts` and `ends`, and `value` is the objective value; all match Rust's
exactly. The potentials that prove the schedule optimal are available from Rust and the
command line only. An instance outside the class gives the `SolveError` that names the
reason, such as `SolveError::WrongObjective`, or a matrix above
`assignment::MAX_MATRIX_CELLS` `SolveError::MatrixTooLarge`, and the builder reports what it
refuses as a `BuildError`. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/machine-assignment.toml` holds three instances from
`campion_machine_scheduling::generators::generate`: 50 jobs on 2 unrelated machines, 100 on
4 and 200 on 8, with processing times up to 100 and unit weights. The reduction is exact,
and each known value is a regression value, its own result. The manifest test solves each
instance again, checks the schedule and the potentials and compares them with the run
record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-assignment.toml > target/machine-assignment.jsonl
```

| Instance | Jobs | Machines | Total completion | Microseconds |
|---|---:|---:|---:|---:|
| `unrelated-sum-c-50-2-1.machine` | 50 | 2 | 12,509 | 619.583 |
| `unrelated-sum-c-100-4-1.machine` | 100 | 4 | 14,279 | 4,236.500 |
| `unrelated-sum-c-200-8-1.machine` | 200 | 8 | 16,378 | 29,619.334 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. The manifest test checks the potentials of each run against the cost matrix, and they
prove each assignment optimal.

## References

- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter, on R‖ΣCj as an
  assignment problem.
- [The assignment solver](graph-assignment.md), which solves the matrix and checks the
  potentials.
