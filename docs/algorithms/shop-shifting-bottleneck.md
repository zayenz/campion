# Shifting bottleneck

Maturity: preview. The module is `campion_shop_scheduling::shifting_bottleneck`, and
its id in run records and `algorithms.toml` is `shop.shifting_bottleneck`. Its α|β|γ class
is J‖Cmax. The facade reaches it as `campion::shop_scheduling::shifting_bottleneck` with the
default `shop-scheduling` feature. Python reaches it as
`campion.shop_scheduling.shifting_bottleneck` and C++ as
`campion::shop_scheduling::shifting_bottleneck`.

## What it does

Shifting bottleneck shortens the makespan of a job shop, or of a flow shop, which is a job
shop whose routes all follow machine id order. It gives the machines orders one at a time.
Each time it solves a one-machine problem per remaining machine with Carlier's branch and
bound, gives the hardest machine its sequence, and then reoptimises the machines it has
already ordered. It is a heuristic: its schedule need not be optimal, but it is never longer
than the Giffler and Thompson schedule it starts from.

`shifting_bottleneck::solve(&instance, limits)` returns a `shifting_bottleneck::Run`:

- `report`, a `campion_core::Report` whose outcome holds the selection, as a `Selection`
  that the instance's checker takes, and whose statistics count Carlier nodes;
- `stop`, why the run ended;
- `steps`, every bottleneck and reoptimisation step in the order the run took them.

## The algorithm

The run starts from Giffler and Thompson's schedule under the MWKR rule
([shop-giffler-thompson.md](shop-giffler-thompson.md)), the incumbent. If that schedule
meets the lower bound max(largest job length, largest machine load), the run ends at once.
Otherwise it repeats a bottleneck step until every machine with operations has an order.

The disjunctive graph of the orders chosen so far gives each operation o a head r_o, the
longest path from time 0 to its start, and a tail q_o, the longest path from its completion
to the end, without its own processing time. A machine without an order is unsequenced: its
operations keep only their job arcs. A bottleneck step:

1. solves, for each machine without an order, in machine id order, the one-machine problem
   1|rj,qj|Cmax over its operations, each with its head, processing time and tail, with
   Carlier's branch and bound (`machine.carlier`'s `CarlierWorkspace`). The one-machine
   makespan is max (S_o + p_o + q_o) over the machine's operations;
2. takes as the bottleneck the machine of largest one-machine makespan, ties to the lowest
   machine id, and gives it Carlier's sequence, sorted by start and then by operation id;
3. reoptimises, once at least two machines have orders. A cycle visits the ordered machines
   in the order they got their orders. For each it removes the machine's order, solves its
   one-machine problem again on the heads and tails of the other orders, and takes the new
   sequence unless it closes a cycle or makes the selection longer; a tie takes the new
   sequence. Reoptimisation stops after a cycle that ends at the makespan it started from, or
   after 3 cycles (`MAX_REOPTIMISATION_CYCLES`).

A machine without operations needs no order and takes no step. Once every machine has an
order, the selection replaces the incumbent if its makespan is shorter. Reoptimisation never
lengthens the selection, so the final selection is the best complete one the run held.

A run of m machines takes m bottleneck steps, and so m(m+1)/2 one-machine solves in them,
and at most 3k reoptimisation solves after the step that orders the k-th machine. Each
reoptimisation solve also costs two or three evaluations of the graph, and each bottleneck
step one to three, at O(N + m) time each for N operations. A one-machine solve is a branch
and bound and can take exponential time, which the node limit caps. Without a time limit, a
run repeats exactly.

## Delayed precedences and cycles

The one-machine problem keeps heads and tails, but not the paths that join two of the
machine's operations through other machines, the delayed precedences. A sequence that runs j
before i while the selection holds a path from i to j closes a cycle, and a selection with a
cycle has no schedule.

The graph evaluates every order the run tries, since the next step needs its heads and tails,
and reports a cycle at no extra cost. The run handles one as follows:

- A bottleneck whose Carlier sequence closes a cycle takes its order from the incumbent
  instead. That order can conflict with the orders already accepted too, so it is evaluated as
  well. If it also closes a cycle, the run abandons the attempt and returns the incumbent,
  with the stop reason `Completed`.
- A reoptimised machine whose new sequence closes a cycle keeps its previous order, which is
  acyclic with the others.

After a cycle the graph holds no result, so the run evaluates it again once it has restored an
acyclic order. Every selection it holds, and so every result, is acyclic.

When every processing time is positive, Schrage's schedule, Carlier's first, does not reverse
such a pair i, j: j is released at least p_i after i, and i's tail is at least p_j longer
than j's. Only Carlier's branching, which raises heads and tails, can reverse it. An
operation of zero length is different: Carlier starts it at its head, even while another
operation runs, so it can sort ahead of an operation that reaches it by a path. Both cycle
fixtures below are of this kind. In seeded searches, no cycle occurred with positive times
(see Measurements).

## Lower bound

Before the first bottleneck has an order, the graph holds only job arcs. Any schedule of the
shop, restricted to one machine, is then a schedule of that machine's one-machine problem,
with a makespan no larger than the shop's. So the bound that Carlier returns for each machine
in the first step bounds the shop's optimal makespan. This holds for a solve that a limit cut
short too, whose bound is the smaller of its best makespan and its least open bound. Letting
operations of zero length overlap, as the one-machine problem does, only weakens the bound.

The reported bound is the largest of the first step's one-machine bounds and the
incumbent's bound. It is never below the incumbent's bound: an operation's head, processing
time and tail add up to its job's length, and a machine's one-machine makespan is at least its
load. The one-machine makespans of later steps depend on the orders chosen and bound nothing.

If the bound meets the incumbent after the first step, the run stops there with no steps,
since further solves could branch heavily and cannot improve a proven optimum.

## Limits and outcomes

A node is one node of Carlier's branch and bound, summed over every one-machine solve; graph
evaluations and the incumbent count nothing. Before each solve the run checks its limits, and
it passes the solve what is left of them. Carlier always evaluates its root, so the run calls
it only while at least one node is left, and the total never exceeds the budget. A solve that
the limits cut short ends the run, and its sequence is not used. The stop reason is
`NodeLimit` or `TimeLimit`.

The outcome is `Optimal` when the makespan meets the bound and `Feasible` with the bound
otherwise. It is never `Unknown`: a zero node budget returns the incumbent with no nodes.

An open shop gets `SolveError::OutsideClass`, with `Job` required and `Open` found. If the
processing times sum to more than `i64::MAX / 12`, the run returns `SolveError::TimeRange`
before any work. Every head and tail is at most that sum P, and so is a machine's work, so
the check keeps Carlier's range condition 4·(max |r| + max |q| + Σp) ≤ `i64::MAX` on every
machine.

## Tests

- On small generated flow and job shops, and on small job shops with operations of zero
  length and jobs that skip machines, the selection passes the instance's checker, is no
  longer than Giffler and Thompson's and no shorter than the brute-force optimum, the bound
  never exceeds the optimum, an optimal report has the optimum's makespan, and a second run
  gives the same outcome, nodes, stop and steps.
- A hand-worked fixture, `reoptimised.shop`, follows every bottleneck and reoptimisation step
  below.
- A job shop of 10 operations shows a bottleneck whose Carlier sequence closes a cycle and
  which takes Giffler and Thompson's order instead. A seeded search of 3 million small job
  shops, outside the tree, gave it as its smallest hit.
- A job shop of 12 operations shows the Giffler and Thompson order closing a cycle too, which
  abandons the attempt.
- A node budget of zero, or a spent time limit, returns Giffler and Thompson's schedule; a
  budget of 3 keeps the bound its three solves proved.
- `three-routes.shop` stops after the first step's bounds prove Giffler and Thompson's 8
  optimal.
- An empty shop and a single machine are proven optimal with no nodes, a machine without
  operations takes no step, and an open shop and an overlong instance are refused.

### The hand-worked fixture

`crates/campion-shop-scheduling/tests/fixtures/reoptimised.shop` has three jobs on three
machines. Operations 0, 1, 2 are job 0's, for 1, 2, 2 on machines 0, 2, 1; operations 3, 4, 5
job 1's, for 3, 4, 2 on machines 2, 0, 1; and operations 6, 7, 8 job 2's, for 4, 5, 3 on
machines 2, 0, 1. Giffler and Thompson's schedule takes 16, with machine orders 0 7 4; 8 2 5;
6 3 1, and the bound is 12, job 2's length.

1. With job arcs only, machine 0 has heads 0, 3, 4, times 1, 4, 5 and tails 4, 2, 3 for
   operations 0, 4, 7. Schrage's schedule runs them in that order and ends at 15, which
   Carlier's root closes. Machines 1 and 2 need 12 and 13. The bound rises to 15, and machine
   0 takes 0 4 7; the selection takes 15.
2. Machine 1 now has heads 3, 7, 12 and needs 15 with 2 5 8; machine 2 has tails 2, 12, 8 and
   needs 15 too. The tie goes to machine 1. Reoptimising machine 0, on tails 9, 5, 3, and
   machine 1 keeps 15, so cycling stops.
3. Machine 2, with tails 7, 12, 8, needs 16 with 3 6 1, and the selection takes 16. In the
   first cycle machine 0 keeps 0 4 7. Machine 1, on heads 9, 7, 12, gets 5 2 8, which brings
   the selection to 15, and machine 2 keeps 3 6 1. The second cycle changes nothing.

The result is 0 4 7; 5 2 8; 3 6 1 with makespan 15, which meets the bound and is optimal,
after 11 steps and 14 one-machine solves.

## Command line

```sh
cargo run --release -p campion-cli -- shop solve crates/campion-shop-scheduling/tests/fixtures/reoptimised.shop --algorithm shifting-bottleneck
```

```text
status: Optimal
cost: 15
machine orders: 0 4 7; 5 2 8; 3 6 1
```

On `three-routes.shop` the first step raises the bound from 7 to 8, Giffler and Thompson's
makespan, so the command prints that schedule as optimal.

`--node-limit` caps the Carlier nodes and `--time-limit` the seconds; either leaves a
feasible schedule. `--json` prints the run record, with the lower bound as `bound`, the node
count under `statistics.nodes`, and the reason the run ended under `stop`, such as
`{ "reason": "node_limit" }`. The file formats are those of the other `campion shop solve`
algorithms. A file that cannot be read, a file with several instances and an open shop print
an error and exit with code 1.

## Rust

Depend on `campion-shop-scheduling`, or on the facade with its `shop-scheduling` feature,
which re-exports it as `campion::shop_scheduling`.

```rust
use campion_core::{Limits, SolutionChecker, Status, StopReason};
use campion_shop_scheduling::shifting_bottleneck;
use campion_shop_scheduling::{Instance, MachineId, Shop, Visit};

let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
let mut builder = Instance::builder(Shop::Job, 3);
builder.add_job(&[visit(0, 1), visit(2, 2), visit(1, 2)])?;
builder.add_job(&[visit(2, 3), visit(0, 4), visit(1, 2)])?;
builder.add_job(&[visit(2, 4), visit(0, 5), visit(1, 3)])?;
let instance = builder.build()?;

let run = shifting_bottleneck::solve(&instance, Limits::default())?;
assert_eq!(run.stop, StopReason::Completed);
assert_eq!(run.report.outcome.status(), Status::Optimal);
let solution = run.report.outcome.solution().unwrap();
assert_eq!(solution.cost(), 15);
assert_eq!(instance.check(solution), Ok(()));
```

## Python

`campion.shop_scheduling.shifting_bottleneck` takes an `Instance` and the keyword arguments
`time_limit`, in seconds, and `node_limit`, in Carlier nodes. This is the command line's
example:

```python
from campion import shop_scheduling

instance = shop_scheduling.read_shop("crates/campion-shop-scheduling/tests/fixtures/reoptimised.shop")

found = shop_scheduling.shifting_bottleneck(instance)
schedule = found.schedule
print(found.status, [order.tolist() for order in schedule.machine_orders], schedule.makespan)
print(found.lower_bound, found.statistics.nodes)
```

```text
Status.Optimal [[0, 4, 7], [5, 2, 8], [3, 6, 1]] 15
15 14
```

The result is a `BoundedSchedule`, as [Giffler and Thompson's
algorithm](shop-giffler-thompson.md#python) returns, and matches Rust's exactly. It does
not give the steps or why the run stopped. A negative, NaN, infinite or too large time limit raises
`ValueError`, a negative node limit `OverflowError`, and an open shop or processing times
too large for the one-machine searches `ValueError` with Rust's message. The solve releases
the GIL.

## C++

`campion::shop_scheduling::shifting_bottleneck` takes a `shop_scheduling::Instance`, a time
limit and a node limit. This is the command line's fixture:

```cpp
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/SearchSchedule.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

namespace shop_scheduling = campion::shop_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-shop-scheduling/tests/fixtures/reoptimised.shop */;
auto instance = shop_scheduling::Instance::read(bytes).ok().value();

auto found = shop_scheduling::shifting_bottleneck(*instance, std::nullopt, std::nullopt).ok().value();
// found->status() is Status::Optimal, found->schedule().makespan() is 15, and
// machine_orders() holds 0 4 7 5 2 8 3 6 1.
```

The result is a `SearchSchedule`: `schedule()` is the `Schedule` of
[Johnson's rule](shop-johnson.md#c), `status()` is `Status::Optimal` or `Status::Feasible`,
`lower_bound()` bounds the optimum, and `statistics()` gives the nodes and the seconds
elapsed. `time_limit` is in seconds, and `std::nullopt` sets no limit. A time limit that
is negative, not a number, infinite or too large gives `SolveError::InvalidTimeLimit`, and
an open shop gives `SolveError::WrongShop`. Processing times that sum to more than
`INT64_MAX / 12` give `SolveError::TimeRange`. C++ reports neither the stop reason nor the
steps. The result matches Rust's exactly, except for the elapsed time. C++ has no checker,
so to check a result, use Rust's.

## Benchmarks

`benchmarks/shop-shifting-bottleneck.toml` holds the four generated job shops of
`shop-giffler-thompson.toml`, of 10 jobs on 10 machines, 20 on 15, 50 on 20 and 100 on 20,
with processing times up to 99. Each known value is shifting bottleneck's makespan when the
manifest was added. On the 100-job instance that makespan equals the largest machine load,
so it is recorded as the optimum; the other optima are unknown. The manifest test checks
each recorded selection with the instance's checker, checks that each run ended on its own,
and checks the makespan and the bound against Giffler and Thompson's.

```sh
just bench benchmarks/shop-shifting-bottleneck.toml > target/shop-shifting-bottleneck.jsonl
```

Three more manifests run shifting bottleneck on the public job shops of tabu search's
manifests: `shop-shifting-bottleneck-jsplib.toml` on JSPLIB's 82 classic instances,
`shop-shifting-bottleneck-dmu.toml` on the 80 of Demirkol, Mehta and Uzsoy, and
`shop-shifting-bottleneck-taillard.toml` on Taillard's 80. Below the solver line each is a
byte-for-byte copy of `shop-tabu-search-<set>.toml`: the same instances, checksums, sources,
known values, node limit of 10,000 and time limit of 300 seconds. A test of `campion-bench`
keeps each pair in step. The headers cite the sources and the date the known values were
read; the tabu-search manifests list where the sources disagree. The fetched files are never
committed.

```sh
just bench benchmarks/shop-shifting-bottleneck-jsplib.toml > target/shop-shifting-bottleneck-jsplib.jsonl
just bench benchmarks/shop-shifting-bottleneck-dmu.toml > target/shop-shifting-bottleneck-dmu.jsonl
just bench benchmarks/shop-shifting-bottleneck-taillard.toml > target/shop-shifting-bottleneck-taillard.jsonl
```

## Measurements

These counts are from the change that added `shop.shifting_bottleneck`, on top of commit
5e5824e8. Counts repeat exactly; the task evidence of `scheduling-041` keeps the harness
output. The recorded run of the four manifests is from commit `34cbb831`, on an Apple M1 Max
with rustc 1.98.1 in the default release profile, at one-minute load averages of 5.1 to 9.2 on
its 10 cores. It is from a clean checkout, and no record reports a contradiction. It gave the
makespans, bounds and node counts of this table, with the 100-job instance optimal and the
other three feasible.

| Instance | Giffler-Thompson | Shifting bottleneck | Ratio | Bound | Makespan / bound | One-machine solves | Carlier nodes |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 jobs, 10 machines | 881 | 778 | 0.883 | 700 | 1.111 | 159 | 253 |
| 20 jobs, 15 machines | 1873 | 1529 | 0.816 | 1352 | 1.131 | 459 | 1222 |
| 50 jobs, 20 machines | 3425 | 3079 | 0.899 | 2964 | 1.039 | 751 | 2521 |
| 100 jobs, 20 machines | 5985 | 5582 | 0.933 | 5582 | 1.000 | 659 | 5324 |

Every run ended on its own. No order closed a cycle on these instances. Of the reoptimisation
solves, 104 of 104, 329 of 339, 524 of 541 and 445 of 449 kept Carlier's sequence, and the
rest kept the previous order because the new one was longer. The first step raised the bound
above the largest load and job length on the 10-job and 20-job instances, from 645 to 700 and
from 1180 to 1352.

On 1,000 seeded job shops of 2 to 4 jobs on 2 to 4 machines, half of whose jobs skip
machines, with times from 0 to 5, shifting bottleneck reached the brute-force optimum on 951
and Giffler and Thompson on 767; it was shorter than Giffler and Thompson on 206 and proved
847 optimal. No order closed a cycle. With times from 1 to 5 the figures were 953, 690, 283
and 796. Of 200,000 seeded job shops of 3 to 8 jobs on 2 to 5 machines with times from 1 to
9, none had an order that closed a cycle. Of 3 million of 3 to 5 jobs on 2 to 4 machines with
times from 0 to 3, 129 had a bottleneck take Giffler and Thompson's order; with times from 1
to 3, none did.

Times are indicative only. Three interleaved runs of each manifest through `campion-bench`,
on an Apple M1 Max with rustc 1.98.1, were measured under load, at a load average of about
400 on 10 cores. Shifting bottleneck took a median of 1.2 ms, 11 ms, 54 ms and 0.64 s
(range 0.12 to 0.82 s) on the four instances, and Giffler and Thompson at most 3.2 ms.

### Public job shops, against tabu search

Both solvers ran each public manifest with a node limit of 10,000, but the node is not the
same unit. For shifting bottleneck it is a node of Carlier's branch and bound, summed over all
one-machine solves; for tabu search it is one iteration, which evaluates every N5 move on the
whole graph. The same number is not the same work, so this is a comparison at each solver's
manifest settings, not at equal effort.

These results are from the change that added the three public shifting-bottleneck manifests,
on top of commit e9c1a342. Deviation is the makespan's excess over the entry's optimum or best
known makespan. "Ended" counts runs that finished, that is, that no limit stopped, then runs
that the node limit stopped and runs that the time limit stopped. Tabu search finishes only
when its makespan meets its lower bound. A time is the median of an instance's three runs, and
the table gives the median and the maximum of those over the set.

| Set | Solver | Mean deviation | Max deviation | Reach best known | Ended (finished, node, time) | Median time | Max time |
|---|---|---:|---:|---:|---|---:|---:|
| JSPLIB, 82 | Tabu search | 3.77% | 26.72% (swv15) | 25 | 22, 60, 0 | 0.24 s | 1.46 s |
| JSPLIB, 82 | Shifting bottleneck | 6.46% | 19.60% (swv03) | 23 | 82, 0, 0 | 2.3 ms | 28 ms |
| DMU, 80 | Tabu search | 11.45% | 30.99% (dmu80) | 5 | 3, 77, 0 | 1.47 s | 3.43 s |
| DMU, 80 | Shifting bottleneck | 16.20% | 55.18% (dmu77) | 4 | 72, 8, 0 | 25 ms | 77 ms |
| Taillard, 80 | Tabu search | 3.85% | 10.07% (ta41) | 8 | 8, 72, 0 | 1.27 s | 4.82 s |
| Taillard, 80 | Shifting bottleneck | 9.43% | 18.93% (ta46) | 3 | 74, 6, 0 | 21 ms | 0.15 s |

Shifting bottleneck's makespan was shorter than tabu search's on 12 JSPLIB instances, equal
on 21 and longer on 49; on DMU the counts were 16, 2 and 62, and on Taillard 2, 3 and 75. Its
runs that finished used at most 8,372 nodes on JSPLIB (swv13), 9,993 on DMU (dmu79) and 7,473
on Taillard (ta59).

The node limit stopped shifting bottleneck on 14 instances: dmu63, dmu67, dmu69, dmu71, dmu75,
dmu76, dmu77 and dmu80, and ta71, ta73, ta75, ta78, ta79 and ta80, six of Taillard's ten
shops of 100 jobs. Each of these runs returned the schedule it started from: a separate
`shop.giffler_thompson` run gave the same machine orders on all 14. Only the bound shows their work:
the first step raised it above Giffler and Thompson's on all 8 DMU instances, and on ta73 from
5552 to 5568, the optimum. These 8 DMU runs have the set's 8 largest deviations, from 45.77%
to 55.18%; the other 72 deviate by at most 23.26%.

Each of the six manifests ran three times, in rounds that alternated which solver went first,
one set at a time under a shared lock that kept other timed work off the machine. The
makespans, bounds, node counts and stops were the same in all three rounds, and tabu search's
matched the records of `scheduling-040`, the change that added its public manifests. No run
reported a contradiction. The runs used rustc 1.98.1 on an Apple M1 Max. One-minute load
averages were 4.6 to 5.1 for JSPLIB, 4.6 to 78.6 for DMU and 14.7 to 29.7 for Taillard, so the
DMU and Taillard times were measured under load. Tabu search's median time was about 100 times
shifting bottleneck's on JSPLIB, and about 60 times on DMU and Taillard. The task evidence of
`scheduling-042` keeps the run records and scripts. The recorded run at commit `34cbb831`
gave the same status, stop, node count, makespan and bound on every public instance, for both
solvers.

## Choices of this implementation

Adams, Balas and Zawack's paper was not available when this was written, so the following
are this implementation's choices, not claims about the paper (*Unverified*):

- The bottleneck is the machine of largest one-machine makespan, which orders the machines
  as the largest one-machine Lmax with due dates from the current makespan would.
- Reoptimisation visits the machines in the order they got their orders, for at most 3
  cycles, and takes a new sequence when it does not lengthen the selection. The paper may
  use another order, such as decreasing one-machine makespan, and another limit.
- A bottleneck whose sequence closes a cycle falls back to Giffler and Thompson's order, and
  the run is abandoned when that fails too; a reoptimised machine keeps its previous order.
- The incumbent and the source of fallback orders is Giffler and Thompson's MWKR schedule.
- Only the first step's one-machine bounds enter the lower bound.

## Later work

- A one-machine solver that respects delayed precedences, after Dauzère-Pérès and Lasserre
  (1993) or Balas, Lenstra and Vazacopoulos (1995) (*Unverified*), or a repair that sorts
  Carlier's sequence topologically by its positions, would prevent the cycles instead of
  detecting them.
- The paper's enumerative variant, SB II, is not implemented.

## References

- J. Adams, E. Balas and D. Zawack, The shifting bottleneck procedure for job shop
  scheduling, Management Science 34(3), 1988, 391–401.
- J. Carlier, The one-machine sequencing problem, European Journal of Operational Research
  11(1), 1982, 42–47.
- B. Giffler and G. L. Thompson, Algorithms for solving production-scheduling problems,
  Operations Research 8(4), 1960.
