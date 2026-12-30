# PBQP brute-force solver

Maturity: preview. The module is `campion_pbqp::brute_force`, reached through
the facade as `campion::pbqp::brute_force`, and its id in run records is
`pbqp.brute_force`.

## What it does

`brute_force::solve` tries every assignment of options to nodes and keeps the
cheapest. A finished search proves its answer: the outcome is optimal, or
infeasible if every assignment has an infinite cost. Among assignments of equal
cost it keeps the first in lexicographic order, so its answer is deterministic.
Costs are summed from the original tables, so the reported cost is in the
scale of the instance.

If `Limits` stop the search early, the outcome is feasible with the best
assignment so far, or unknown if none had a finite cost.

## Its limit

`MAX_ASSIGNMENTS` is 2^30 (1,073,741,824). The number of assignments is the
product of the nodes' option counts. Above the limit `solve` returns
`TooManyAssignments` without searching, so 30 nodes with two options each are
accepted and 31 are refused. On the command line this prints an error and exits
with code 1.

The solver does no pruning or reduction, so its time grows with the number of
assignments and the size of the instance. At the rates measured below, an
instance at the limit would take a few minutes.

## When to use it

Use it for small instances, and as the family's oracle: to get a proven optimum
to compare other solvers and tests with. It is not a practical solver for
instances of real size.

## Command line

```sh
cargo run --release -p campion-cli -- pbqp solve --algorithm brute-force crates/campion-pbqp/tests/fixtures/tiny.pbqp
```

```text
status: Optimal
cost: 1.750000
assignment: 1 1
```

`campion pbqp solve` reads a `.pbqp` file, which may be compressed as `.gz`,
`.xz` or `.zst`, and solves it with `i64` costs, with `i128` costs under
`--cost-type i128` for an instance whose summed costs exceed `i64`, or with
lexicographic costs under `--cost-type lex` for a `cost lex W` file, at the
smallest fixed width of 2, 4 or 8 that holds `W`, or on the heap at width `W`
if `W` is above 8. `--json`
prints the run record instead of the summary, and `--help` lists the exit
codes. The command sets no time limit, so it runs until the search finishes.
Without `--algorithm` it runs the default exact solver of the cost type,
[`pbqp.dfs_bab_wdeg_edac_lap`](pbqp-dfs-bab-wdeg-edac-lap.md) for `i64` and
`i128` and [`pbqp.dfs_bab_wdeg_edac`](pbqp-dfs-bab-wdeg-edac.md) for `lex`.

## Python

`campion.pbqp` builds a graph from NumPy arrays and solves it. This is the
instance of the command-line example, with costs scaled to integers:

```python
import numpy as np
from campion import pbqp

builder = pbqp.GraphBuilder()
first = builder.add_node(np.array([150, 25]))
second = builder.add_node(np.array([50, 100]))
builder.add_edge(first, second, np.array([[0, 200], [150, 50]]))

result = pbqp.solve(builder.build(), config="brute_force", time_limit=60.0)
print(result.status, result.cost, result.assignment)
```

```text
Status.Optimal 175 [1, 1]
```

The dtype of the arrays chooses the cost type, which must be `int64` or
`float64`, and nothing is cast implicitly. To forbid a choice, use
`pbqp.INF` in an `int64` array and `math.inf` in a `float64` array. An `int64`
result is exact. A `float64` `Status.Optimal` means best under floating-point
arithmetic and is never certified.

Above `MAX_ASSIGNMENTS` `solve` raises `TooManyAssignmentsError`, a `ValueError`,
without searching. Reaching `time_limit` is a result and not an exception, with
the status `Status.Feasible` or `Status.Unknown`. Ctrl-C has no effect until a
solve returns, so set `time_limit` for a large graph.

## C++

The headers under `campion/pbqp/` build a graph from spans and solve it, and
`Campion::campion` is the CMake target to link. This is the same instance again:

```cpp
#include <campion/pbqp/Int64GraphBuilder.hpp>
#include <campion/pbqp/free_functions.hpp>

#include <array>
#include <cstdint>
#include <iostream>

namespace pbqp = campion::pbqp;

int main() {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 2> first_costs{150, 25};
    const std::array<int64_t, 2> second_costs{50, 100};
    const std::array<int64_t, 4> matrix{0, 200, 150, 50};
    const auto first = builder->add_node(first_costs).ok().value();
    const auto second = builder->add_node(second_costs).ok().value();
    if (builder->add_edge(first, second, 2, 2, matrix).is_err()) {
        return 1;
    }
    const auto graph = builder->build().ok().value();

    const auto result = pbqp::solve(*graph, pbqp::Config::BruteForce, 60.0).ok().value();
    if (result->status() == pbqp::Status::Optimal) {
        std::cout << result->cost().value() << '\n';
    }
}
```

```text
175
```

`Int64GraphBuilder` and `Float64GraphBuilder` choose the cost type, and each has
its own graph and result classes. `add_edge` takes a matrix's `costs` in
row-major order, with rows for the first node. To forbid a choice, use
`pbqp::INF` with `int64_t` costs and `std::numeric_limits<double>::infinity()`
with `double` costs. `INF` in a `double` array is an ordinary large number. An
`int64_t` result is exact. A `double` `Status::Optimal` means best under
floating-point arithmetic and is never certified. `Config::BruteForce` is a
preview algorithm whose API may change.

Campion's calls do not throw. A refused call returns a `result` holding a
`BuildError` or `SolveError`. The example's `.value()` calls would throw
`std::bad_optional_access` on a refusal, so check `is_ok()` where one is
possible. Above `MAX_ASSIGNMENTS` `solve` returns
`SolveError::TooManyAssignments` without searching, and an invalid time limit is
`SolveError::InvalidTimeLimit`. An infeasible graph and a reached time limit are
results, so read `status()`: `assignment()`, `cost()` and `bound()`, the lower
bound, return `std::nullopt` when there is no value, and `direction()` is
`Direction::Minimise`. `time_limit` is in seconds, and
`std::nullopt` sets none. `statistics().elapsed` is also in seconds. The
`Panic` errors report a bug in Campion, after which the builder or graph should
be discarded.

## Measured results

These figures come from `benchmarks/pbqp-generated.toml`, which has a 60-second
time limit. They were measured at commit `344d7dc9` on an Apple M1 Max with 10
logical cores and 64 GiB of memory, running macOS. To reproduce them, run this
from a clean checkout. The output is evidence, so it is not committed.

```sh
just bench > target/pbqp-generated.jsonl
```

| Instance | Assignments | Optimum | Seconds |
|---|---:|---:|---:|
| `uniform-12-1` | 3,456 | -267 | 0.004 |
| `uniform-12-2` | 55,296 | -1023 | 0.005 |
| `uniform-16-1` | 331,776 | -789 | 0.051 |
| `uniform-16-2` | 221,184 | -1644 | 0.037 |
| `uniform-20-1` | 15,925,248 | -1337 | 3.128 |
| `uniform-20-2` | 2,654,208 | -1732 | 0.673 |

All six runs finished with a proven optimum. The manifest's known values came
from this solver, so they are regression values: agreement with them catches
regressions but does not validate the solver. The solution checker and fixtures with hand-computed
optima do that.
