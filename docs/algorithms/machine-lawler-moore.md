# Lawler and Moore's dynamic program

Maturity: preview. The module is `campion_machine_scheduling::lawler_moore`, and its id in
run records and `algorithms.toml` is `machine.lawler_moore`. The facade reaches it as
`campion::machine_scheduling::lawler_moore` with the default `machine-scheduling` feature.
Its α|β|γ class is 1‖ΣwjUj. Python reaches it as
`campion.machine_scheduling.lawler_moore`, and C++ as
`campion::machine_scheduling::lawler_moore`.

## What it does

Lawler and Moore's dynamic program solves 1‖ΣwjUj: jobs with processing times p_j, due
dates d_j and weights w_j ≥ 0 on one machine, minimising the total weight of the late
jobs, those with C_j > d_j. The problem is weakly NP-hard, and the program is
pseudo-polynomial. Given a `campion_machine_scheduling::Instance`, `lawler_moore::solve`
returns a `Sequence`:

- `order`, the jobs in the order the machine runs them;
- `schedule`, one piece per job in job order, back to back from time 0;
- `value`, the total weight of the late jobs in the schedule, or 0 without jobs.

## The algorithm

Some optimal schedule runs its on-time jobs first, in non-decreasing order of due date,
and the late jobs after them in any order. So the problem is to choose the heaviest set of
jobs that can all be on time in due-date order.

The program considers the jobs in due-date order, ties broken by job id. With
T = min(Σ p_j, max d_j), it keeps for each total processing time t from 0 to T the largest
weight of an on-time set of the jobs so far that takes exactly t. Job j can join a set of
total t − p_j when t ≤ d_j, since it then completes at t. A table of one flag per job and
total records which jobs joined, so that walking it backwards from the heaviest total
recovers the set. Among equally heavy choices a job stays late, and among equally heavy
totals the smallest wins. The program takes O(n·T) time and space for n jobs.

The schedule runs the chosen jobs in due-date order, all on time, then the other jobs in
id order.

## Outcomes and errors

`solve` returns a `LawlerMooreError`:

- `OutsideClass` with a `ClassError` naming the first reason the instance is not
  1‖ΣwjUj:
  - `MachineEnvironment` for anything but `Machines::Single`, including one identical
    machine;
  - `ReleaseDates` if some job has a release date after 0;
  - `Precedences` if the instance has any precedence;
  - `Objective` with the required and the found objective for anything but
    `Objective::WeightedLateJobs`. Unweighted instances belong to
    [Moore and Hodgson's algorithm](machine-moore-hodgson.md), which is faster.
- `TableTooLarge` with the number of cells, if the table's n·(T + 1) cells are more than
  `lawler_moore::MAX_TABLE_CELLS`, 2^26. At one byte per cell that is 64 MiB. The check
  comes before any allocation.

The instance builder requires a due date for every job under the weighted number of late
jobs. A preemptive instance is accepted, since without release dates preemption cannot
lower the objective on one machine, and the schedule does not preempt. The value is a
function of the instance, so permuting the jobs leaves it unchanged.

## Tests

- On small generated 1‖ΣwjUj instances the value agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- On generated instances of up to 40 jobs with unit weights the value equals Moore and
  Hodgson's.
- A property test shows that adding the jobs in another order leaves the value unchanged.
- An instance on one identical machine, with a release date, with a precedence or with
  another objective gets its `ClassError`, and two jobs of time and due date 2^26 exceed
  the table limit.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/weighted-late-jobs.machine --algorithm lawler-moore
```

```text
status: Optimal
cost: 1
assignment: 8@0 0@0 3@0 4@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.machine`. The `cost` line gives the total weight of the
late jobs and the `assignment` line each job's placement in file order as
`start@machine`. `--algorithm` is required; `smith`, `edd`, `moore-hodgson` and
`brute-force` choose the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object
of `machine` and `start`, and `--help` lists the exit codes. A file that cannot be read,
an instance outside the program's class and one whose table is too large print an error
and exit with code 1. `statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, Machines, Objective, lawler_moore};

let mut builder = Instance::builder(Machines::Single, Objective::WeightedLateJobs);
for (processing_time, due_date, weight) in [(2, 2, 1), (3, 4, 5), (1, 4, 1)] {
    let job = builder.add_job(processing_time)?;
    builder.set_due_date(job, due_date)?;
    builder.set_weight(job, weight)?;
}
let instance = builder.build()?;

let sequence = lawler_moore::solve(&instance)?;
assert_eq!(sequence.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
assert_eq!(sequence.value, 1);
let solution = Solution::new(sequence.schedule, sequence.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.lawler_moore` takes an `Instance`. This is the command line's
fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/weighted-late-jobs.machine")

sequence = machine_scheduling.lawler_moore(instance)
print(sequence.order, sequence.schedule.starts, sequence.value)
```

```text
[1 2 3 0] [8 0 3 4] 1
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`Sequence`: `order` lists the jobs in the order the machine runs them, `schedule` is a
`Schedule` with one piece per job in job order, as read-only NumPy `int64` arrays `jobs`,
`machines`, `starts` and `ends`, and `value` is the objective value; all match Rust's
exactly. Everything that Rust refuses raises `ValueError` with Rust's message. Python has no
checker, so to check a result, use Rust's. The solve releases the GIL and runs to
completion.

## C++

`campion::machine_scheduling::lawler_moore` takes a `machine_scheduling::Instance`. This is
the command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/weighted-late-jobs.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto sequence = machine_scheduling::lawler_moore(*instance).ok().value();
// sequence->schedule().starts() holds 8, 0, 3 and 4, and value() is 1.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a `Sequence`:
`order` is a span of the jobs in the order the machine runs them, `schedule` a `Schedule`
with one piece per job in job order, as spans `jobs`, `machines`, `starts` and `ends`, and
`value` the objective value; all match Rust's exactly. An instance outside the class gives
the `SolveError` that names the reason, such as `SolveError::WrongObjective`, or a table
above `lawler_moore::MAX_TABLE_CELLS` `SolveError::TableTooLarge`, and the builder reports
what it refuses as a `BuildError`. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/machine-lawler-moore.toml` holds three instances from
`campion_machine_scheduling::generators::generate`, of 100, 500 and 1,000 jobs on one
machine, with processing times up to 100, due dates up to 25 per job, about half the
expected total processing time, and weights up to 10. The largest needs about 2.5·10^7 table
cells, below the limit. The manifest test solves each instance again, checks the schedule
and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-lawler-moore.toml > target/machine-lawler-moore.jsonl
```

| Instance | Jobs | Weight of late jobs | Microseconds |
|---|---:|---:|---:|
| `single-machine-sum-wu-100-1.machine` | 100 | 105 | 544.666 |
| `single-machine-sum-wu-500-1.machine` | 500 | 469 | 6,715.584 |
| `single-machine-sum-wu-1000-1.machine` | 1,000 | 904 | 25,041.167 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the dynamic program's recurrence and on agreement with
the brute-force oracle on small instances in the crate's tests, not on an independent check
of these values.

## References

- E. L. Lawler and J. M. Moore, A functional equation and its application to resource
  allocation and sequencing problems, Management Science 16(1), 1969.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1‖ΣwjUj.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer.
