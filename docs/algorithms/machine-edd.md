# Jackson's EDD rule

Maturity: preview. The module is `campion_machine_scheduling::edd`, and its id in run
records and `algorithms.toml` is `machine.edd`. The facade reaches it as
`campion::machine_scheduling::edd` with the default `machine-scheduling` feature. Its α|β|γ
class is 1‖Lmax. Python reaches it as
`campion.machine_scheduling.edd`, and C++ as
`campion::machine_scheduling::edd`.

## What it does

Jackson's earliest due date rule solves 1‖Lmax: jobs with processing times p_j and due
dates d_j on one machine, minimising the maximum lateness max (C_j − d_j). Given a
`campion_machine_scheduling::Instance`, `edd::solve` returns a `Sequence`:

- `order`, the jobs in the order the machine runs them;
- `schedule`, one piece per job in job order, back to back from time 0;
- `value`, the maximum lateness of the schedule, or 0 without jobs.

## The algorithm

The rule runs the jobs in non-decreasing order of due date, with ties broken by job id.
Sorting takes O(n log n) time for n jobs.

The order is optimal by an exchange argument: if job j runs just before job k with
d_k < d_j, swapping them completes k earlier and j when k completed, at which time j is no
later than k was, since d_j > d_k. Any order can be sorted into EDD order by such swaps
without raising the maximum lateness.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a
`ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`, including one identical
  machine;
- `ReleaseDates` if some job has a release date after 0, which makes the problem
  1|rj|Lmax, strongly NP-hard;
- `Precedences` if the instance has any precedence;
- `Objective` with the required and the found objective for anything but
  `Objective::MaxLateness`.

The instance builder requires a due date for every job under the maximum lateness. A
preemptive instance is accepted, since without release dates preemption cannot lower the
maximum lateness on one machine, and the schedule does not preempt. The value is a
function of the instance, so permuting the jobs leaves it unchanged; the order permutes
along, and among equal due dates follows the new ids.

## Tests

- On small generated 1‖Lmax instances the value agrees with the brute-force oracle
  `machine.brute_force`, and the schedule passes the instance's checker.
- A property test shows that adding the jobs in another order leaves the value unchanged.
- A hand-solved instance pins the tie-breaking by job id.
- An instance on one identical machine, with a release date, with a precedence or with
  another objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/lateness.machine --algorithm edd
```

```text
status: Optimal
cost: 1
assignment: 2@0 0@0 5@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.machine`. The `cost` line gives the maximum lateness and
the `assignment` line each job's placement in file order as `start@machine`.
`--algorithm` is required; `smith` and `brute-force` choose the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object
of `machine` and `start`, and `--help` lists the exit codes. A file that cannot be read
and an instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, Machines, Objective, edd};

let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
for (processing_time, due_date) in [(3, 5), (2, 1), (1, 5)] {
    let job = builder.add_job(processing_time)?;
    builder.set_due_date(job, due_date)?;
}
let instance = builder.build()?;

let sequence = edd::solve(&instance)?;
assert_eq!(sequence.order, [JobId::new(1), JobId::new(0), JobId::new(2)]);
assert_eq!(sequence.value, 1);
let solution = Solution::new(sequence.schedule, sequence.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.edd` takes an `Instance`. This is the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/lateness.machine")

sequence = machine_scheduling.edd(instance)
print(sequence.order, sequence.schedule.starts, sequence.value)
```

```text
[1 0 2] [2 0 5] 1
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

`campion::machine_scheduling::edd` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/lateness.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto sequence = machine_scheduling::edd(*instance).ok().value();
// sequence->schedule().starts() holds 2, 0 and 5, and value() is 1.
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

`benchmarks/machine-edd.toml` holds three instances from
`campion_machine_scheduling::generators::generate`, of 100, 1,000 and 10,000 jobs on one
machine, with processing times up to 100 and due dates up to 50 per job, about the expected
total processing time. The manifest test solves each instance again, checks the schedule and
compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-edd.toml > target/machine-edd.jsonl
```

| Instance | Jobs | Maximum lateness | Microseconds |
|---|---:|---:|---:|
| `single-machine-lmax-100-1.machine` | 100 | 32 | 65.875 |
| `single-machine-lmax-1000-1.machine` | 1,000 | 1,797 | 84.208 |
| `single-machine-lmax-10000-1.machine` | 10,000 | 2,067 | 665.958 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the exchange argument and on agreement with the
brute-force oracle on small instances in the crate's tests, not on an independent check of
these values.

## References

- J. R. Jackson, Scheduling a production line to minimize maximum tardiness, Research
  Report 43, Management Science Research Project, University of California, Los Angeles,
  1955.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1‖Lmax.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the EDD rule.
