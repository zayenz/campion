# Smith's rule

Maturity: preview. The module is `campion_machine_scheduling::smith`, and its id in run
records and `algorithms.toml` is `machine.smith`. The facade reaches it as
`campion::machine_scheduling::smith` with the default `machine-scheduling` feature. Its
α|β|γ class is 1‖ΣwjCj. Python reaches it as
`campion.machine_scheduling.smith`, and C++ as
`campion::machine_scheduling::smith`.

## What it does

Smith's rule solves 1‖ΣwjCj: jobs with processing times p_j and weights w_j ≥ 0 on one
machine, minimising the weighted completion Σ w_j·C_j. Given a
`campion_machine_scheduling::Instance`, `smith::solve` returns a `Sequence`:

- `order`, the jobs in the order the machine runs them;
- `schedule`, one piece per job in job order, back to back from time 0;
- `value`, the weighted completion of the schedule.

## The algorithm

The rule runs the jobs in non-increasing order of w_j / p_j, the weighted shortest
processing time first, with ties broken by job id. A job of processing time 0 comes
first, in id order, because it completes at 0 there and costs nothing. The ratios are
compared by cross-multiplying in `i128`, so the order is exact. Sorting takes O(n log n)
time for n jobs.

The order is optimal by an exchange argument: swapping two adjacent jobs j before k
changes the cost by w_k·p_j − w_j·p_k, which is never negative when w_j / p_j ≥ w_k / p_k.
Any order can be sorted into Smith's order by such swaps without raising the cost.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a
`ClassError` naming the first reason it finds:

- `MachineEnvironment` for anything but `Machines::Single`, including one identical
  machine;
- `ReleaseDates` if some job has a release date after 0;
- `Precedences` if the instance has any precedence;
- `Objective` with the required and the found objective for anything but
  `Objective::WeightedCompletion`.

A preemptive instance is accepted, since without release dates preemption cannot lower
the weighted completion on one machine, and the schedule does not preempt. The value is a
function of the instance, so permuting the jobs leaves it unchanged; the order permutes
along, and among tied ratios follows the new ids.

## Tests

- On small generated 1‖ΣwjCj instances, with zero processing times and zero weights among
  them, the value agrees with the brute-force oracle `machine.brute_force`, and the
  schedule passes the instance's checker.
- A property test shows that adding the jobs in another order leaves the value unchanged.
- A property test shows that each order has non-increasing w_j / p_j, with jobs of time 0
  first and ties in id order, and a hand-solved instance pins the tie-breaking.
- An instance on one identical machine, with a release date, with a precedence or with
  another objective gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- machine solve crates/campion-machine-scheduling/tests/fixtures/weighted-completion.machine --algorithm smith
```

```text
status: Optimal
cost: 59
assignment: 1@0 5@0 0@0 7@0
```

`campion machine solve` reads Campion's native machine-scheduling format, which
`crates/campion-machine-scheduling/formats/machine.md` specifies, and which may be
compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will
do, and generated instances use `.machine`. The `cost` line gives the weighted completion
and the `assignment` line each job's placement in file order as `start@machine`.
`--algorithm` is required; `edd` and `brute-force` choose the other algorithms.

`--json` prints the run record instead of the summary, with each placement as an object
of `machine` and `start`, and `--help` lists the exit codes. A file that cannot be read
and an instance outside the rule's class print an error and exit with code 1.
`statistics.nodes` is zero.

## Rust

Depend on `campion-machine-scheduling`, or on the facade, which re-exports it as
`campion::machine_scheduling` with the default `machine-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_machine_scheduling::{Instance, JobId, Machines, Objective, smith};

let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
for (processing_time, weight) in [(4, 2), (2, 1), (1, 3)] {
    let job = builder.add_job(processing_time)?;
    builder.set_weight(job, weight)?;
}
let instance = builder.build()?;

let sequence = smith::solve(&instance)?;
assert_eq!(sequence.order, [JobId::new(2), JobId::new(0), JobId::new(1)]);
assert_eq!(sequence.value, 3 * 1 + 2 * 5 + 1 * 7);
let solution = Solution::new(sequence.schedule, sequence.value).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.machine_scheduling.smith` takes an `Instance`. This is the command line's fixture:

```python
from campion import machine_scheduling

instance = machine_scheduling.read_machine("crates/campion-machine-scheduling/tests/fixtures/weighted-completion.machine")

sequence = machine_scheduling.smith(instance)
print(sequence.order, sequence.schedule.starts, sequence.value)
```

```text
[2 0 1 3] [1 5 0 7] 59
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

`campion::machine_scheduling::smith` takes a `machine_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

namespace machine_scheduling = campion::machine_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-machine-scheduling/tests/fixtures/weighted-completion.machine */;
auto instance = machine_scheduling::Instance::read(bytes).ok().value();

auto sequence = machine_scheduling::smith(*instance).ok().value();
// sequence->order() holds 2, 0, 1 and 3, sequence->schedule().starts() 1, 5, 0 and 7,
// and value() is 59.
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

`benchmarks/machine-smith.toml` holds three instances from
`campion_machine_scheduling::generators::generate`, of 100, 1,000 and 10,000 jobs on one
machine, with processing times up to 100 and weights up to 10. The manifest test solves each
instance again, checks the schedule and compares it with the run record. Results are not
committed.

These figures were measured at commit `eaf96ec` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is that
of the solve alone, from one run of each instance. Other work kept the load average near 520
during the runs, so the times are noisy and show orders of magnitude only; the values and
their checks do not depend on load. To reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/machine-smith.toml > target/machine-smith.jsonl
```

| Instance | Jobs | Weighted completion | Microseconds |
|---|---:|---:|---:|
| `single-machine-sum-wc-100-1.machine` | 100 | 621,642 | 47.666 |
| `single-machine-sum-wc-1000-1.machine` | 1,000 | 63,839,637 | 165.333 |
| `single-machine-sum-wc-10000-1.machine` | 10,000 | 6,132,822,967 | 1,715.209 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. They are the solver's own results: the checker proves each schedule feasible, and
optimality on these sizes rests on the exchange argument and on agreement with the
brute-force oracle on small instances in the crate's tests, not on an independent check of
these values.

## References

- W. E. Smith, Various optimizers for single-stage production, Naval Research Logistics
  Quarterly 3, 1956.
- P. Brucker, Scheduling Algorithms, Springer: the single-machine chapter, on 1‖ΣwjCj.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: the WSPT rule.
