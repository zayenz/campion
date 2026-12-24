# Johnson's rule

Maturity: preview. The module is `campion_shop_scheduling::johnson`, and its id in run
records and `algorithms.toml` is `shop.johnson`. Its α|β|γ class is F2‖Cmax. The facade
reaches it as `campion::shop_scheduling::johnson` with the default `shop-scheduling`
feature. Python reaches it as `campion.shop_scheduling.johnson` and C++ as
`campion::shop_scheduling::johnson`.

## What it does

Johnson's rule solves F2‖Cmax: jobs that each visit machine 0 and then machine 1, with
processing times a_j on machine 0 and b_j on machine 1, minimising the makespan, the
largest completion. Given a `campion_shop_scheduling::Instance`, `johnson::solve` returns
a `PermutationSchedule`:

- `order`, the jobs in the order that both machines run them;
- `selection`, the machine orders of that job order as a `Selection`, which the
  instance's checker takes;
- `makespan`, the makespan of the semi-active schedule of the selection.

## The algorithm

The rule splits the jobs into those with a_j ≤ b_j and the rest. It runs the first group
in non-decreasing order of a_j, then the second in non-increasing order of b_j, with ties
in each group broken by job id. Both machines run the jobs in this one order, and each
operation starts as soon as its job and its machine allow. Sorting takes O(n log n) time
for n jobs, and scheduling the order O(n).

The order is optimal by Johnson's exchange argument. Some optimal schedule of F2‖Cmax
runs both machines in the same job order, and for adjacent jobs j before k, swapping them
cannot shorten the schedule when min(a_j, b_k) ≤ min(a_k, b_j). Johnson's order satisfies
this condition for every pair of jobs j before k.

## Outcomes and errors

There is no α|β|γ dispatcher, so the rule checks its own class and returns a
`ClassError` naming the first reason it finds:

- `Shop` with the required and the found shop type for a job shop or an open shop;
- `MachineCount` with the required and the found number of machines for a flow shop on
  one machine or on more than two.

Times are `i64`, and the instance builder keeps the sum of all processing times below
`i64::MAX`, so no completion overflows. An instance without jobs has makespan 0.

## Tests

- On small generated two-machine flow shops, with short times so that ties are common,
  the makespan agrees with the brute-force oracle `shop.brute_force`, and the selection
  passes the instance's checker.
- A hand-solved instance pins the tie-breaking by job id in both groups.
- A job shop, an open shop and flow shops on one and on three machines get their
  `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- shop solve crates/campion-shop-scheduling/tests/fixtures/two-machines.shop --algorithm johnson
```

```text
status: Optimal
cost: 12
machine orders: 4 0 2; 5 1 3
```

`campion shop solve` reads Taillard's layout if the file ends in `.taillard`, the
OR-Library and JSPLIB job-shop layout if it ends in `.jobshop`, and Campion's native shop
format otherwise, which `crates/campion-shop-scheduling/formats/shop.md` specifies. Any of
them may be compressed as `.gz`, `.xz` or `.zst`. A file with several instances, as a
Taillard file may hold, is an error. The `cost` line gives the makespan, and the
`machine orders` line each machine's operations in the order it runs them, machines
separated by semicolons. Operation ids count up from zero in file order, two per job
here. `--algorithm` is required; `neh` chooses the heuristic for flow shops of any number
of machines, `giffler-thompson` the one for flow and job shops, `tabu-search` the search
that improves its schedule, and `brute-force` the oracle.

`--json` prints the run record instead of the summary, with the machine orders as
`machine_orders`, and `--help` lists the exit codes. A file that cannot be read, a file
with several instances and an instance outside the rule's class print an error and exit
with code 1. The rule runs to completion: it ignores `--time-limit` and refuses
`--node-limit`. `statistics.nodes` is zero.

## Rust

Depend on `campion-shop-scheduling`, or on the facade, which re-exports it as
`campion::shop_scheduling` with the default `shop-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_shop_scheduling::{Instance, JobId, MachineId, Shop, Visit, johnson};

let mut builder = Instance::builder(Shop::Flow, 2);
for (first, second) in [(3, 6), (5, 2), (1, 2)] {
    builder.add_job(&[
        Visit { machine: MachineId::new(0), processing_time: first },
        Visit { machine: MachineId::new(1), processing_time: second },
    ])?;
}
let instance = builder.build()?;

let schedule = johnson::solve(&instance)?;
assert_eq!(schedule.order, [JobId::new(2), JobId::new(0), JobId::new(1)]);
assert_eq!(schedule.makespan, 12);
let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.shop_scheduling.johnson` takes an `Instance`. This is the command line's fixture:

```python
from campion import shop_scheduling

instance = shop_scheduling.read_shop("crates/campion-shop-scheduling/tests/fixtures/two-machines.shop")

found = shop_scheduling.johnson(instance)
schedule = found.schedule
print(found.order, [order.tolist() for order in schedule.machine_orders], schedule.starts, schedule.makespan)
```

```text
[2 0 1] [[4, 0, 2], [5, 1, 3]] [ 1  4  4 10  0  1] 12
```

`shop_scheduling.read_shop` reads uncompressed files only, unlike the command line, and
`read_jobshop` and `read_taillard` read the other two layouts.
`shop_scheduling.InstanceBuilder("flow", 2)` builds the same instance in Python, with one
`add_job` per job and its (machine, processing time) visits. The result is a
`PermutationSchedule`: `order` lists the jobs in the order both machines run them, and
`schedule` is a `Schedule` with `machine_orders`, one read-only NumPy `int64` array of
operation ids per machine, `starts`, each operation's start by operation id, and
`makespan`; all match Rust's exactly. Everything that Rust refuses, including an instance
outside the rule's class, raises `ValueError` with Rust's message. Python has no checker,
so to check a result, use Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::shop_scheduling::johnson` takes a `shop_scheduling::Instance`. This is the
command line's fixture:

```cpp
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

namespace shop_scheduling = campion::shop_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-shop-scheduling/tests/fixtures/two-machines.shop */;
auto instance = shop_scheduling::Instance::read(bytes).ok().value();

auto schedule = shop_scheduling::johnson(*instance).ok().value();
// schedule->makespan() is 12, machine_orders() holds 4 0 2 5 1 3, and
// machine_offsets() holds 0 3 6.
```

`Instance::read` reads the native shop format and `Instance::read_taillard` a Taillard
file with one instance, both uncompressed only, unlike the command line.
`shop_scheduling::InstanceBuilder` builds the same instance in C++: `create` takes the
`Shop` and the number of machines, and `add_job` a span of machines and a span of
processing times, one entry per visit. Job and operation ids are `size_t` values counting
from zero in the order of addition. The result is a `Schedule`: `machine_orders` is a span
of every machine's operations in the order it runs them, machine after machine, and
machine i's order runs from `machine_offsets()[i]` up to `machine_offsets()[i + 1]`;
`starts` gives each operation's start in operation id order, and `makespan` the makespan.
All match Rust's exactly. An instance outside the class gives `SolveError::WrongShop` or
`SolveError::WrongMachineCount`, the builder reports what it refuses as a `BuildError`,
and the readers as a `ReadError`. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/shop-johnson.toml` holds three instances from
`campion_shop_scheduling::generators::generate`, two-machine flow shops of 100, 1,000 and
10,000 jobs with processing times up to 99. Each known value is a regression value, the
rule's own result. The manifest test solves each instance again, checks the selection and
compares it with the run record. Results are not committed.

These figures were measured at commit `a9894ab` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with rustc 1.98.1 and the manifest's 60-second time limit.
The time is that of the solve alone, from one run of each instance. They were measured under
load: other work kept the load average near 395 during the runs, so the times show orders of
magnitude only; the makespans and their checks do not depend on load. To reproduce them, run
this from a clean checkout:

```sh
just bench benchmarks/shop-johnson.toml > target/shop-johnson.jsonl
```

| Instance | Jobs | Makespan | Milliseconds |
|---|---:|---:|---:|
| `flow-shop-2-100-1.shop` | 100 | 4,935 | 0.013 |
| `flow-shop-2-1000-1.shop` | 1,000 | 50,643 | 0.072 |
| `flow-shop-2-10000-1.shop` | 10,000 | 502,330 | 0.656 |

All three runs finished as optimal with no contradiction, and each matched its regression
value. On all three the makespan also equals a lower bound that needs no exchange argument.
With a and b a job's times on the first and second machine, no schedule is shorter than
max(Σa + min b, Σb + min a): the last job on the first machine still needs its b, and the
second machine waits for the a of the job it takes first.

## References

- S. M. Johnson, Optimal two- and three-stage production schedules with setup times
  included, Naval Research Logistics Quarterly 1, 1954.
- P. Brucker, Scheduling Algorithms, Springer: the shop-scheduling chapter, on F2‖Cmax.
- M. L. Pinedo, Scheduling: Theory, Algorithms, and Systems, Springer: Johnson's rule.
