# Stable roommates

Maturity: preview. The module is `campion_stable_matching::roommates`, reached through the
facade as `campion::stable_matching::roommates`, and its id in run records is
`stable.roommates`. Python reaches it as `campion.stable_matching.irving`, and C++ as
`campion::stable_matching::irving`.

## What it does

`roommates::stable_matching` takes a `campion_stable_matching::Roommates` instance, where
one set of agents rank each other, and returns a `roommates::RoommatesOutcome`:

- `Stable(pairs)`: a stable matching, each pair as `[lower id, higher id]`, in order of
  the lower id. Agents in no pair are unmatched.
- `Infeasible { parties }`: no stable matching exists, and `parties` is a stable
  partition that proves it, as [Checking a result](#checking-a-result) describes.

Unlike a two-sided instance, a roommates instance may have no stable matching, so
non-existence is an outcome and not an error.

Lists are strict and may be incomplete, and acceptability is mutual, as the model
requires. Being unmatched ranks below every acceptable partner, so a stable matching may
leave agents unmatched. A pair blocks when both agents accept each other and each is
unmatched or prefers the other to its partner. A matching is stable when no pair blocks.
Every stable matching of an instance matches the same agents (Gusfield and Irving,
section 4.5), so which one the solver finds does not change its size.

## The algorithm

Irving's algorithm, adapted to incomplete lists as in Gusfield and Irving, section 4.5,
and extended with Tan's odd parties:

1. Phase one. A free agent proposes to the first agent left on its list, which holds the
   proposal and deletes every agent it ranks below the proposer, together with its own
   entry in their lists. That frees the agent it held before. An agent whose list
   empties stays out: it is unmatched in every stable matching. Afterwards x is first on
   y's list exactly when y is last on x's, which makes the table stable.
2. Phase two. Following the sequence p_(i+1) = last(second(p_i)) from an agent with two
   entries until an agent repeats exposes a rotation, whose x-agents are the agents of
   the cycle. Eliminating it makes each x-agent's second entry delete every agent it
   ranks below that x-agent.
3. A singular rotation, one that is its own dual, cannot be eliminated without emptying
   a list. Its x-agents each have just two entries left, and the agents they rank first
   are the x-agents again. Its agents form an odd party, so they are set aside with their
   cyclic order, removed from the table, and the search continues on the rest.
4. When every list has at most one entry, the pairs left are a stable matching if no odd
   party was set aside. Otherwise the odd parties and those pairs are a stable partition.

An agent whose list empties in phase one is not the end of the story. With complete lists
a: b c d; b: c a d; c: a b d; d: a b c, phase one empties d's list, and phase two then
finds that a, b and c form an odd party, so no stable matching exists.

Phase one deletes each entry once, and its cursors only move inwards, so it takes time
linear in the total length of the lists. Phase two keeps Irving's search sequence between
rotations, as Gusfield and Irving describe, so each agent joins it once per entry it
loses. Each rotation's agents are compared by sorting them, which makes a solve take
O(m log n) time and O(m) space for n agents and lists of total length m, against the
O(m) of the source. It runs to completion, so it takes no limits.

## Checking a result

`Roommates` implements `campion_core::SolutionChecker` with the pairs as the assignment.
The checker, in `campion_stable_matching::check`, confirms that the pairs are mutually
acceptable, that no agent is matched twice and that no pair blocks, in time linear in the
total list length. It shares no code with the solve. The recorded cost is the number of
matched agents, twice the number of pairs.

`Roommates::check_no_stable_matching` checks the stable partition of an infeasible
outcome. Each party lists its agents in cyclic order: an agent's successor follows it and
its predecessor precedes it. The check confirms that no agent is in two parties, that
every agent lists its successor and ranks it no lower than its predecessor, that no pair
blocks when each agent counts its predecessor as its partner and agents in no party count
as unmatched, and that some party is odd with three or more agents. It reuses the
blocking-pair scan of the matching checker and takes time linear in the total list
length.

The check is independent of the solve, but what it proves rests on a theorem rather than
on the check itself. Tan (1991), for complete lists, and Tan and Hsueh (1995), for
incomplete ones, show that every stable partition of an instance has the same odd
parties. A stable matching, with its pairs as parties, is a stable partition without an
odd party, so an accepted partition with one shows that no stable matching exists. The
stable matching brief marks this certificate *Unverified* until the theorem is confirmed
against the sources; the oracle agreement below supports it on small instances.

## The oracle

`campion_stable_matching::brute_force::roommates_stable_matchings` tries every matching
that respects the lists, keeps those the checker accepts, and returns them all, which is
empty when no stable matching exists. Its registry entry is `stable.brute_force`, at
experimental level.

Tests compare the solver with the oracle on 720 small generated instances, of 4 to 9
agents, each with complete lists and with each pair acceptable with a chance of 70% or
40%. 129 of them have no stable matching. The solver finds a stable matching exactly when
the oracle does; every matching it returns passes the checker and is one of the oracle's,
and every partition it returns passes `check_no_stable_matching`. Further tests cover
an agent with an empty list, Gale and Shapley's four agents without a stable matching, an
odd cycle of five, a six-agent example with two stable matchings, an even rotation that
looks like an odd party, and tampered partitions, which the check refuses. A property
test renames the agents of instances of up to 40 agents, and shows that whether a stable
matching exists, and its size, do not change.

## Command line

```sh
cargo run --release -p campion-cli -- stable-matching roommates crates/campion-stable-matching/tests/fixtures/roommates.stable
```

```text
status: Feasible
summary: 4
assignment: 4 3 2 1
```

`campion stable-matching roommates` reads a `roommates` file in Campion's stable matching
format, which `campion_stable_matching::formats` describes, and which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do; instances
use `.stable`. Weights in the file are read and ignored. The `assignment` line gives each
agent's partner, counted from one as in the file, or 0 for an unmatched agent, and the
`summary` line the number of matched agents.

An instance without a stable matching prints `status: Infeasible` and exits with code 3.
The run record has no room for the stable partition, so only the library returns it.

```sh
cargo run --release -p campion-cli -- stable-matching roommates crates/campion-stable-matching/tests/fixtures/unstable-roommates.stable
```

```text
status: Infeasible
```

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
A file that cannot be read, a marriage or hospitals file and an instance that the model
refuses print an error and exit with code 1. `statistics.nodes` is zero, because the solve
counts no search nodes.

## Rust

Depend on `campion-stable-matching`, or on the facade, whose default `stable-matching`
feature includes it.

```rust
use campion_core::SolutionChecker;
use campion_stable_matching::roommates::{RoommatesOutcome, stable_matching};
use campion_stable_matching::{AgentId, Roommates};

let ids = |ids: &[u32]| ids.iter().copied().map(AgentId::new).collect::<Vec<_>>();
// Four agents: agent 3 accepts only agent 0.
let instance = Roommates::new(vec![ids(&[1, 3, 2]), ids(&[2, 0]), ids(&[0, 1]), ids(&[0])])?;

match stable_matching(&instance) {
    RoommatesOutcome::Stable(matching) => {
        assert_eq!(matching, [[AgentId::new(0), AgentId::new(3)], [AgentId::new(1), AgentId::new(2)]]);
        assert_eq!(instance.recompute_cost(&matching), Ok(4));
    }
    RoommatesOutcome::Infeasible { parties } => {
        // Not reached here; the parties prove that no stable matching exists.
        instance.check_no_stable_matching(&parties)?;
    }
}
```

## Python

`campion.stable_matching.irving` takes a `campion.stable_matching.Roommates`, built from
each agent's list of other agents. This is the instance of the Rust example, and then Gale
and Shapley's instance without a stable matching:

```python
from campion import stable_matching

# Four agents: agent 3 accepts only agent 0.
print(stable_matching.irving(stable_matching.Roommates([[1, 3, 2], [2, 0], [0, 1], [0]])))

# Agents 0 to 2 rank each other in a cycle, and everyone ranks agent 3 last.
unstable = stable_matching.Roommates([[1, 2, 3], [2, 0, 3], [0, 1, 3], [0, 1, 2]])
print(stable_matching.irving(unstable).parties)
```

```text
[3 2 1 0]
[[0, 1, 2]]
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. `stable_matching.read` reads a
file in Campion's stable matching format instead, though not a compressed one.

A stable matching is a read-only NumPy `int64` array with each agent's roommate, or -1 for
an unmatched agent. Without one the result is a `StablePartition`, whose `parties` are
lists of agent ids as in `RoommatesOutcome::Infeasible`. Both match Rust's exactly. Python
has no checker, so to check a result, use the Rust one. Everything that the model refuses
raises `ValueError`, as does an id outside 32 bits. The solve releases the GIL.

## C++

`campion::stable_matching::irving` takes a `stable_matching::Roommates`, built by a
`RoommatesBuilder` from each agent's list of other agents, or read by `Roommates::read`.
This is Gale and Shapley's instance without a stable matching:

```cpp
#include <campion/stable_matching/Roommates.hpp>
#include <campion/stable_matching/RoommatesBuilder.hpp>
#include <campion/stable_matching/RoommatesOutcome.hpp>
#include <campion/stable_matching/free_functions.hpp>

namespace stable_matching = campion::stable_matching;

// Agents 0 to 2 rank each other in a cycle, and everyone ranks agent 3 last.
auto builder = stable_matching::RoommatesBuilder::create();
builder->add_agent(std::array<uint32_t, 3>{1, 2, 3});
builder->add_agent(std::array<uint32_t, 3>{2, 0, 3});
builder->add_agent(std::array<uint32_t, 3>{0, 1, 3});
builder->add_agent(std::array<uint32_t, 3>{0, 1, 2});

auto unstable = builder->build().ok().value();
auto outcome = stable_matching::irving(*unstable).ok().value();
// outcome->status() is RoommatesStatus::Infeasible, outcome->party_agents() holds 0, 1
// and 2, and outcome->party_offsets() 0 and 3.
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. Each `add_` call returns the new
agent's id, and no call keeps a span. `build` leaves the builder empty, even when it
refuses the lists with a `stable_matching::ModelError` such as `Asymmetric`. `read`
instead takes the bytes of a file in Campion's stable matching format, though not a
compressed one, and refuses a file of the other kind with `ReadError::OtherKind`. `add_weighted_agent` gives an agent's
pairs weights, which the solve ignores.

The outcome's `status()` is a `RoommatesStatus`. After `Stable`, `roommates()` holds each
agent's roommate as an `int64_t`, or -1 for an unmatched agent. After `Infeasible`, the
parties of `RoommatesOutcome::Infeasible` are flattened: party `i` holds the agents of
`party_agents()` from `party_offsets()[i]` up to `party_offsets()[i + 1]`. Both match
Rust's exactly, and the spans stay valid while the outcome lives. C++ has no checker, so
to check a result, use the Rust one. The only error the solve returns is
`SolveError::Panic`, for a bug.

## Measured results

These figures come from `benchmarks/stable-matching-roommates.toml`, with complete lists,
and `benchmarks/stable-matching-roommates-incomplete.toml`, with incomplete ones. Both
have a 60-second time limit. They were measured at commit `27c45e97` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/stable-matching-roommates.toml > target/stable-matching-roommates.jsonl
just bench benchmarks/stable-matching-roommates-incomplete.toml > target/stable-matching-roommates-incomplete.jsonl
```

| Instance | Agents | Matched agents | Microseconds |
|---|---:|---:|---:|
| `roommates-8-1.stable` | 8 | 8 | 3.833 |
| `roommates-300-4.stable` | 300 | 300 | 817.500 |
| `roommates-5000-1.stable` | 5,000 | 4,998 | 4,081.083 |

All three runs found a stable matching, with an optimal outcome and no contradiction.

The two manifests hold three instances generated by
`campion_stable_matching::generators::UniformRoommates`. The first holds 300 agents with
complete lists, and the second 8 agents with lists of about 70% and 5,000 agents with lists
of about 1%. `just crosscheck-stable-matching` compares the first with the Python
`matching` package, which needs complete lists. A run without a stable matching would be
infeasible and disagree with the known value, so each seed is the first that gives an
instance with a stable matching. The matched count is a summary, so every known value is a
regression value. That of the 8 agents comes from the oracle, and the others are the
solver's own results accepted by the checker. The
manifest test solves each instance again, checks the result, and compares the smallest with
the oracle.

### Preference cultures

`benchmarks/stable-matching-roommates-cultures.toml` holds five instances of 1,000 agents
with complete lists, from four cultures as Boehmer, Heeger and Szufa define them: two from
the impartial culture, and one each from Mallows's model with a normalised dispersion of
0.5, the 2-D Euclidean culture and the attributes culture in two dimensions.
`impartial-1000-2` and `attributes-2-1000-1` have no stable matching.

`crates/campion-stable-matching/src/roommates/timing.rs` counts the rotations of each solve
and times its steps apart: phase one, the rotation search, the odd-party tests of
`forms_odd_party`, the eliminations and the setting aside of odd parties by `set_aside`.
It also times the solve without those timers, and the check of its certificate: the
stability checker for a matching, and `check_no_stable_matching` for a stable partition.
Irving's algorithm builds no rotation poset, so it has no precedence arcs to count. The
test ran at commit `05691e0`, with this test and the generators added, in release mode on
the machine above, three times, while other builds held its 1-minute load average between
135 and 151 on its 10 cores. The manifest ran three times at a load between 190 and 200.

```sh
cargo test --release -p campion-stable-matching --lib roommates::timing -- --ignored --nocapture
just bench benchmarks/stable-matching-roommates-cultures.toml > target/stable-matching-roommates-cultures.jsonl
```

Each solve finds the same rotations every time:

| Instance | Outcome | Rotations | Their x-agents | Tests that sort | Odd parties |
|---|---|---:|---:|---:|---:|
| `impartial-1000-1` | stable | 67 | 1,278 | 3 | 0 |
| `impartial-1000-2` | infeasible | 91 | 1,509 | 5 | 2 |
| `mallows-500-1000-1` | stable | 41 | 583 | 4 | 0 |
| `euclidean-1000-1` | stable | 0 | 0 | 0 | 0 |
| `attributes-2-1000-1` | infeasible | 6 | 23 | 6 | 3 |

Each time is the median, in microseconds, of the medians of the three runs of 11 timings
each, with the fastest timing in brackets. The last column is the median solve time of the
three runs of the manifest, as the runner records it.

| Instance | Phase one | Search | Odd-party tests | Eliminations | Setting aside | Solve | Check | Runner |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `impartial-1000-1` | 7,272 (7,069) | 117 (83) | 5 (2) | 457 (407) | 0 (0) | 8,066 (7,618) | 72 (63) | 8,573 |
| `impartial-1000-2` | 7,323 (6,959) | 159 (95) | 5 (3) | 593 (500) | 4 (2) | 8,030 (7,632) | 108 (90) | 8,313 |
| `mallows-500-1000-1` | 6,857 (6,618) | 54 (38) | 3 (2) | 223 (208) | 0 (0) | 7,300 (6,978) | 212 (177) | 7,709 |
| `euclidean-1000-1` | 7,737 (7,623) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 7,816 (7,692) | 20 (18) | 7,969 |
| `attributes-2-1000-1` | 10,827 (8,892) | 3 (2) | 2 (1) | 1 (0) | 9 (7) | 10,512 (8,900) | 819 (684) | 10,494 |

All runs of the manifest gave the outcome above, with no contradiction and no changed
regression value.

The handling of rotations is not a material share of the time. The odd-party tests and
the setting aside take at most 11 microseconds of a solve of 7.3 to 10.5 milliseconds,
about 0.1%. Even their slowest single timings against the fastest solve stay below 1.5%.
The counts give the same answer without the load's noise: at most 91 rotations with 1,509
x-agents in total, and at most 6 tests that sort, against 999,000 list entries. So the
candidate change to `forms_odd_party` and `set_aside`, dense marked membership instead of
two sorted copies and touched flags instead of an ordered set, would save about 0.1% of a
solve and is not worth a task. Phase one takes 90% or more of every solve, so a faster
solve would have to come from there.

## References

- D. Gale and L. S. Shapley, College admissions and the stability of marriage, The
  American Mathematical Monthly 69, 1962.
- R. W. Irving, An efficient algorithm for the "stable roommates" problem, Journal of
  Algorithms 6, 1985.
- D. Gusfield and R. W. Irving, The Stable Marriage Problem: Structure and Algorithms,
  MIT Press, 1989.
- J. J. M. Tan, A necessary and sufficient condition for the existence of a complete
  stable matching, Journal of Algorithms 12, 1991.
- J. J. M. Tan and Y.-C. Hsueh, A generalization of the stable matching problem,
  Discrete Applied Mathematics 59, 1995.
- D. F. Manlove, Algorithmics of Matching Under Preferences, World Scientific, 2013.
- N. Boehmer, K. Heeger and S. Szufa, A map of diverse synthetic stable matching
  instances, Journal of Artificial Intelligence Research 79, 2024.
