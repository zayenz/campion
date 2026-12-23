# Graham's list scheduling

Maturity: preview. The module is `campion_machine_scheduling::list`, and its id in run
records and `algorithms.toml` is `machine.list`. The facade reaches it as
`campion::machine_scheduling::list` with the default `machine-scheduling` feature. Its α|β|γ
class is P‖Cmax. Python reaches it as
`campion.machine_scheduling.list_scheduling`, and C++ as
`campion::machine_scheduling::list_scheduling`.

## What it does

List scheduling approximates P‖Cmax: jobs with processing times p_j on m identical
machines, minimising the makespan, which is NP-hard. It is a heuristic with a guarantee:
its makespan is at most 2 − 1/m times the optimum. Given a
`campion_machine_scheduling::Instance`, `list::solve` returns an `Approximation`:

- `schedule`, one piece per job in job order;
- `value`, the makespan of the schedule, or 0 without jobs;
- `lower_bound`, max(p_max, ⌈Σp / m⌉), which no schedule beats.

[LPT](machine-lpt.md) is list scheduling with the longest jobs first, and has the tighter
guarantee 4/3 − 1/(3m).

## The algorithm

The rule takes the jobs in id order and starts each on the machine that becomes free
first, the one of lowest id among machines free at once. A heap of machine free times makes
this O(n log m) for n jobs on m machines.

Graham's bound follows from the job j that completes last. Every machine is busy until j
starts, so j starts by (Σp − p_j) / m, and the makespan is at most
Σp / m + (1 − 1/m)·p_j. Both Σp / m and p_j are at most the optimum. The bound is tight:
m(m − 1) unit jobs followed by one job of length m give 2m − 1 against the optimum m.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a `ClassError`
naming the first reason it finds:

- `NonIdenticalMachines` for uniform or unrelated machines; one machine counts as one
  identical machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has precedences;
- `Objective` with the required and the found objective for anything but
  `Objective::Makespan`.

A preemptive instance is accepted, and the schedule does not preempt. The lower bound is
also the optimum of P|pmtn|Cmax, which [McNaughton's rule](machine-mcnaughton.md) reaches.

## Tests

- On small generated P‖Cmax instances, the schedule passes the instance's checker, its
  makespan is within 2 − 1/m of the brute-force oracle's optimum, and the lower bound
  equals max(p_max, ⌈Σp / m⌉) and never exceeds that optimum.
- A worked instance checks the job order and the placement on the machine free first.
- An instance on uniform machines, with a release date, with a precedence or with another
  objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine --algorithm list
```

```text
status: Feasible
cost: 7
assignment: 0@0 0@1 2@0 2@1 5@0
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
use campion_machine_scheduling::{Instance, Machines, Objective, list};

let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
for time in [1, 1, 2] {
    builder.add_job(time)?;
}
let instance = builder.build()?;

let approximation = list::solve(&instance)?;
assert_eq!((approximation.value, approximation.lower_bound), (3, 2));
let solution = Solution::new(approximation.schedule, approximation.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.list_scheduling` takes an `Instance`. This is the command line's
fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine")

approximation = machine_scheduling.list_scheduling(instance)
print(approximation.schedule.starts, approximation.value, approximation.lower_bound)
```

```text
[0 0 2 2 5] 7 6
```

`machine_scheduling.read_machine` reads uncompressed files only, unlike the command line,
and `machine_scheduling.InstanceBuilder` builds the same instance in Python. The result is
an `Approximation`: `schedule` is a `Schedule` with one piece per job in job order, as
read-only NumPy `int64` arrays `jobs`, `machines`, `starts` and `ends`, `value` is the
makespan, and `lower_bound` is max(p_max, ⌈Σp / m⌉); all match Rust's exactly. Everything
that Rust refuses raises `ValueError` with Rust's message. Python has no checker, so to
check a result, use Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::machine_scheduling::list_scheduling` takes a `machine_scheduling::Instance`. This
is the command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Approximation.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/identical-makespan.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto result = machine_scheduling::list_scheduling(*instance).ok().value();
// result->schedule().starts() holds 0, 0, 2, 2 and 5, value() is 7 and lower_bound() 6.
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

`benchmarks/machine-list.toml` holds three instances from
`campion_machine_scheduling::generators::generate`: 100 jobs on 5 machines, 1,000 on 20 and
10,000 on 100, with processing times up to 100. It shares them with
`benchmarks/machine-lpt.toml`. Each known value is the better makespan of list scheduling
and LPT: an optimum where it meets the lower bound, and a best bound on the 100-job
instance, where it does not. The manifest test solves each instance again, checks the
schedule and compares it with the run record. Results are not committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-list.toml > target/machine-list.jsonl
```

| Instance | Jobs | Machines | Makespan | Lower bound | Known | Above bound | Microseconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `identical-cmax-100-5-1.machine` | 100 | 5 | 1,035 | 991 | 994 | 4.4% | 4.792 |
| `identical-cmax-1000-20-1.machine` | 1,000 | 20 | 2,610 | 2,552 | 2,552 | 2.3% | 45.583 |
| `identical-cmax-10000-100-1.machine` | 10,000 | 100 | 5,075 | 5,022 | 5,022 | 1.1% | 484.375 |

All three runs finished with a feasible schedule and no contradiction. List scheduling is
1.1 to 4.4% above the lower bound max(p_max, ⌈Σp / m⌉), and so at most that far above the
optimum, where its guarantee of 2 − 1/m allows 80 to 99%. The known values are LPT's
makespans: optima on the two larger instances, where they meet the bound, and on the 100-job
instance the best known makespan, whose optimality is not known.

## References

- R. L. Graham, Bounds for certain multiprocessing anomalies, Bell System Technical
  Journal 45(9), 1966.
- P. Brucker, Scheduling Algorithms, Springer: the parallel-machine chapter.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: list scheduling.
