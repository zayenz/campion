# Moore and Hodgson's algorithm

Maturity: preview. The module is `campion_machine_scheduling::moore_hodgson`, and its id in
run records and `algorithms.toml` is `machine.moore_hodgson`. The facade reaches it as
`campion::machine_scheduling::moore_hodgson` with the default `machine-scheduling` feature.
Its α|β|γ class is 1‖ΣUj. Python reaches it as
`campion.machine_scheduling.moore_hodgson`, and C++ as
`campion::machine_scheduling::moore_hodgson`.

## What it does

Moore and Hodgson's algorithm solves 1‖ΣUj: jobs with processing times p_j and due dates
d_j on one machine, minimising the number of late jobs, those with C_j > d_j. Given a
`campion_machine_scheduling::Instance`, `moore_hodgson::solve` returns a `Sequence`:

- `order`, the jobs in the order the machine runs them;
- `schedule`, one piece per job in job order, back to back from time 0;
- `value`, the number of late jobs in the schedule, or 0 without jobs.

## The algorithm

The algorithm adds the jobs to an on-time set in non-decreasing order of due date, ties
broken by job id, and keeps the set's total processing time. When the job just added
would complete after its due date, it drops the longest job of the set, the one of largest
id among equally long jobs. A max-heap on processing time finds that job, so the algorithm
takes O(n log n) time for n jobs.

The schedule runs the jobs that remain in due-date order, all on time, then the dropped
jobs in id order. The rule is optimal because each drop keeps the largest set of the jobs
so far that can all be on time, and among such sets the one of least total processing
time (Brucker, Pinedo).

## Outcomes and errors

There is no α|β|γ dispatcher, so the algorithm checks its own class and returns a
`ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`, including one identical
  machine;
- `ReleaseDates` if some job has a release date after 0, which makes the problem
  1|rj|ΣUj, strongly NP-hard;
- `Precedences` if the instance has any precedence;
- `Objective` with the required and the found objective for anything but
  `Objective::LateJobs`. Weighted instances belong to the
  [Lawler-Moore dynamic program](machine-lawler-moore.md).

The instance builder requires a due date for every job under the number of late jobs, and
weights do not count under it. A preemptive instance is accepted, since without release
dates preemption cannot lower the number of late jobs on one machine, and the schedule
does not preempt. The value is a function of the instance, so permuting the jobs leaves it
unchanged.

## Tests

- On small generated 1‖ΣUj instances the value agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- On generated instances of up to 40 jobs with unit weights the Lawler-Moore program
  finds the same value.
- A property test shows that adding the jobs in another order leaves the value unchanged.
- An instance on one identical machine, with a release date, with a precedence or with
  another objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/late-jobs.machine --algorithm moore-hodgson
```

```text
status: Optimal
cost: 1
assignment: 0@0 7@0 2@0 3@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.machine`. The `cost` line gives the number of late jobs
and the `assignment` line each job's placement in file order as `start@machine`.
`--algorithm` is required; `smith`, `edd`, `lawler-moore` and `brute-force` choose the
other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object
of `machine` and `start`, and `--help` lists the exit codes. A file that cannot be read
and an instance outside the algorithm's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, Machines, Objective, moore_hodgson};

let mut builder = Instance::builder(Machines::Single, Objective::LateJobs);
for (processing_time, due_date) in [(2, 2), (3, 4), (1, 4)] {
    let job = builder.add_job(processing_time)?;
    builder.set_due_date(job, due_date)?;
}
let instance = builder.build()?;

let sequence = moore_hodgson::solve(&instance)?;
assert_eq!(sequence.order, [JobId::new(0), JobId::new(2), JobId::new(1)]);
assert_eq!(sequence.value, 1);
let solution = Solution::new(sequence.schedule, sequence.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.moore_hodgson` takes an `Instance`. This is the command line's
fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/late-jobs.machine")

sequence = machine_scheduling.moore_hodgson(instance)
print(sequence.order, sequence.schedule.starts, sequence.value)
```

```text
[0 2 3 1] [0 7 2 3] 1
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

`campion::machine_scheduling::moore_hodgson` takes a `machine_scheduling::Instance`. This is
the command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/late-jobs.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto sequence = machine_scheduling::moore_hodgson(*instance).ok().value();
// sequence->schedule().starts() holds 0, 7, 2 and 3, and value() is 1.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is a `Sequence`:
`order` is a span of the jobs in the order the machine runs them, `schedule` a `Schedule`
with one piece per job in job order, as spans `jobs`, `machines`, `starts` and `ends`, and
`value` the objective value; all match Rust's exactly. An instance outside the class gives
the `SolveError` that names the reason, such as `SolveError::WrongObjective`, and the
builder reports what it refuses as a `BuildError`. C++ has no checker, so to check a result,
use Rust's.

## Benchmarks

`benchmarks/machine-moore-hodgson.toml` holds three instances from
`campion_machine_scheduling::generators::generate`, of 100, 1,000 and 10,000 jobs on one
machine, with processing times up to 100 and due dates up to 25 per job, about half the
expected total processing time, so many jobs are late. The manifest test solves each
instance again, checks the schedule and compares it with the run record. Results are not
committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-moore-hodgson.toml > target/machine-moore-hodgson.jsonl
```

| Instance | Jobs | Late jobs | Microseconds |
|---|---:|---:|---:|
| `single-machine-sum-u-100-1.machine` | 100 | 32 | 58.000 |
| `single-machine-sum-u-1000-1.machine` | 1,000 | 303 | 122.417 |
| `single-machine-sum-u-10000-1.machine` | 10,000 | 2,895 | 1,412.750 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the algorithm's optimality proof and on agreement with
the brute-force oracle on small instances in the crate's tests, not on an independent check
of these values.

## References

- J. M. Moore, An n job, one machine sequencing algorithm for minimizing the number of
  tardy jobs, Management Science 15(1), 1968, which presents Hodgson's simplification.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1‖ΣUj.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the
  Moore-Hodgson algorithm.
