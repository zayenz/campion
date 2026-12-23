# NEH with Taillard's acceleration

Maturity: experimental. The module is `campion_shop_scheduling::neh`, and its id in run
records and `algorithms.toml` is `shop.neh`. Its α|β|γ class is F‖Cmax, and it builds
permutation schedules only. The facade reaches it as `campion::shop_scheduling::neh` with
the `shop-scheduling` feature, which is off by default. It has no Python or C++ interface
yet.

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

Depend on `campion-shop-scheduling`, or on the facade with its `shop-scheduling` feature,
which re-exports it as `campion::shop_scheduling`.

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

## Benchmarks

`benchmarks/shop-neh.toml` holds four instances from
`campion_shop_scheduling::generators::generate`, flow shops of 20 jobs on 5 machines, 50 on
10, 100 on 20 and 200 on 20, with processing times up to 99. These are the sizes of four of
Taillard's classes, not Taillard's instances. The optima are unknown, so each known value
is NEH's own makespan, recorded as best known. None meets the lower bound. The manifest
test solves each instance again, checks the selection, and compares the makespan, the
machine orders and the bound with the run record. Results are not committed, and no
measured figures are recorded yet.

`benchmarks/shop-neh-taillard.toml` holds Taillard's 120 flow shops, ta001 to ta120, which
`campion_shop_scheduling::generators::taillard` generates from his published seeds. `just
crosscheck-taillard` fetches his files, which are not committed, and checks that every
generated instance equals the published one. The known values come from Taillard's table of
bounds and two later papers by Gmys and others, which the manifest header cites: 108 proven
optima and 12 best known makespans. The manifest test checks each schedule as above.

```sh
just bench benchmarks/shop-neh.toml > target/shop-neh.jsonl
just bench benchmarks/shop-neh-taillard.toml > target/shop-neh-taillard.jsonl
```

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
