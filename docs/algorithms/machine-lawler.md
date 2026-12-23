# Lawler's algorithm

Maturity: preview. The module is `campion_machine_scheduling::lawler`, and its id in run
records and `algorithms.toml` is `machine.lawler`. The facade reaches it as
`campion::machine_scheduling::lawler` with the default `machine-scheduling` feature. Its
α|β|γ class is 1|prec|fmax. Python reaches it as
`campion.machine_scheduling.lawler`, and C++ as
`campion::machine_scheduling::lawler`.

## What it does

Lawler's backward algorithm solves 1|prec|fmax: jobs with processing times p_j on one
machine, where a precedence makes a job start no earlier than another completes,
minimising the largest job cost max f_j(C_j). Each job's cost f_j is either its weighted
lateness w_j·(C_j − d_j) or a non-decreasing step table of (time, cost) breakpoints, as the
model defines them. Lmax is weighted lateness with every weight 1. Given a
`campion_machine_scheduling::Instance`, `lawler::solve` returns a `Sequence`:

- `order`, the jobs in the order the machine runs them, which respects every precedence;
- `schedule`, one piece per job in job order, back to back from time 0;
- `value`, the largest job cost of the schedule, or 0 without jobs.

## The algorithm

The algorithm fills the order from the back. Let T be the total processing time of the
jobs not yet placed; whichever of them runs last completes at T. Among those jobs whose
successors are all placed, it places last the one whose cost at T is least, the one of
largest id among equally cheap jobs, and subtracts its processing time from T.

The choice is optimal because every cost function is non-decreasing. In an optimal order,
move the chosen job j to the end of the unplaced jobs. The jobs it passes complete earlier
and cost no more, and j completes at T, where it costs no more than the job that completed
there before. Since j has no unplaced successors, the order still respects the
precedences.

Each step evaluates the cost of every candidate, so the algorithm takes O(n² + e) steps
for n jobs and e precedences, and a step table costs a binary search per evaluation.
Without precedences and with unit weights, the cheapest job at T is the one of latest due
date, so the order is exactly the order of [Jackson's EDD rule](machine-edd.md), ties
included.

## Outcomes and errors

There is no α|β|γ dispatcher, so the algorithm checks its own class and returns a
`ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`, including one identical
  machine;
- `ReleaseDates` if some job has a release date after 0, which makes even 1|rj|Lmax
  strongly NP-hard;
- `Objective` with the required and the found objective for anything but
  `Objective::MaxCost`.

The instance builder requires a due date for every job without a step table under the
maximum cost, keeps the precedences acyclic and keeps every cost up to the horizon within
`i64`. A preemptive instance is accepted, since without release dates preemption cannot
lower a regular objective on one machine, and the schedule does not preempt.

## Tests

- On small generated 1|prec|fmax instances, with weighted lateness and with step tables,
  the value agrees with the brute-force oracle `machine.brute_force`, and the schedule,
  precedences included, passes the instance's checker.
- Without precedences and with unit weights, the value equals the maximum lateness that
  the EDD rule finds.
- An instance on one identical machine, with a release date or with another objective
  gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/max-cost.machine --algorithm lawler
```

```text
status: Optimal
cost: 3
assignment: 4@0 0@0 3@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.machine`. The `cost` line gives the largest job cost and
the `assignment` line each job's placement in file order as `start@machine`.
`--algorithm` is required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object
of `machine` and `start`, and `--help` lists the exit codes. A file that cannot be read
and an instance outside the algorithm's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, Machines, Objective, Step, lawler};

let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
let first = builder.add_job(2)?;
let second = builder.add_job(3)?;
let third = builder.add_job(1)?;
builder.set_due_date(first, 3)?;
builder.set_due_date(second, 4)?;
builder.set_step_cost(third, &[Step { time: 0, cost: 0 }, Step { time: 5, cost: 4 }])?;
builder.add_precedence(second, first)?;
let instance = builder.build()?;

let sequence = lawler::solve(&instance)?;
assert_eq!(sequence.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
assert_eq!(sequence.value, 3);
let solution = Solution::new(sequence.schedule, sequence.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.lawler` takes an `Instance`. This is the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/max-cost.machine")

sequence = machine_scheduling.lawler(instance)
print(sequence.order, sequence.schedule.starts, sequence.value)
```

```text
[1 2 0] [4 0 3] 3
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

`campion::machine_scheduling::lawler` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/max-cost.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto sequence = machine_scheduling::lawler(*instance).ok().value();
// sequence->schedule().starts() holds 4, 0 and 3, and value() is 3.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a `Sequence`:
`order` is a span of the jobs in the order the machine runs them, `schedule` a `Schedule`
with one piece per job in job order, as spans `jobs`, `machines`, `starts` and `ends`, and
`value` the objective value; all match Rust's exactly. `InstanceBuilder::set_step_cost`
takes a step table as two spans, the times and the costs, and refuses spans of different
lengths with `BuildError::StepLengthMismatch`. An instance outside the class gives the
`SolveError` that names the reason, such as `SolveError::WrongObjective`, and the builder
reports what it refuses as a `BuildError`. C++ has no checker, so to check a result, use
Rust's.

## Benchmarks

`benchmarks/machine-lawler.toml` holds six instances from
`campion_machine_scheduling::generators::generate`, of 100, 1,000 and 10,000 jobs on one
machine, with processing times up to 100 and a precedence between each pair of jobs with
chance 1%. Three have weighted lateness, with weights up to 10 and due dates up to 50 per
job, about the expected total processing time; the other three give each job a step table of
up to four breakpoints. The manifest test solves each instance again, checks the schedule
and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-lawler.toml > target/machine-lawler.jsonl
```

| Instance | Costs | Jobs | Largest cost | Microseconds |
|---|---|---:|---:|---:|
| `single-machine-fmax-lateness-100-1.machine` | weighted lateness | 100 | 2,547 | 67.583 |
| `single-machine-fmax-lateness-1000-1.machine` | weighted lateness | 1,000 | 222,272 | 390.375 |
| `single-machine-fmax-lateness-10000-1.machine` | weighted lateness | 10,000 | 4,649,250 | 6,894.958 |
| `single-machine-fmax-steps-100-1.machine` | step table | 100 | 256 | 41.750 |
| `single-machine-fmax-steps-1000-1.machine` | step table | 1,000 | 331 | 478.125 |
| `single-machine-fmax-steps-10000-1.machine` | step table | 10,000 | 373 | 24,359.291 |

All six runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the backward rule's exchange argument and on agreement
with the brute-force oracle on small instances in the crate's tests, not on an independent
check of these values.

## References

- E. L. Lawler, Optimal sequencing of a single machine subject to precedence constraints,
  Management Science 19(5), 1973.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1|prec|fmax.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: Lawler's algorithm.
