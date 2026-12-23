# Gale-Shapley

Maturity: preview. The module is `campion_stable_matching::gale_shapley`, reached through
the facade as `campion::stable_matching::gale_shapley`, and its id in run records is
`stable.gale_shapley`. Python reaches it as `campion.stable_matching.gale_shapley`, and C++
as `campion::stable_matching::gale_shapley`.

## What it does

`gale_shapley::stable_matching` takes a `campion_stable_matching::TwoSided` instance and
returns its proposer-optimal stable matching, as a `Vec<check::Pair>` in order of
proposer. Stable marriage is the case where every receiver has capacity one, and
hospitals/residents the case where some receiver has more: residents propose and
hospitals receive.

Lists are strict and may be incomplete, and acceptability is mutual, as the model
requires. Being unmatched ranks below every acceptable partner, so a stable matching may
leave agents unmatched. A pair blocks when both agents accept each other and each is
unmatched, under capacity, or prefers the other to its partner or to its worst assignee.
A matching is stable when no pair blocks.

Of all stable matchings, the proposer-optimal one gives every proposer the best partner
it has in any of them. It is unique, so the result does not depend on the order of the
proposals or on how the agents are numbered.

## The algorithm

Deferred acceptance, after Gale and Shapley:

1. Every proposer is free, and every receiver holds nobody.
2. A free proposer proposes to the best receiver it has not yet proposed to. A proposer
   whose list has run out stays unmatched.
3. The receiver holds the proposer if it has a free place. Otherwise it keeps the best
   proposers it has been offered, up to its capacity, and rejects the worst, which may be
   the one that just proposed. A rejected proposer is free again.
4. When no proposer is free, the held pairs are the matching.

Each receiver keeps a flag per entry of its list and a cutoff above the ranks it holds.
The cutoff only falls once the receiver is full, which it then stays, so a proposer ranked
at or below the cutoff is rejected at once, and finding the worst held proposer is a scan
down the list that never moves back up. Each proposer proposes at most once to each
receiver it lists, so a solve takes time and space linear in the total length of the
lists. It runs to completion, so it takes no limits.

## Checking a result

`TwoSided` implements `campion_core::SolutionChecker` with the pairs as the assignment.
The checker, in `campion_stable_matching::check`, confirms that the pairs are mutually
acceptable, that no agent is matched twice or a receiver over its capacity, and that no
pair blocks, in time linear in the total list length. It shares no code with the solve.

The recorded cost is the number of matched agents, counting a receiver once per pair, so
twice the number of pairs. By the rural hospitals theorem the same agents are matched in
every stable matching, so the cost does not depend on which stable matching a solver
finds.

## The oracle

`campion_stable_matching::brute_force::two_sided_stable_matchings` tries every matching
that respects the lists and capacities, keeps those the checker accepts, and returns the
proposer-optimal one first. Its registry entry is `stable.brute_force`, at experimental
level.

Tests compare Gale-Shapley with the oracle's first matching on 600 small generated
instances: marriage with more proposers, more receivers or neither, and
hospitals/residents, each with complete lists and with each pair acceptable with a chance
of 70% or 40%. They are equal, and every result passes the checker. A property test renames the
proposers and the receivers, and shows that the matching is renamed with them and keeps
its size.

## Command line

```sh
cargo run --release -p campion-cli -- stable-matching two-sided crates/campion-stable-matching/tests/fixtures/hospitals.stable
```

```text
status: Feasible
summary: 6
assignment: 1 1 2
```

`campion stable-matching two-sided` reads a `marriage` or `hospitals` file in Campion's
stable matching format, which `campion_stable_matching::formats` describes, and which may
be compressed as `.gz`, `.xz` or `.zst`. The file needs an extension, but any extension
will do; instances use `.stable`. Weights in the file are read and ignored. The
`assignment` line gives each proposer's receiver, counted from one as in the file, or 0
for an unmatched proposer, and the `summary` line the number of matched agents.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
A file that cannot be read, a roommates file and an instance that the model refuses print
an error and exit with code 1. `statistics.nodes` is zero, because the solve counts no
search nodes.

## Rust

Depend on `campion-stable-matching`, or on the facade, whose default `stable-matching`
feature includes it.

```rust
use campion_core::SolutionChecker;
use campion_stable_matching::check::Pair;
use campion_stable_matching::gale_shapley::stable_matching;
use campion_stable_matching::{AgentId, TwoSided};

// Three residents and two hospitals: hospital 0 has two places and hospital 1 one, and
// resident 2 accepts only hospital 1.
let ids = |ids: &[u32]| ids.iter().copied().map(AgentId::new).collect::<Vec<_>>();
let instance = TwoSided::new(
    vec![ids(&[0, 1]), ids(&[1, 0]), ids(&[1])],
    vec![ids(&[1, 0]), ids(&[0, 2, 1])],
    vec![2, 1],
)?;

let matching = stable_matching(&instance);
let pair = |proposer, receiver| Pair { proposer: AgentId::new(proposer), receiver: AgentId::new(receiver) };
assert_eq!(matching, [pair(0, 0), pair(1, 0), pair(2, 1)]);
assert_eq!(instance.recompute_cost(&matching), Ok(6));
```

## Python

`campion.stable_matching.gale_shapley` takes a `campion.stable_matching.TwoSided`, built
from each proposer's list of receivers, each receiver's list of proposers and an optional
capacity per receiver, one by default. This is the instance of the Rust example:

```python
from campion import stable_matching

# Three residents and two hospitals: hospital 0 has two places and hospital 1 one, and
# resident 2 accepts only hospital 1.
hospitals = stable_matching.TwoSided([[0, 1], [1, 0], [1]], [[1, 0], [0, 2, 1]], capacities=[2, 1])
print(stable_matching.gale_shapley(hospitals))
```

```text
[0 0 1]
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. `stable_matching.read` reads a
file in Campion's stable matching format instead, though not a compressed one.

The result is a read-only NumPy `int64` array with each proposer's receiver, or -1 for an
unmatched proposer, and matches Rust's exactly. Python has no checker, so to check a
result, use the Rust one. Everything that the model refuses raises `ValueError`, as does an
id or a capacity outside 32 bits. The solve releases the GIL.

## C++

`campion::stable_matching::gale_shapley` takes a `stable_matching::TwoSided`, built by a
`TwoSidedBuilder` from each proposer's list of receivers and each receiver's list of
proposers with its capacity, or read by `TwoSided::read`. This is the instance of the Rust
example:

```cpp
#include <campion/stable_matching/TwoSided.hpp>
#include <campion/stable_matching/TwoSidedBuilder.hpp>
#include <campion/stable_matching/TwoSidedMatching.hpp>
#include <campion/stable_matching/free_functions.hpp>

namespace stable_matching = campion::stable_matching;

// Three residents and two hospitals: hospital 0 has two places and hospital 1 one, and
// resident 2 accepts only hospital 1.
auto builder = stable_matching::TwoSidedBuilder::create();
builder->add_proposer(std::array<uint32_t, 2>{0, 1});
builder->add_proposer(std::array<uint32_t, 2>{1, 0});
builder->add_proposer(std::array<uint32_t, 1>{1});
builder->add_receiver(std::array<uint32_t, 2>{1, 0}, 2);
builder->add_receiver(std::array<uint32_t, 3>{0, 2, 1}, 1);

auto hospitals = builder->build().ok().value();
auto matching = stable_matching::gale_shapley(*hospitals).ok().value();
// matching->receivers() holds 0, 0 and 1.
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. Each `add_` call returns the new
agent's id, and no call keeps a span. `build` leaves the builder empty, even when it
refuses the lists with a `stable_matching::ModelError` such as `Asymmetric`. `read`
instead takes the bytes of a file in Campion's stable matching format, though not a
compressed one, and refuses a file of the other kind with `ReadError::OtherKind`.

The result's `receivers()` hold each proposer's receiver as an `int64_t`, or -1 for an
unmatched proposer, and match Rust's exactly. The span stays valid while the result lives.
C++ has no checker, so to check a result, use the Rust one. The only error the solve
returns is `SolveError::Panic`, for a bug.

## Measured results

These figures come from `benchmarks/stable-matching-gale-shapley.toml`, which has a 60-second
time limit. They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/stable-matching-gale-shapley.toml > target/stable-matching-gale-shapley.jsonl
```

| Instance | Proposers | Receivers | Matched agents | Microseconds |
|---|---:|---:|---:|---:|
| `hospitals-7-3-1.stable` | 7 | 3 | 12 | 3.791 |
| `marriage-300-1.stable` | 300 | 300 | 600 | 156.167 |
| `hospitals-5000-200-1.stable` | 5,000 | 200 | 8,138 | 790.084 |

All three runs finished with an optimal outcome and no contradiction.

`benchmarks/stable-matching-gale-shapley.toml` holds three instances generated by
`campion_stable_matching::generators::UniformTwoSided`: hospitals/residents with 7
residents and 3 hospitals and lists of about 70%, stable marriage of 300 by 300 with
complete lists, and hospitals/residents with 5,000 residents and 200 hospitals of up to 40
places and lists of about 5%. Every two-sided instance has a stable matching, so every
instance is feasible. The matched count is a summary, so every known value is a regression
value. The first comes from the oracle, and the others are the solver's own results
accepted by the checker. The manifest test
solves each instance again, checks the result, and compares the smallest with the oracle.

## References

- D. Gale and L. S. Shapley, College admissions and the stability of marriage, The
  American Mathematical Monthly 69, 1962.
- D. Gusfield and R. W. Irving, The Stable Marriage Problem: Structure and Algorithms,
  MIT Press, 1989.
- A. E. Roth, On the allocation of residents to rural hospitals: a general property of
  two-sided matching markets, Econometrica 54, 1986.
