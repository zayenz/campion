# 2-SAT over strongly connected components

Maturity: preview. The module is `campion_graph::two_sat`, reached through the
facade as `campion::graph::two_sat`, and its id in run records is `graph.two_sat`.
Python reaches it as `campion.graph.two_sat`, and C++ as `campion::graph::two_sat`.

## What it does

A 2-SAT formula is a conjunction of clauses, each the disjunction of at most two
literals, where a literal is a variable or its negation. The problem asks for an
assignment of true or false to every variable that makes a literal of every clause true.
It is the satisfiability problem that stays polynomial: implications such as "if this
register is spilled, that one is not" are 2-SAT clauses.

`two_sat::Formula::new` takes a variable count and the clauses, each two `Literal`s over
variables numbered from zero, and refuses a literal beyond the variables, more than
`MAX_VARIABLES` variables or more than `MAX_CLAUSES` clauses with `FormulaError`. A
clause of one literal `l` is the clause `[l, l]`. `two_sat::solve` returns a
`Satisfiability`:

- `Satisfiable(assignment)`: a value per variable that satisfies every clause.
- `Unsatisfiable(cycle)`: an `ImplicationCycle`, a closed walk of implications from a
  literal to its negation and back, which proves that no assignment does. Each `Step`
  has a literal and the position of the clause that makes it imply the next step's
  literal.

The algorithm is Aspvall, Plass and Tarjan's, in O(n + m) time for n variables and m
clauses. The clause `a ∨ b` says that `¬a` implies `b` and that `¬b` implies `a`, so the
formula becomes a `Digraph` with a node per literal and two arcs per clause, and
`scc::strongly_connected_components` labels its components in a topological order of the
condensation. The formula is unsatisfiable exactly when a variable's two literals share
a component. Otherwise each variable is set so that its true literal's component comes
after its false literal's, which satisfies every clause. For the witness, it takes the
first variable whose literals share a component and joins a shortest path from `x` to
`¬x` with one back, each found by a breadth-first search inside the component. It runs
to completion, so a time limit does not stop it and the runner refuses a node limit.

Permuting the clauses can change which assignment or cycle it returns, but never whether
the formula is satisfiable.

## Checking a result

`Formula::check_assignment` confirms that an assignment has a value per variable and makes
a literal of every clause true. `Formula::check_cycle` confirms an `ImplicationCycle`:
each step's clause holds the negation of the step's literal and the next step's literal,
so the step's literal implies the next, and the cycle passes through the negation of its
first literal. Following the walk from `x` to `¬x` shows that `x` must be false, and on
from `¬x` back to `x` that it must be true. Both read the clauses alone, share nothing
with the search and take O(n + m) time. They reject a claim with `two_sat::Violation`,
which names the clause or step at fault.

## The oracle

`campion_graph::brute_force::is_satisfiable` tries every assignment. Above
`MAX_SATISFIABILITY_VARIABLES`, which is 20 variables, it returns `TooManyVariables`
without searching. Tests compare the solver with it on small random formulas, which
include unit clauses and clauses of a literal and its negation. At two clauses per
variable, from a fifth of the formulas of two variables to three quarters of those of 20
are unsatisfiable, so both answers are common.

## Command line

```sh
cargo run --release -p campion-cli -- graph two-sat crates/campion-graph/tests/fixtures/tiny-cnf.dimacs
```

```text
status: Feasible
summary: 0
assignment: false true false
```

`campion graph two-sat` reads a DIMACS `p cnf` file, which may be compressed as `.gz`,
`.xz` or `.zst`. The file needs an extension, but any extension will do. The reader is
the `dimacs-cnf` spec from the Iris format library, copied unchanged to
`crates/campion-graph/formats/`, so a clause may span lines, `c` starts a comment and a
line that starts with `%` ends the file, as in SATLIB. A clause of one literal is that
literal twice, and a clause of none or of three or more is an error that names the
clause by its number, counted from one:

```text
error: cannot read three.cnf: clause 2, `1 2 3 0`, has 3 literals, but 2-SAT takes one or two
```

The `summary` line is 0 for a satisfying assignment, because the problem has no objective.
The `assignment` line gives each variable's value, counting variables from zero. Here the
unit clause `-3` makes x3 false, `-1 3` then makes x1 false and `1 2` makes x2 true.

An unsatisfiable formula prints `status: Infeasible` and exits with code 3. The run
record has no place for the cycle of implications, which the library returns. `--json`
prints the run record instead of the summary, and `--help` lists the exit codes. A file
that cannot be read prints an error and exits with code 1. `statistics.nodes` is zero,
because it does not search.

`campion_graph::formats::cnf` reads and writes the files. The writer puts each clause on
a line of its own and writes a clause of two equal literals as a clause of one, so
reading what it writes returns an equal formula.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with its
`graph` feature.

```rust
use campion_graph::two_sat::{Formula, Literal, Satisfiability, solve};

let (x, y) = (Literal::positive(0), Literal::positive(1));
// x ∨ y, ¬x ∨ y and x ∨ ¬y hold only when x and y are both true.
let formula = Formula::new(2, vec![[x, y], [!x, y], [x, !y]])?;
let Satisfiability::Satisfiable(assignment) = solve(&formula) else {
    panic!("x = y = true satisfies it");
};
assert_eq!(assignment, [true, true]);
assert_eq!(formula.check_assignment(&assignment), Ok(()));

// Adding ¬x ∨ ¬y leaves no assignment.
let formula = Formula::new(2, vec![[x, y], [!x, y], [x, !y], [!x, !y]])?;
let Satisfiability::Unsatisfiable(cycle) = solve(&formula) else {
    panic!("every assignment breaks a clause");
};
assert_eq!(formula.check_cycle(&cycle), Ok(()));
```

## Python

`campion.graph.two_sat` takes a variable count and the clauses, each a sequence of one or
two signed literals, as a `p cnf` file writes them. This is the formula of the Rust
example:

```python
from campion import graph

# x1 or x2, not x1 or x2 and x1 or not x2 hold only when x1 and x2 are both true.
print(graph.two_sat(2, [[1, 2], [-1, 2], [1, -2]]))

# Adding not x1 or not x2 leaves no assignment.
cycle = graph.two_sat(2, [[1, 2], [-1, 2], [1, -2], [-1, -2]])
print(cycle.literals, cycle.clauses)
```

```text
[ True  True]
[ 1  2 -1  2] [1 3 0 2]
```

Variables count from one, unlike every other id in `campion.graph`, so that `-v` can
negate any variable `v`. A clause of one literal `l` is `l ∨ l`, and the rows of a NumPy
array of shape `(m, 2)` are clauses too. A satisfiable formula gives a read-only `bool`
array whose entry `i` is the value of variable `i + 1`. An unsatisfiable one gives an
`ImplicationCycle` with the steps of Rust's cycle as two read-only `int64` arrays:
`literals` holds each step's literal, signed, and `clauses` the position of its clause,
counting from zero. The results match Rust's exactly. Python has no checker, so to check
a result, use the Rust ones.

A clause of no literal or of more than two, a literal of 0 or of a variable beyond the
count, and a count above 2³¹ − 1 or outside 32 bits raise `ValueError`. A clause that is
not a sequence of integers raises `TypeError`, since nothing is cast implicitly. The solve
releases the GIL and runs to completion.

## C++

`campion::graph::TwoSatFormula::create` takes a variable count and the clauses as two
arrays of signed literals, as a `p cnf` file writes them, so that clause `i` is
`firsts[i] ∨ seconds[i]`. `TwoSatFormula::read` reads a `p cnf` file instead, and
`campion::graph::two_sat` solves either. This is the formula of the Rust example:

```cpp
#include <campion/graph/TwoSatFormula.hpp>
#include <campion/graph/TwoSatOutcome.hpp>
#include <campion/graph/free_functions.hpp>

namespace graph = campion::graph;

// x1 or x2, not x1 or x2 and x1 or not x2 hold only when x1 and x2 are both true.
const std::array<int32_t, 3> firsts{1, -1, 1};
const std::array<int32_t, 3> seconds{2, 2, -2};
auto formula = graph::TwoSatFormula::create(2, firsts, seconds).ok().value();
auto outcome = graph::two_sat(*formula).ok().value();
// outcome->is_satisfiable() is true and outcome->assignment() holds true and true.

// Adding not x1 or not x2 leaves no assignment.
const std::array<int32_t, 4> more_firsts{1, -1, 1, -1};
const std::array<int32_t, 4> more_seconds{2, 2, -2, -2};
formula = graph::TwoSatFormula::create(2, more_firsts, more_seconds).ok().value();
outcome = graph::two_sat(*formula).ok().value();
// outcome->cycle_literals() holds 1, 2, -1 and 2, and outcome->cycle_clauses() holds
// 1, 3, 0 and 2.
```

Variables count from one, unlike every other id in `campion::graph`, so that `-v` can
negate any variable `v`. A clause of one literal `l` repeats it, as `l ∨ l`. A
satisfiable formula gives an `assignment()` span of `bool` whose entry `i` is the value
of variable `i + 1`. An unsatisfiable one gives the steps of Rust's cycle as two spans:
`cycle_literals()` holds each step's literal as a signed `int32_t`, and `cycle_clauses()`
the `uint32_t` position of its clause, counting from zero. The spans live as long as the
outcome does, and those of the other case are empty. The results match Rust's exactly.
C++ has no checker, so to check a result, use the Rust ones.

`create` and `read` refuse their input with a `FormulaError`: `UnknownVariable` for a
literal of 0 or of a variable beyond the count, `LiteralCounts` for arrays of different
lengths, `TooManyVariables` and `TooManyClauses` for counts beyond 2³¹ − 1 and 2³⁰ − 1,
and, from `read`, `Layout` for a file that is not a `p cnf` file and `ClauseLength` for a
clause of no literal or of more than two. Any call returns `FormulaError::Panic` if
Campion panicked, which is a bug. The solve runs to completion.

## Measured results

These figures come from `benchmarks/graph-two-sat.toml`, which has a 60-second time
limit. They were measured at commit `eb5f629a` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/graph-two-sat.toml > target/graph-two-sat.jsonl
```

| Instance | Variables | Clauses | Cost | Microseconds |
|---|---:|---:|---:|---:|
| `planted-two-sat-20-40-1.dimacs` | 20 | 40 | 0 | 94 |
| `planted-two-sat-20000-40000-1.dimacs` | 20,000 | 40,000 | 0 | 3,986 |
| `planted-two-sat-200000-400000-1.dimacs` | 200,000 | 400,000 | 0 | 81,463 |

All three runs finished with an optimal outcome, matching the known value, and no
contradiction.

`benchmarks/graph-two-sat.toml` holds three formulas of 20, 20,000 and 200,000 variables
with two clauses per variable, from `campion_graph::generators::planted_two_sat`, which
draws each clause among those that a random planted assignment satisfies. A satisfying
assignment records cost 0, a summary, and an unsatisfiable formula infeasible, which the
benchmark's regression value 0 treats as a change, so every instance is satisfiable. The oracle
confirms the first one, and the manifest test checks the solver's assignment against
every clause of each.

## References

- B. Aspvall, M. F. Plass and R. E. Tarjan, A linear-time algorithm for testing the truth
  of certain quantified boolean formulas, Information Processing Letters 8(3), 1979.
- DIMACS, Satisfiability: suggested format, 1993, section 2.1.
