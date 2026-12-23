# McNaughton's wrap-around rule

Maturity: preview. The module is `campion_machine_scheduling::mcnaughton`, and its id in run
records and `algorithms.toml` is `machine.mcnaughton`. The facade reaches it as
`campion::machine_scheduling::mcnaughton` with the default `machine-scheduling` feature. Its
α|β|γ class is P|pmtn|Cmax. Python reaches it as
`campion.machine_scheduling.mcnaughton`, and C++ as
`campion::machine_scheduling::mcnaughton`.

## What it does

McNaughton's rule solves P|pmtn|Cmax: jobs with processing times p_j on m identical
machines, where a job may be interrupted and resumed on any machine but never runs on two
at once, minimising the makespan. Given a `campion_machine_scheduling::Instance`,
`mcnaughton::solve` returns a `ParallelSchedule`:

- `schedule`, the pieces ordered by job, then start, with each job in one or two pieces;
- `value`, the makespan max(p_max, ⌈Σp / m⌉), or 0 without jobs.

## The algorithm

No schedule completes sooner than C = max(p_max, ⌈Σp / m⌉): the longest job needs p_max
on its own, and the machines share Σp units of work. Since times are integers, so is the
optimum, and the bound rounds up.

The rule fills the machines in turn from time 0 to C, taking the jobs in id order. A job
that does not fit before C on its machine runs to C there, and its rest runs from time 0 on
the next machine. The rest ends before the first piece starts, because p_j ≤ C, so the job
never runs twice at once, and each job is split at most once, at an integer time. The total
work fits in m machines of length C, so no job spills past the last machine. The rule takes
O(n + m) time for n jobs on m machines.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::Makespan`;
- `NonPreemptive` if the instance does not allow preemption, since the schedule preempts.

## Tests

- On generated preemptive instances of up to 30 jobs on up to five machines, the makespan
  equals max(p_max, ⌈Σp / m⌉), the schedule passes the instance's checker and no job has
  more than two pieces.
- An instance on uniform machines, with a release date, with a precedence, with another
  objective or without preemption gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-preemptive.machine --algorithm mcnaughton
```

```text
status: Optimal
cost: 4
assignment: 0:0-3@0 1:0-1@1 1:3-4@0 2:1-4@1
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The `cost` line gives the makespan and the
`assignment` line each piece as `job:start-end@machine`, ordered by job, then start.
`--algorithm` is required; `--help` lists the other algorithms.

`--json` prints the run record instead of the summary, with each piece as an object of
`job`, `machine`, `start` and `end`, and `--help` lists the exit codes. A file that cannot
be read and an instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, mcnaughton};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
for time in [3, 2, 3] {
    builder.add_job(time)?;
}
builder.allow_preemption();
let instance = builder.build()?;

let result = mcnaughton::solve(&instance)?;
assert_eq!(result.value, 4);
let solution = Solution::new(result.schedule, result.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.mcnaughton` takes an `Instance`. This is the command line's
fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/identical-preemptive.machine")

result = machine_scheduling.mcnaughton(instance)
print(result.schedule.starts, result.schedule.machines, result.value)
```

```text
[0 0 3 1] [0 1 0 1] 4
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is a
`ParallelSchedule`: `schedule` is a `Schedule`, whose pieces are read-only NumPy `int64`
arrays `jobs`, `machines`, `starts` and `ends`, and `value` is the objective value; all
match Rust's exactly. The pieces are ordered by job, then start, so a split job has two
entries. Everything that Rust refuses raises `ValueError` with Rust's message. Python has no
checker, so to check a result, use Rust's. The solve releases the GIL and runs to
completion.

## C++

`campion::machine_scheduling::mcnaughton` takes a `machine_scheduling::Instance`. This is
the command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/ParallelSchedule.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/identical-preemptive.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::mcnaughton(*instance).ok().value();
// result->schedule() has the pieces of jobs 0, 1, 1 and 2 on machines 0, 1, 0 and 1,
// from 0, 0, 3 and 1 to 3, 1, 4 and 4, and value() is 4.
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

`benchmarks/machine-mcnaughton.toml` holds three preemptive instances from
`campion_machine_scheduling::generators::generate`: 100 jobs on 5 machines, 1,000 on 20 and
10,000 on 100, with processing times up to 100. The manifest test solves each instance
again, checks the schedule and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-mcnaughton.toml > target/machine-mcnaughton.jsonl
```

| Instance | Jobs | Machines | Makespan | Microseconds |
|---|---:|---:|---:|---:|
| `identical-pmtn-cmax-100-5-1.machine` | 100 | 5 | 991 | 19.875 |
| `identical-pmtn-cmax-1000-20-1.machine` | 1,000 | 20 | 2,552 | 30.333 |
| `identical-pmtn-cmax-10000-100-1.machine` | 10,000 | 100 | 5,022 | 293.917 |

All three runs finished as optimal with no contradiction, and each matched its known
optimum. Each makespan equals max(p_max, ⌈Σp / m⌉) of its instance, a lower bound on every
schedule, so each is proven optimal.

## References

- R. McNaughton, Scheduling with deadlines and loss functions, Management Science 6(1),
  1959.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter, on
  P|pmtn|Cmax.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: McNaughton's
  wrap-around rule.
