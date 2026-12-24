# NEH with Taillard's acceleration

Maturity: preview. The module is `campion_shop_scheduling::neh`, and its id in run
records and `algorithms.toml` is `shop.neh`. Its α|β|γ class is F|prmu|Cmax: it builds
permutation schedules only. The facade reaches it as `campion::shop_scheduling::neh` with
the default `shop-scheduling` feature. Python reaches it as `campion.shop_scheduling.neh`
and C++ as `campion::shop_scheduling::neh`.

## What it does

NEH is a constructive heuristic for the permutation flow shop: jobs that each visit
machines 0 to m − 1 in that order, minimising the makespan, the largest completion. Given
a `campion_shop_scheduling::Instance`, `neh::solve` returns a `PermutationSchedule`:

- `order`, the jobs in the order that every machine runs them;
- `selection`, the machine orders of that job order as a `Selection`, which the
  instance's checker takes;
- `makespan`, the makespan of the semi-active schedule of the selection.

The schedule need not be optimal. `campion_shop_scheduling::makespan_lower_bound` returns
the larger of the largest machine load and the longest job, which no schedule of any shop
beats.

## The algorithm

NEH (Nawaz, Enscore and Ham 1983) runs in two steps:

1. Order the jobs by non-increasing total processing time.
2. Take the jobs in that order, and insert each into the partial sequence at the position
   that gives the partial sequence the smallest makespan.

Ties are fixed as follows. Jobs with the same total keep job id order in step 1. When
several positions give the same smallest makespan in step 2, the job takes the first of
them, the one nearest the front. Identical jobs therefore end up in reverse id order.

Evaluating each of the k + 1 positions of an insertion into k jobs from scratch takes
O(k²m) time. Taillard's acceleration (1990) takes O(km) instead. It computes, for the
partial sequence, the head of each operation (its completion when every job runs as early
as it can) and its tail (the time from its start to the end of the schedule). Inserted at
position k, the new job completes on machine i at f(k, i) = max(f(k, i − 1), e(k − 1, i))
+ p(i), where e is the head of the job before it. The makespan of that insertion is then
the largest f(k, i) + q(k, i), where q is the tail of the job that now follows it. Heads
before the first position and tails after the last are 0. NEH with the acceleration takes
O(n²m) time for n jobs on m machines.

## Outcomes and errors

There is no α|β|γ dispatcher, so NEH checks its own class and returns a `ClassError`
`Shop`, with the required and the found shop type, for a job shop or an open shop. A flow
shop with any number of machines is accepted.

The runner adapter reports the schedule as optimal when its makespan equals
`makespan_lower_bound`, since the bound then proves it. Otherwise it reports the schedule
as feasible with that bound.

Times are `i64`, and the instance builder keeps the sum of all processing times below
`i64::MAX`, so no head, tail or completion overflows. An instance without jobs has
makespan 0.

## Tests

- On small generated flow shops of up to four jobs and three machines, with short times
  so that ties are common, the schedule passes the instance's checker, and its makespan is
  never below the brute-force oracle's optimum, which is never below the lower bound.
- On generated flow shops of up to twelve jobs and six machines, NEH returns the same job
  order as a direct implementation that evaluates the makespan of every insertion from
  scratch and takes the first smallest. The two orders match only if every insertion picks
  the same position.
- Three identical jobs pin both tie rules.
- A job shop and an open shop get their `ClassError`.
- The runner reports a schedule that meets the lower bound as optimal, and the command
  prints a longer one as feasible with the bound.

## Command line

```sh
cargo run --release -p campion-cli -- shop solve crates/campion-shop-scheduling/tests/fixtures/three-machines.shop --algorithm neh
```

```text
status: Feasible
cost: 15
machine orders: 3 6 0; 4 7 1; 5 8 2
lower bound: 10
```

`campion shop solve` reads the same files for every algorithm, as the
[Johnson's rule page](shop-johnson.md#command-line) describes. The `cost` line gives the
makespan, the `machine orders` line each machine's operations in the order it runs them,
and the `lower bound` line the bound. The order here is jobs 1, 2, 0: operations count up
from zero in file order, three per job. The brute-force oracle finds 15 as well on this
instance, but NEH cannot show that, so its status stays feasible.

`--json` prints the run record instead of the summary, with the bound as `bound`. A file
that cannot be read, a file with several instances and a shop other than a flow shop
print an error and exit with code 1. NEH runs to completion: it ignores `--time-limit` and
refuses `--node-limit`. `statistics.nodes` is zero.

## Rust

Depend on `campion-shop-scheduling`, or on the facade, which re-exports it as
`campion::shop_scheduling` with the default `shop-scheduling` feature.

```rust
use campion_core::{Solution, SolutionChecker};
use campion_shop_scheduling::{Instance, JobId, MachineId, Shop, Visit, makespan_lower_bound, neh};

let mut builder = Instance::builder(Shop::Flow, 3);
for times in [[3, 4, 2], [1, 5, 4], [4, 1, 3]] {
    let visits: Vec<Visit> = (0..3)
        .map(|machine| Visit { machine: MachineId::new(machine), processing_time: times[machine] })
        .collect();
    builder.add_job(&visits)?;
}
let instance = builder.build()?;

let schedule = neh::solve(&instance)?;
assert_eq!(schedule.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
assert_eq!(schedule.makespan, 15);
assert_eq!(makespan_lower_bound(&instance), 10);
let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
assert_eq!(instance.check(&solution), Ok(()));
```

## Python

`campion.shop_scheduling.neh` takes an `Instance`. This is the command line's fixture:

```python
from campion import shop_scheduling

instance = shop_scheduling.read_shop("crates/campion-shop-scheduling/tests/fixtures/three-machines.shop")

found = shop_scheduling.neh(instance)
schedule = found.schedule
print(found.order, [order.tolist() for order in schedule.machine_orders], schedule.starts, schedule.makespan)
```

```text
[1 2 0] [[3, 6, 0], [4, 7, 1], [5, 8, 2]] [ 5  8 13  0  1  6  1  6 10] 15
```

The readers and `shop_scheduling.InstanceBuilder` are as the [Johnson's rule
page](shop-johnson.md#python) describes. The result is a `PermutationSchedule` with the
job `order` and its `Schedule`, the same types as Johnson's rule returns; all match Rust's
exactly. `shop_scheduling.makespan_lower_bound(instance)` returns the lower bound, 10
here. A job or open shop raises `ValueError` with Rust's message. Python has no checker,
so to check a result, use Rust's. The solve releases the GIL and runs to completion.

## C++

`campion::shop_scheduling::neh` takes a `shop_scheduling::Instance`, and
`campion::shop_scheduling::makespan_lower_bound` bounds its optimum. This is the command
line's fixture:

```cpp
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

namespace shop_scheduling = campion::shop_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-shop-scheduling/tests/fixtures/three-machines.shop */;
auto instance = shop_scheduling::Instance::read(bytes).ok().value();

auto schedule = shop_scheduling::neh(*instance).ok().value();
// schedule->makespan() is 15, machine_orders() holds 3 6 0 4 7 1 5 8 2, and
// shop_scheduling::makespan_lower_bound(*instance).ok().value() is 10.
```

The instance, its builder and readers, and the `Schedule` result are those of
[Johnson's rule](shop-johnson.md#c), and the result matches Rust's exactly. A shop other
than a flow shop gives `SolveError::WrongShop`. C++ has no checker, so to check a result,
use Rust's.

## Benchmarks

`benchmarks/shop-neh.toml` holds four instances from
`campion_shop_scheduling::generators::generate`, flow shops of 20 jobs on 5 machines, 50 on
10, 100 on 20 and 200 on 20, with processing times up to 99. These are the sizes of four of
Taillard's classes, not Taillard's instances. The optima are unknown, so each known value
is NEH's own makespan, recorded as best known. None meets the lower bound. The manifest
test solves each instance again, checks the selection, and compares the makespan, the
machine orders and the bound with the run record. Results are not committed.

`benchmarks/shop-neh-taillard.toml` holds Taillard's 120 flow shops, ta001 to ta120, which
`campion_shop_scheduling::generators::taillard` generates from his published seeds. `just
crosscheck-taillard` fetches his files, which are not committed, and checks that every
generated instance equals the published one. The known values come from Taillard's table of
bounds and two later papers by Gmys and others, which the manifest header cites: 108 proven
optima and 12 best known makespans. The manifest test checks each schedule as above.

These figures were measured at commit `a9894ab` on an Apple M1 Max with 10 logical cores and
64 GiB of memory, running macOS, with rustc 1.98.1 and the manifests' 60-second time limit.
The time is that of the solve alone, from one run of each instance. They were measured under
load: other work kept the load average near 395 during the runs, so the times are noisy and
show orders of magnitude only; the makespans and their checks do not depend on load. To
reproduce them, run this from a clean checkout:

```sh
just bench benchmarks/shop-neh.toml > target/shop-neh.jsonl
just bench benchmarks/shop-neh-taillard.toml > target/shop-neh-taillard.jsonl
```

All 124 runs finished as feasible with no contradiction, each with the record's bound equal
to `makespan_lower_bound`. None met that bound, so none is reported optimal.

On the generated instances each makespan equals its recorded best known value:

| Instance | Jobs × machines | Makespan | Lower bound | Milliseconds |
|---|---:|---:|---:|---:|
| `flow-shop-5-20-1.shop` | 20 × 5 | 1,232 | 1,098 | 0.019 |
| `flow-shop-10-50-1.shop` | 50 × 10 | 3,191 | 2,900 | 0.106 |
| `flow-shop-20-100-1.shop` | 100 × 20 | 6,708 | 5,489 | 0.716 |
| `flow-shop-20-200-1.shop` | 200 × 20 | 11,740 | 10,676 | 2.878 |

On Taillard's instances the gap is NEH's makespan above the known value, as a percentage of
that value: the optimum where it is proven, and otherwise the best known makespan. The
column "Optima" counts the instances of each group whose known value is a proven optimum.
Over all 120 the mean gap is 3.38%, from 0.08% to 8.63%, and NEH matches no known value.
The times are the median and the range of each group. The largest values of ta071–ta080 and
ta091–ta100 are single slow runs under load.

| Instances | Jobs × machines | Optima | Mean gap | Gap range | Median ms | Range ms |
|---|---:|---:|---:|---:|---:|---:|
| ta001–ta010 | 20 × 5 | 10 | 3.30% | 0.44–7.22% | 0.012 | 0.010–0.193 |
| ta011–ta020 | 20 × 10 | 10 | 4.60% | 3.39–6.19% | 0.019 | 0.017–0.030 |
| ta021–ta030 | 20 × 20 | 10 | 3.73% | 1.75–5.53% | 0.037 | 0.034–0.070 |
| ta031–ta040 | 50 × 5 | 10 | 0.73% | 0.17–1.42% | 0.052 | 0.048–0.093 |
| ta041–ta050 | 50 × 10 | 10 | 5.07% | 2.83–6.26% | 0.092 | 0.090–0.338 |
| ta051–ta060 | 50 × 20 | 5 | 6.70% | 5.64–8.63% | 0.184 | 0.180–0.196 |
| ta061–ta070 | 100 × 5 | 10 | 0.53% | 0.08–1.52% | 0.175 | 0.174–0.180 |
| ta071–ta080 | 100 × 10 | 10 | 2.21% | 1.25–3.88% | 0.349 | 0.342–84.019 |
| ta081–ta090 | 100 × 20 | 4 | 5.77% | 4.26–6.88% | 0.714 | 0.705–0.780 |
| ta091–ta100 | 200 × 10 | 10 | 1.26% | 0.74–2.25% | 1.418 | 1.340–74.652 |
| ta101–ta110 | 200 × 20 | 9 | 4.58% | 3.78–5.42% | 3.073 | 2.779–5.279 |
| ta111–ta120 | 500 × 20 | 10 | 2.08% | 1.49–2.76% | 48.214 | 17.562–86.701 |

## References

- M. Nawaz, E. E. Enscore Jr. and I. Ham, A heuristic algorithm for the m-machine, n-job
  flow-shop sequencing problem, Omega 11(1), 91–95, 1983.
- E. Taillard, Some efficient heuristic methods for the flow shop sequencing problem,
  European Journal of Operational Research 47, 1990 (*Unverified*: the citation and the
  acceleration are as commonly reported; this page's description was not checked against
  the paper. The tests check that the accelerated insertion agrees with direct
  evaluation).
- E. Taillard, Benchmarks for basic scheduling problems, European Journal of Operational
  Research 64, 278–285, 1993: the generator and seeds of the benchmark instances.
