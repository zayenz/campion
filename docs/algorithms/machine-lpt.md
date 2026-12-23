# The longest processing time rule

Maturity: preview. The module is `campion_machine_scheduling::lpt`, and its id in run
records and `algorithms.toml` is `machine.lpt`. The facade reaches it as
`campion::machine_scheduling::lpt` with the default `machine-scheduling` feature. Its α|β|γ
class is P‖Cmax. Python reaches it as
`campion.machine_scheduling.lpt`, and C++ as
`campion::machine_scheduling::lpt`.

## What it does

The longest processing time (LPT) rule approximates P‖Cmax: jobs with processing times
p_j on m identical machines, minimising the makespan, which is NP-hard. It is a heuristic
with a guarantee: its makespan is at most 4/3 − 1/(3m) times the optimum. Given a
`campion_machine_scheduling::Instance`, `lpt::solve` returns an `Approximation`:

- `schedule`, one piece per job in job order;
- `value`, the makespan of the schedule, or 0 without jobs;
- `lower_bound`, max(p_max, ⌈Σp / m⌉), which no schedule beats.

## The algorithm

LPT is [list scheduling](machine-list.md) with the jobs in non-increasing order of
processing time, ties broken by job id: each job starts on the machine that becomes free
first, the one of lowest id among machines free at once. Sorting dominates, so the rule
takes O(n log n) time for n jobs.

Graham's bound comes from the job j that completes last, which is the shortest job of the
list up to it. If p_j is above a third of the optimum, every machine holds at most two jobs
in an optimum, and LPT is then optimal. Otherwise list scheduling's argument gives a
makespan of at most Σp / m + (1 − 1/m)·p_j ≤ (4/3 − 1/(3m))·optimum. The bound is tight:
on two machines, jobs 3, 3, 2, 2 and 2 give 7 against the optimum 6.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::Makespan`.

A preemptive instance is accepted, and the schedule does not preempt.

## Tests

- On small generated P‖Cmax instances, the schedule passes the instance's checker, its
  makespan is within 4/3 − 1/(3m) of the brute-force oracle's optimum, and the lower bound
  equals max(p_max, ⌈Σp / m⌉) and never exceeds that optimum.
- The tight instance above checks the longest-first order and its makespan of 7.
- An instance on uniform machines, with a release date, with a precedence or with another
  objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine --algorithm lpt
```

```text
status: Feasible
cost: 7
assignment: 3@0 3@1 0@0 0@1 5@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The status is `Feasible`, since the rule proves no
optimum. The `cost` line gives the makespan and the `assignment` line each job's placement
in file order as `start@machine`. `--algorithm` is required; `--help` lists the other
algorithms.

`--json` prints the run record instead of the summary, with the lower bound as
`bound` and each placement as an object of `machine` and `start`, and `--help` lists
the exit codes. A file that cannot be read and an instance outside the rule's class print
an error and exit with code 1. `statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, Machines, Objective, lpt};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
for time in [1, 1, 2] {
    builder.add_job(time)?;
}
let instance = builder.build()?;

let approximation = lpt::solve(&instance)?;
assert_eq!((approximation.value, approximation.lower_bound), (2, 2));
let solution = Solution::new(approximation.schedule, approximation.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.lpt` takes an `Instance`. This is the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine")

approximation = machine_scheduling.lpt(instance)
print(approximation.schedule.starts, approximation.value, approximation.lower_bound)
```

```text
[3 3 0 0 5] 7 6
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is
an `Approximation`: `schedule` is a `Schedule` with one piece per job in job order, as
read-only NumPy `int64` arrays `jobs`, `machines`, `starts` and `ends`, `value` is the
makespan, and `lower_bound` is max(p_max, ⌈Σp / m⌉); all match Rust's exactly. Everything
that Rust refuses raises `ValueError` with Rust's message. Python has no checker, so to
check a result, use Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::machine_scheduling::lpt` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Approximation.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::lpt(*instance).ok().value();
// result->value() is 7 and lower_bound() 6.
```

`Instance::read` reads uncompressed files only, unlike the command line, and
`machine_scheduling::InstanceBuilder` builds the same instance in C++, with job ids as
`size_t` values counting from zero in the order of addition. The result is an
`Approximation`: `schedule` is a `Schedule` with one piece per job in job order, as spans
`jobs`, `machines`, `starts` and `ends`, `value` is the makespan and `lower_bound`
max(p_max, ⌈Σp / m⌉); all match Rust's exactly. An instance outside the class gives the
`SolveError` that names the reason, such as `SolveError::WrongObjective`, and the builder
reports what it refuses as a `BuildError`. C++ has no checker, so to check a result, use
Rust's.

## Benchmarks

`benchmarks/machine-lpt.toml` holds the three instances of `benchmarks/machine-list.toml`:
100 jobs on 5 machines, 1,000 on 20 and 10,000 on 100, with processing times up to 100, and
the same known values. LPT meets the lower bound on the two larger instances, which proves
its makespan optimal there. The manifest test solves each instance again, checks the
schedule and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-lpt.toml > target/machine-lpt.jsonl
```

| Instance | Jobs | Machines | Makespan | Lower bound | Known | Above bound | Microseconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `identical-cmax-100-5-1.machine` | 100 | 5 | 994 | 991 | 994 | 0.3% | 58.541 |
| `identical-cmax-1000-20-1.machine` | 1,000 | 20 | 2,552 | 2,552 | 2,552 | 0.0% | 119.792 |
| `identical-cmax-10000-100-1.machine` | 10,000 | 100 | 5,022 | 5,022 | 5,022 | 0.0% | 1,211.250 |

All three runs finished with a feasible schedule and no contradiction. LPT meets the lower
bound max(p_max, ⌈Σp / m⌉) on the two larger instances, which proves those makespans
optimal. On the 100-job instance it is 3 above the bound, and whether 994 is optimal is not
known.

## References

- R. L. Graham, Bounds on multiprocessing timing anomalies, SIAM Journal on Applied
  Mathematics 17(2), 1969.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the LPT rule.
