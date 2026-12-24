# Tabu search with the N5 neighbourhood

Maturity: preview. The module is `campion_shop_scheduling::tabu_search`, and its id in
run records and `algorithms.toml` is `shop.tabu_search`. Its α|β|γ class is J‖Cmax. The
facade reaches it as `campion::shop_scheduling::tabu_search` with the default
`shop-scheduling` feature. Python reaches it as `campion.shop_scheduling.tabu_search` and C++ as
`campion::shop_scheduling::tabu_search`.

## What it does

The search improves a schedule of a job shop, or of a flow shop, which is a job shop whose
routes all follow machine id order. It implements the tabu-search core of Nowicki and
Smutnicki's TSAB (1996) with their N5 neighbourhood, and starts from the schedule of
[Giffler and Thompson's algorithm](shop-giffler-thompson.md) under the MWKR rule rather
than from TSAB's INSA. It is a heuristic: its schedule need not be optimal.

Given a `campion_shop_scheduling::Instance`, `tabu_search::Options` and
`campion_core::Limits`, `tabu_search::solve` returns a `tabu_search::Run`:

- `report`, a `campion_core::Report` whose outcome holds the best `Selection` found, and
  whose statistics count the iterations as nodes;
- `stop`, the `campion_core::StopReason` that ended the search.

## The neighbourhood

The search keeps its current schedule in a `DisjunctiveGraph`, which gives the makespan, a
critical path and the path's critical blocks: the maximal runs of path operations on one
machine. The path is the evaluator's deterministic one. It ends at the smallest operation id
that completes at the makespan, and walking back it takes a tight machine predecessor before
a tight job predecessor.

A move swaps two adjacent operations of a block. For a path of blocks B1 to Br, N5 holds, in
path order and without repeats:

- no move if r is 1;
- the last two operations of B1;
- the first two operations of Br;
- the first two and the last two operations of every other block, which are one move in a
  block of two;
- no move for a block of one operation.

The other swaps cannot shorten the schedule. A swap inside a block, or of the first two
operations of B1 or the last two of Br, keeps the block's operations together on their
machine and its other end in place. A path through the same operations with the same total
length therefore remains, and any path's length bounds the makespan from below. This holds
with operations of length zero as well.

An empty N5 proves the schedule optimal. If r is 1, the path lies on one machine, so the
makespan is at most that machine's load. If every block has one operation, consecutive path
operations are on different machines, so job arcs join them, the path is a stretch of one
job's route, and the makespan is at most that job's length. Either way the makespan meets
the lower bound, and the search has already stopped there.

With positive processing times no N5 swap closes a cycle. After a swap of u and v, a cycle
would need another path from u to v through some operation w, and then
head(v) ≥ head(u) + p(u) + p(w) > head(u) + p(u), which contradicts the tight arc from u to v
on the critical path (van Laarhoven, Aarts and Lenstra, 1992). With zero-length operations
the inequality is not strict, and a swap can close a cycle. `DisjunctiveGraph::swap` refuses
such a swap and leaves the graph as it was, and the search drops the move.

## Tabu list, aspiration and the choice of move

Each iteration evaluates every N5 move exactly: it makes the swap in the graph, reads the
makespan and swaps back. It then makes one move, even if it lengthens the schedule.

- **Tabu list.** After a move that swaps a with its machine successor b, the reverse swap of
  b and a is tabu. The list holds at most `Options::tenure` entries, 8 by default, and drops
  its oldest entry when it is full. A tenure of 0 makes no move tabu.
- **Aspiration.** A tabu move is still allowed if its makespan is below the best found so
  far. The start counts as found. Equal is not enough.
- **Choice.** The search makes the allowed move of least makespan, ties to the first in path
  order. When every move is tabu and none aspires, it makes the one whose list entry is
  oldest.

Three details are recalled from TSAB, not checked against the paper (*Unverified*): the
tenure of 8, the reversed pair as the tabu attribute, and the rule when every move is tabu.
As recalled, TSAB also rewrites the list in that case by repeating its newest entry, which
this search does not do.

## Budget and outcomes

One iteration, which evaluates N5 and makes one move, is one node. The search checks these
conditions before each iteration, in this order, and stops at the first that holds:

1. The best makespan meets the lower bound: `Completed`.
2. `Limits::nodes` or `Limits::time` is reached: `NodeLimit` or `TimeLimit`.
3. `Options::max_iterations`, 10,000 by default, is reached: `NodeLimit`, since the tighter
   of it and `Limits::nodes` applies.
4. Every N5 move closes a cycle: `Completed`.

The time limit covers the Giffler-Thompson start, which runs to completion first. A zero
node budget returns the start. Nothing but stopping depends on the clock, so with no time
limit the result depends only on the instance, the options and the node budget, and two
runs give the same schedule and node count.

The best schedule is `Optimal` when its makespan meets max(largest job length, largest
machine load), Giffler and Thompson's lower bound, and otherwise `Feasible` with that
bound. A search that ends because every move closes a cycle proves nothing. An open shop,
whose job orders the search does not choose, gets `ClassError::Shop` with `Job` required
and `Open` found.

## Evaluation cost

Each iteration makes every N5 swap in the graph and undoes it, so it makes 2k + 1 swaps for
k moves, and `DisjunctiveGraph::swap` recomputes the whole graph each time. That
recomputation takes almost all of the search's time.

The measurement ran the search for 1,000 iterations, with no time limit and from the MWKR
start, on two sets of eight job shops. The first set is generated with seed 1 and processing
times up to 99, in Taillard's eight sizes: 15 jobs on 15 machines, 20 on 15, 20 on 20, 30 on
15, 30 on 20, 50 on 15, 50 on 20 and 100 on 20. The second is Taillard's ta01, ta11, ta21,
ta31, ta41, ta51, ta61 and ta71, one of each size. The generated shop of 100 jobs met its
lower bound after 584 iterations and stopped there; every other run made all 1,000. Each
instance ran 5 times, with the instances interleaved. Timers around `swap` and around the
whole solve gave these results, where a figure for a set is the median over its instances of
each instance's median:

| | Generated | Taillard |
|---|---|---|
| Swaps per iteration | 12.0 to 19.0 | 13.2 to 21.0 |
| Share of the search's time in `swap` | 99.7% | 99.6% |
| Range of that share over the instances' medians | 99.5% to 99.8% | 98.8% to 99.7% |
| Range of that share over single runs | 89.4% to 99.9% | 96.8% to 99.8% |

No swap closed a cycle, since every time is positive.

An update of only the dirty cones was then built and measured against the whole
recomputation. The heads after a swap of u and its machine successor v can change only for
v and its descendants, and the tails only for u and its ancestors. The update ordered each
cone by a depth-first search, which also found any cycle before anything changed, and then
derived the makespan and critical path from all heads, as before. It matched an evaluation
from scratch after every accepted swap, and a rejected swap left every result intact. The
trajectories, node counts and best makespans were identical with and without it.

The update did not pay. The sizes of the two cones added up to 79% to 87% of the number of
operations, so the search that orders them costs about what it saves. The whole search with
the update was slower. The table gives the whole recomputation's time divided by the
update's, where a ratio below 1 means the update was slower:

| | Generated | Taillard |
|---|---|---|
| Median over the instances' medians | 0.74 | 0.78 |
| Range of the instances' medians | 0.60 (100 by 20) to 1.02 (15 by 15) | 0.62 (ta51) to 1.01 (ta01) |
| Instances whose median is below 1 | 7 of 8 | 7 of 8 |

The update needed a median of at least 1.3 and no instance slower beyond noise to stay. It
was therefore left out, and `swap` still recomputes the whole graph. The next lever is to
evaluate a move without making and undoing it, as Later work describes.

There were three sessions: the generated set's shares, its comparison with and without the
update, and the Taillard set's comparison, whose runs without the update also give its
shares. All measured the change that added `shop.tabu_search`: the generated set on top of
commit 5e5824e8, and the Taillard set on top of commit a9894ab9, which added Taillard's
instances. Between the two sets, the search's code changed only in names and in when the
tabu list is first allocated. All were built with rustc 1.98.1 in the default release
profile on an Apple M1 Max. Other work shared the machine, with load averages of 374 to 396
on its 10 cores, so these are readings under load. The shares and ratios come from within
and between interleaved runs, which holds up better under load than absolute times do. The
task evidence of `scheduling-039` keeps the raw runs, the instrumentation, the harness and
the update as a patch.

## Tests

- On small generated flow and job shops, and on small job shops with zero-length operations
  and jobs that skip machines, each schedule passes the instance's checker, is no longer
  than the Giffler-Thompson start and no shorter than the brute-force oracle's optimum, and
  an optimal report has the optimum's makespan.
- A hand-worked instance whose critical path has blocks of three, two, three, one and three
  operations has exactly the N5 moves above, and the two swaps that N5 leaves out at the
  path's ends do not shorten it.
- A hand-worked trace of six iterations shows a shorter move refused as tabu, a later tabu
  move taken by aspiration, and the oldest-entry rule twice. The same instance pins the best
  makespan at node budgets 0 to 4.
- A hand-worked instance with zero-length operations has one N5 move, which closes a cycle,
  so the search ends after no iteration.
- Two runs on a generated 15 by 15 job shop under 300 nodes give the same schedule and node
  count, and a 200 ms time limit stops a run on a 20 by 15 job shop.
- `max_iterations`, a schedule that meets the bound, and an open shop each end the search as
  described.

## Command line

```sh
cargo run --release -p campion-cli -- shop solve crates/campion-shop-scheduling/tests/fixtures/three-routes.shop --algorithm tabu-search --node-limit 100
```

```text
status: Feasible
cost: 8
machine orders: 0 4 8; 3 1 7; 6 2 5
lower bound: 7
```

The brute-force oracle proves 8 optimal on this instance, but the lower bound is 7, so the
search cannot tell and runs until the node limit. `--node-limit` counts iterations and
`--time-limit` stops the search with the best schedule found. Without either it runs 10,000
iterations. `--json` prints the run record, with `tenure` and `max_iterations` under
`solver.configuration`, the iteration count as `statistics.nodes`, and the reason the
search ended as `stop`. The command takes no tenure or iteration options.

The formats, errors and exit codes are those of
[Giffler and Thompson's algorithm](shop-giffler-thompson.md#command-line).

## Rust

Depend on `campion-shop-scheduling`, or on the facade with its `shop-scheduling` feature,
which re-exports it as `campion::shop_scheduling`.

```rust
use campion_core::{Limits, Status, StopReason};
use campion_shop_scheduling::tabu_search::{self, Options};
use campion_shop_scheduling::{Instance, MachineId, Shop, Visit};

let visit = |machine, processing_time| Visit { machine: MachineId::new(machine), processing_time };
let mut builder = Instance::builder(Shop::Job, 3);
builder.add_job(&[visit(2, 6), visit(0, 6), visit(1, 4)])?;
builder.add_job(&[visit(2, 5), visit(0, 9), visit(1, 2)])?;
builder.add_job(&[visit(0, 5), visit(2, 1), visit(1, 1)])?;
let instance = builder.build()?;

// Giffler-Thompson gives 30; the fourth iteration reaches the optimum, 23.
let limits = Limits { time: None, nodes: Some(4) };
let run = tabu_search::solve(&instance, Options::default(), limits)?;
assert_eq!(run.report.outcome.solution().unwrap().cost(), 23);
assert_eq!(run.report.outcome.status(), Status::Feasible);
assert_eq!(run.stop, StopReason::NodeLimit);
```

## Python

`campion.shop_scheduling.tabu_search` takes an `Instance` and the keyword arguments
`time_limit`, in seconds, and `node_limit`, in iterations. It takes no tenure or iteration
options, so a node limit above 10,000 changes nothing. This is the command line's example:

```python
from campion import shop_scheduling

instance = shop_scheduling.read_shop("crates/campion-shop-scheduling/tests/fixtures/three-routes.shop")

found = shop_scheduling.tabu_search(instance, node_limit=100)
schedule = found.schedule
print(found.status, [order.tolist() for order in schedule.machine_orders], schedule.makespan)
print(found.lower_bound, found.statistics.nodes)
```

```text
Status.Feasible [[0, 4, 8], [3, 1, 7], [6, 2, 5]] 8
7 100
```

The result is a `BoundedSchedule`, as [Giffler and Thompson's
algorithm](shop-giffler-thompson.md#python) returns, and matches Rust's exactly; the same
node limit without a time limit gives the same schedule and node count as the command
line. A negative, NaN, infinite or too large time limit raises `ValueError`, a negative node limit
`OverflowError`, and an open shop `ValueError` with Rust's message. The result does not
say why the search stopped. The solve releases the GIL.

## C++

`campion::shop_scheduling::tabu_search` takes a `shop_scheduling::Instance`, a time limit
and a node limit, and runs with the default options. This is the command line's fixture:

```cpp
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/SearchSchedule.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

namespace shop_scheduling = campion::shop_scheduling;

std::vector<uint8_t> bytes = /* the bytes of crates/campion-shop-scheduling/tests/fixtures/three-routes.shop */;
auto instance = shop_scheduling::Instance::read(bytes).ok().value();

auto found = shop_scheduling::tabu_search(*instance, std::nullopt, 5).ok().value();
// found->status() is Status::Feasible, found->schedule().makespan() is 8,
// found->lower_bound() is 7 and found->statistics().nodes is 5.
```

The result is a `SearchSchedule`: `schedule()` is the `Schedule` of
[Johnson's rule](shop-johnson.md#c), `status()` is `Status::Optimal` or `Status::Feasible`,
`lower_bound()` bounds the optimum, and `statistics()` gives the nodes and the seconds
elapsed. `time_limit` is in seconds, and `std::nullopt` sets no limit. A time limit that
is negative, not a number, infinite or too large gives `SolveError::InvalidTimeLimit`, and
an open shop gives `SolveError::WrongShop`. C++ does not report the stop reason. The
result matches Rust's exactly, except for the elapsed time. C++ has no checker, so to check
a result, use Rust's.

## Benchmarks

`benchmarks/shop-tabu-search.toml` holds the four generated job shops of the
Giffler-Thompson manifest, of 10 jobs on 10 machines, 20 on 15, 50 on 20 and 100 on 20,
with processing times up to 99. Its `node_limit` of 200 iterations makes each run do the
same work. Each known value is a best known makespan, the search's own at that budget when
the manifest was added; the optima are unknown. The manifest test runs each entry without
the time limit, checks the schedule, and compares it with the Giffler-Thompson makespan and
lower bound. Results are not committed.

```sh
just bench benchmarks/shop-tabu-search.toml > target/shop-tabu-search.jsonl
```

Three manifests run the search on public job shops, each with a node budget of 10,000
iterations, the search's default, which is meant to end every run, and a time limit of 300
seconds as a guard. Their headers cite the sources of the instances and of the known values,
with the date each was read and the disagreements between sources:

- `benchmarks/shop-tabu-search-jsplib.toml` holds JSPLIB's 82 classic instances: abz5 to abz9,
  ft06, ft10, ft20, la01 to la40, orb01 to orb10, swv01 to swv20 and yn1 to yn4. The runner
  fetches them from JSPLIB at a pinned commit. The known values come from the best-known
  bounds of ScheduleOpt's `benchmarks` repository, JSPLIB's successor, checked against
  optimizizer.com and JSPLIB's own table.
- `benchmarks/shop-tabu-search-dmu.toml` holds the 80 instances of Demirkol, Mehta and Uzsoy,
  dmu01 to dmu80, which the runner fetches from ScheduleOpt's `benchmarks` repository at a
  pinned commit. The known values come from optimizizer.com's DMU page, checked against
  ScheduleOpt's table.
- `benchmarks/shop-tabu-search-taillard.toml` holds Taillard's 80 job shops, ta01 to ta80,
  which `campion_shop_scheduling::generators::taillard` generates from his seeds. The known
  values come from optimizizer.com's Taillard page, checked against ScheduleOpt's table.

Each entry has a proven optimum where both of its sources close the instance, and otherwise
the best known makespan, with the best lower bound in a comment. The fetched files are never
committed; `campion-bench` keeps them in `target/bench-cache` and checks each against its
checksum.

```sh
just bench benchmarks/shop-tabu-search-jsplib.toml > target/shop-tabu-search-jsplib.jsonl
just bench benchmarks/shop-tabu-search-dmu.toml > target/shop-tabu-search-dmu.jsonl
just bench benchmarks/shop-tabu-search-taillard.toml > target/shop-tabu-search-taillard.jsonl
```

The shifting-bottleneck manifests of the same three sets share these entries and limits, and
[shop-shifting-bottleneck.md](shop-shifting-bottleneck.md#public-job-shops-against-tabu-search)
compares the two solvers' results on them.

The recorded run of all four manifests is from commit `34cbb831`, on an Apple M1 Max with rustc
1.98.1 in the default release profile, at one-minute load averages of 5.1 to 9.2 on its 10
cores. It is from a clean checkout, and no record reports a contradiction. On the generated set
the node limit stopped each run, with makespans of 802, 1,682, 3,155 and 5,739, each equal to
its best known value, against Giffler and Thompson's 881, 1,873, 3,425 and 5,985. On the public
sets 22 of JSPLIB's 82 runs, 3 of DMU's 80 and 8 of Taillard's 80 ended optimal, and the node
limit stopped the rest. Their status, stop, node count, makespan and bound equal those of each
of the three rounds of `scheduling-042`, so the results in
[shop-shifting-bottleneck.md](shop-shifting-bottleneck.md#public-job-shops-against-tabu-search)
stand for this commit.

## Later work

- TSAB's back-jump list, which returns to earlier good schedules with their unexplored
  moves, and its detection of cycles in the search trajectory (*Unverified*).
- INSA, TSAB's insertion start.
- A cheaper evaluation of each move, which [Evaluation cost](#evaluation-cost) shows to be
  the main cost: computing a move's makespan from the current heads and tails without
  making and undoing the swap, or an estimate of the longest path through the swapped pair,
  as Taillard and Balas and Vazacopoulos use (*Unverified*).

## References

- E. Nowicki and C. Smutnicki, A fast taboo search algorithm for the job shop problem,
  Management Science 42(6), 1996. The N5 definition, the tenure, the tabu attribute and the
  rule when every move is tabu are as recalled, *Unverified*.
- P. J. M. van Laarhoven, E. H. L. Aarts and J. K. Lenstra, Job shop scheduling by simulated
  annealing, Operations Research 40(1), 1992: a swap on a critical path closes no cycle
  (*Unverified*; the argument above is derived here).
- B. Giffler and G. L. Thompson, Algorithms for solving production-scheduling problems,
  Operations Research 8(4), 1960, doi:10.1287/opre.8.4.487.
