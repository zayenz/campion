# Giffler and Thompson's algorithm

Maturity: preview. The module is `campion_shop_scheduling::giffler_thompson`, and its
id in run records and `algorithms.toml` is `shop.giffler_thompson`. Its α|β|γ class is
J‖Cmax. The facade reaches it as `campion::shop_scheduling::giffler_thompson` with the
default `shop-scheduling` feature. Python reaches it as
`campion.shop_scheduling.giffler_thompson` and C++ as
`campion::shop_scheduling::giffler_thompson`.

## What it does

The algorithm builds a schedule of a job shop, or of a flow shop, which is a job shop whose
routes all follow machine id order, and aims for a short makespan. It is a heuristic: it
does not search, and its schedule need not be optimal. Given a
`campion_shop_scheduling::Instance` and a dispatching `Rule`, `giffler_thompson::solve`
returns a `giffler_thompson::Schedule`:

- `selection`, the machine orders as a `Selection`, which the instance's checker takes;
- `makespan`, the makespan of the semi-active schedule of the selection;
- `lower_bound`, max(largest job length, largest machine load). A job's operations run one
  after another, and so do a machine's, so no schedule is shorter.

`Schedule::into_outcome` turns the schedule into a `campion_core::Outcome`: optimal
when the makespan equals the lower bound, which proves it, and feasible with the bound
otherwise.

## The algorithm

The algorithm schedules one operation per step and appends it to its machine's order. The
schedulable operations are each job's first unscheduled one. Operation o can start at
es(o), the later of its job's and its machine's last completion, and complete at
ec(o) = es(o) + p(o). Each step:

1. picks the schedulable operation o* of least ec and its machine M, ties to an operation of
   positive length and then to the lowest operation id;
2. forms the conflict set: o* and every schedulable operation on M with es(o) < ec(o*);
3. schedules the operation of the conflict set that the rule prefers, ties to the lowest
   operation id, at its es.

The conflict set holds one operation per job, and a job's operations have consecutive ids,
so a tie goes to the lowest job id.

The rules are:

| Rule | `--rule` | Picks the operation |
|---|---|---|
| Shortest processing time | `spt` | of least processing time |
| Longest processing time | `lpt` | of greatest processing time |
| Most work remaining | `mwkr` | whose job has the greatest processing time left, its own included |
| Least work remaining | `lwkr` | whose job has the least processing time left, its own included |

MWKR is the default. On the four generated job shops of the manifest below and on a
generated 20-job, 5-machine flow shop, MWKR gave the shortest schedule of the four rules
every time (retained in the task evidence of `scheduling-038`).

Each step scans the n jobs, so a schedule of N operations takes O(N·n) time and O(N + m)
memory for m machines. Every operation starts as early as its job and machine orders allow,
so the start times are those of the semi-active schedule of the selection, which the
instance's checker recomputes.

The schedule is also active: no operation can start earlier without delaying another. No
unscheduled operation can complete before ec(o*), and the scheduled one starts before that,
so none fits in the gap ahead of it. Giffler and Thompson (1960) introduced the scheme.

Operations of zero length need two additions. One picked as o* has es(o*) = ec(o*), so step 2
adds it to the conflict set by name. It starts at ec(o*), so an operation of positive length
that completes then would fit ahead of it; step 1 picks the longer one instead.

## Outcomes and errors

There is no α|β|γ dispatcher, so the algorithm checks its own class. An open shop, whose
job orders it does not choose, gets `ClassError::Shop` with `Job` required and `Open`
found.

Times are `i64`, and the instance builder keeps the sum of all processing times below
`i64::MAX`, so no completion, work sum or bound overflows. An instance without operations
has makespan 0 and lower bound 0, and is reported optimal.

## Tests

- On small generated flow and job shops, with short times so that ties are common, every
  rule's selection passes the instance's checker and is no shorter than the brute-force
  oracle's optimum `shop.brute_force`, the lower bound never exceeds that optimum, and an
  optimal report has the optimum's makespan.
- On small random job shops with operations of zero length and jobs that skip machines, no
  operation of any rule's schedule can start earlier while the others stay in place.
- A hand-solved instance shows each rule picking its own operation from a conflict set, and
  another pins the tie-breaking by operation id.
- An instance whose bound no schedule meets is reported feasible with its bound.
- An open shop gets its `ClassError`.

## Command line

```sh
cargo run --release -p campion-cli -- shop solve crates/campion-shop-scheduling/tests/fixtures/three-routes.shop --algorithm giffler-thompson
```

```text
status: Feasible
cost: 8
machine orders: 0 4 8; 3 1 7; 6 2 5
lower bound: 7
```

The brute-force oracle proves 8 optimal on this instance, but the lower bound is 7, so the
algorithm cannot tell. `--rule` chooses the dispatching rule, `mwkr` by default; on this
instance `spt` and `lwkr` give 9. The `cost` line gives the makespan, and the
`machine orders` line each machine's operations in the order it runs them, machines
separated by semicolons. Operation ids count up from zero in file order.

`campion shop solve` reads Taillard's layout if the file ends in `.taillard`, the
OR-Library and JSPLIB job-shop layout if it ends in `.jobshop`, and Campion's native shop
format otherwise, any of them compressed as `.gz`, `.xz` or `.zst`. `--json` prints the run
record instead of the summary, with the rule under `solver.configuration.rule` and the lower
bound as `bound`. A file that cannot be read, a file with several instances and an open
shop print an error and exit with code 1. The algorithm runs to completion: it ignores
`--time-limit` and refuses `--node-limit`. `statistics.nodes` is zero.

## Rust

Depend on `campion-shop-scheduling`, or on the facade with its `shop-scheduling` feature,
which re-exports it as `campion::shop_scheduling`.

```rust
use campion_core::{Solution, SolutionChecker, Status};
use campion_shop_scheduling::giffler_thompson::{self, Rule};
use campion_shop_scheduling::{Instance, MachineId, Shop, Visit};

let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
let mut builder = Instance::builder(Shop::Job, 2);
builder.add_job(&[visit(0, 3), visit(1, 2)])?;
builder.add_job(&[visit(1, 4), visit(0, 1)])?;
let instance = builder.build()?;

let schedule = giffler_thompson::solve(&instance, Rule::Mwkr)?;
assert_eq!((schedule.makespan, schedule.lower_bound), (6, 6));
let solution = Solution::new(schedule.selection.clone(), schedule.makespan).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
assert_eq!(schedule.into_outcome().status(), Status::Optimal);
```

## Python

`campion.shop_scheduling.giffler_thompson` takes an `Instance` and a rule, named as by
`--rule` and `"mwkr"` by default. This is the command line's fixture:

```python
from campion import shop_scheduling

instance = shop_scheduling.read_shop("crates/campion-shop-scheduling/tests/fixtures/three-routes.shop")

found = shop_scheduling.giffler_thompson(instance, "mwkr")
schedule = found.schedule
print(found.status, [order.tolist() for order in schedule.machine_orders], schedule.starts, schedule.makespan)
print(found.lower_bound, found.statistics.nodes)
```

```text
Status.Feasible [[0, 4, 8], [3, 1, 7], [6, 2, 5]] [0 3 5 0 3 7 0 5 6] 8
7 0
```

The readers and `shop_scheduling.InstanceBuilder` are as the [Johnson's rule
page](shop-johnson.md#python) describes. The result is a `BoundedSchedule` with a `status`,
`Status.Optimal` or `Status.Feasible`, the `Schedule`, the `lower_bound` and the
`statistics`; all match Rust's exactly. An unknown rule raises `ValueError`, and so does an
open shop, with Rust's message. Python has no checker, so to check a result, use Rust's.
The solve releases the GIL and runs to completion.

## C++

`campion::shop_scheduling::giffler_thompson` takes a `shop_scheduling::Instance` and a
`shop_scheduling::Rule`, and `campion::shop_scheduling::makespan_lower_bound` gives the
bound that Rust's `lower_bound` holds. This is the command line's fixture:

```cpp
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/Rule.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

namespace shop_scheduling = campion::shop_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-shop-scheduling/tests/fixtures/three-routes.shop */;
auto instance = shop_scheduling::Instance::read(bytes).ok().value();

auto schedule = shop_scheduling::giffler_thompson(*instance, shop_scheduling::Rule::Mwkr).ok().value();
// schedule->makespan() is 8, machine_orders() holds 0 4 8 3 1 7 6 2 5, and
// shop_scheduling::makespan_lower_bound(*instance).ok().value() is 7.
```

The instance, its builder and readers, and the `Schedule` result are those of
[Johnson's rule](shop-johnson.md#c), and the result matches Rust's exactly. An open shop
gives `SolveError::WrongShop`. C++ has no checker, so to check a result, use Rust's.

## Benchmarks

`benchmarks/shop-giffler-thompson.toml` holds four job shops from
`campion_shop_scheduling::generators::generate`, of 10 jobs on 10 machines, 20 on 15, 50 on
20 and 100 on 20, with processing times up to 99. Each known value is a best known
makespan, the shortest of the four rules when the manifest was added; the optima are
unknown. The manifest test solves each instance again, checks the selection and compares it
and the lower bound with the run record. Results are not committed.

```sh
just bench benchmarks/shop-giffler-thompson.toml > target/shop-giffler-thompson.jsonl
```

The recorded run is from commit `34cbb831`, on an Apple M1 Max with rustc 1.98.1 in the default
release profile, at one-minute load averages of 5.1 to 9.2 on its 10 cores. It is from a clean
checkout, and no record reports a contradiction. Under the MWKR rule the four makespans were
881, 1,873, 3,425 and 5,985, each equal to its best known value, against lower bounds of 645,
1,180, 2,964 and 5,582. All four are feasible, and none meets its bound. No solve took
more than 3 ms.

## Later work

Two algorithms start from this one's MWKR schedule and report its lower bound or a better one.
[Tabu search](shop-tabu-search.md) improves it with N5 moves.
[Shifting bottleneck](shop-shifting-bottleneck.md) sequences one machine at a time, and takes
a machine's order from it when Carlier's sequence closes a cycle.

## References

- B. Giffler and G. L. Thompson, Algorithms for solving production-scheduling problems,
  Operations Research 8(4), 1960, doi:10.1287/opre.8.4.487.
