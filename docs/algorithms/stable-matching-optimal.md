# Optimal stable marriage

Maturity: preview. The module is `campion_stable_matching::optimal`, reached through the
facade as `campion::stable_matching::optimal`, and its id in run records is
`stable.optimal`. Python reaches it as `campion.stable_matching.optimal`, and C++ as
`campion::stable_matching::optimal`.

## What it does

`optimal::stable_matching` takes a `campion_stable_matching::TwoSided` instance of stable
marriage and an `optimal::Objective`, and returns a stable matching of least cost, with its
cost and a certificate, as an `OptimalMatching`. Its pairs come in order of proposer.

Every acceptable pair has a cost, and a matching costs the sum over its pairs:

- `Objective::Egalitarian`, the default, gives a pair the proposer's rank of the receiver
  plus the receiver's rank of the proposer. Ranks count from one, as in Irving, Leather
  and Gusfield, so a matching's cost is the sum of every matched agent's rank of its
  partner.
- `Objective::Weight` gives a pair its weight, from `TwoSided::with_weights` or the weight
  lines of a file. Weights may be negative.

Unmatched agents add nothing. That compares like with like, because the same agents are
unmatched in every stable matching.

Lists are strict and may be incomplete, and acceptability is mutual, as the model
requires. Stability is as for [Gale-Shapley](stable-matching-gale-shapley.md). Only stable
marriage is covered: a receiver with a capacity above one is refused.

When several stable matchings tie, the result is the one whose closed set of rotations is
smallest, which is unique, so the result is a function of the instance.

## The algorithm

The rotation poset, which `campion_stable_matching::rotations` finds, describes every
stable matching of an instance: each comes from eliminating the rotations of exactly one
closed set from the proposer-optimal matching. Eliminating a rotation (m_0, w_0), ...,
(m_(r-1), w_(r-1)) matches each m_i to w_(i+1) instead, so it changes the cost by its
*elimination cost* δ, the sum of cost(m_i, w_(i+1)) − cost(m_i, w_i), whatever was
eliminated before it. The cheapest stable matching is therefore the one of a closed set of
least total δ (Irving, Leather and Gusfield 1987).

1. Find the rotation poset and the cost of every pair.
2. Replay the eliminations to find each rotation's elimination cost. A proposer's partner
   only moves down its list, so the replay takes time linear in the total list length.
3. Build Picard's network (1976), with a node per rotation, a source and a sink: an arc of
   infinite capacity from each rotation to each of its predecessors, an arc from the source
   to each rotation of capacity max(−δ, 0), and an arc from each rotation to the sink of
   capacity max(δ, 0).
4. Find a maximum flow and the minimum cut closest to the source by Dinitz's algorithm,
   through `campion_graph::flow::FlowWorkspace`.
5. Eliminate the rotations on the source side from the proposer-optimal matching.

No minimum cut crosses an infinite arc, so the rotations on the source side form a closed
set S. The cut's value is N + Σ_(ρ∈S) δ(ρ), where N is the sum of max(−δ, 0) over all
rotations, so a minimum cut is a closed set of least total δ. The cut closest to the source
gives the smallest such set.

The solve runs to completion, so it takes no limits.

## Checking a result

`TwoSided::check_optimal` confirms a result from the preferences alone, and returns a
`CertificateViolation` otherwise. The certificate is plain data: the proposer-optimal
matching, the rotations and their predecessors, and a flow and a cut of the network, whose
layout the `Certificate` documentation gives. The check has three parts.

1. **The rotation network.** The proposer-optimal matching passes the stability checker,
   and no rotation of the instance with its sides swapped is exposed in it, so it is
   proposer-optimal. Each rotation in turn must be exposed in the matching that the ones
   before it reach, and its predecessors must be exactly the sparse arcs of Gusfield and
   Irving to it. No rotation may be exposed in the matching that they all reach, so it is
   receiver-optimal. The check derives the arcs by its own replay of the eliminations, not
   by the solve's search.
2. **The cut.** The flows and the source-side flags pass
   `campion_graph::flow::Instance::check_cut` on the network that the rotations and their
   elimination costs give. That proves the flow maximum and the cut minimum.
3. **The matching.** Eliminating the rotations on the source side from the proposer-optimal
   matching gives the reported matching, which passes the stability checker, and its cost
   is the reported cost.

Why this suffices: a chain of exposed rotations from the proposer-optimal matching to the
receiver-optimal one holds every rotation of the instance exactly once (Gusfield and Irving
1989), and the sparse arcs generate the precedence. So the confirmed network is the
instance's own, a minimum cut of it is a closed set of least total elimination cost, and
the matching of that set is a cheapest stable matching. A wrong, missing or extra rotation
or arc, a tampered flow or flag, or a wrong matching or cost is refused. The check takes
O(n + m log m) time for n agents and lists of total length m, besides the cut check, and it
never panics, whatever the certificate holds.

## Range and errors

The magnitudes of the costs of all acceptable pairs must sum to at most `i64::MAX / 8`,
which is 2⁶⁰ − 1. A matching then costs at most that in magnitude, and since each pair is
gained and lost at most once along a chain of eliminations, the elimination costs total at
most twice it, which keeps within the range of `campion_graph::flow`. Past it,
`stable_matching` returns `OptimalError::Overflow`.

It returns `OptimalError::CapacityAboveOne` for an instance with a receiver of capacity
above one, and `OptimalError::NoWeights` for `Objective::Weight` on an instance without
weights. `check_optimal` reports the same refusals as `CertificateViolation::Refused`.

## The oracle

`campion_stable_matching::brute_force::two_sided_stable_matchings` enumerates every stable
matching of a small instance. Tests compare the optimum with the oracle's cheapest stable
matching on 360 small generated marriage instances, with more proposers, more receivers or
neither, each with complete lists and with each pair acceptable with a chance of 70% or
40%, and with weights from −15 to 25. The egalitarian cost and the weight are equal in
every case, and every result passes `check_optimal`. Other tests tamper with each part of a
certificate, and a property test renames the proposers and the receivers and shows that
the optimal cost stays the same in both modes.

## Command line

```sh
cargo run --release -p campion-cli -- stable-matching optimal crates/campion-stable-matching/tests/fixtures/marriage.stable
```

```text
status: Optimal
cost: 15
assignment: 1 4 3 2
```

With `--weighted` it minimises the weight instead:

```text
status: Optimal
cost: 8
assignment: 1 4 2 3
```

`campion stable-matching optimal` reads a `marriage` file in Campion's stable matching
format, which `campion_stable_matching::formats` describes, and which may be compressed as
`.gz`, `.xz` or `.zst`. The file needs an extension, but any extension will do; instances
use `.stable`. The `assignment` line gives each proposer's receiver, counted from one as in
the file, or 0 for an unmatched proposer, and the `cost` line the egalitarian cost or the
weight.

`--json` prints the run record instead of the summary, with the mode, `egalitarian` or
`weight`, in `solver.configuration.mode`. The run record has no room for the certificate;
the library returns it. `--help` lists the exit codes. A file that cannot be read, a
roommates file, a hospitals file, a file without weight lines under `--weighted`, costs
past the range and an instance that the model refuses print an error and exit with code 1.
`statistics.nodes` is zero, because the solve counts no search nodes.

## Rust

Depend on `campion-stable-matching`, or on the facade, whose default `stable-matching`
feature includes it.

```rust
use campion_stable_matching::check::Pair;
use campion_stable_matching::optimal::{Objective, stable_matching};
use campion_stable_matching::{AgentId, TwoSided};

// Each proposer ranks a different receiver first, and each receiver ranks first the
// proposer that ranks it second. Both matchings are stable, and their ranks tie.
let [first, second] = [AgentId::new(0), AgentId::new(1)];
let instance = TwoSided::new(
    vec![vec![first, second], vec![second, first]],
    vec![vec![second, first], vec![first, second]],
    vec![1, 1],
)?
.with_weights(vec![vec![4, 1], vec![3, 1]])?;

let lightest = stable_matching(&instance, Objective::Weight)?;
let pair = |proposer, receiver| Pair { proposer: AgentId::new(proposer), receiver: AgentId::new(receiver) };
assert_eq!(lightest.matching, [pair(0, 1), pair(1, 0)]);
assert_eq!(lightest.cost, 2);
assert_eq!(instance.check_optimal(Objective::Weight, &lightest), Ok(()));
```

## Python

`campion.stable_matching.optimal` takes a `campion.stable_matching.TwoSided` with every
capacity one, the default, and an objective, `"egalitarian"` by default or `"weight"`.
Weights have one row per proposer, with one weight per entry of its list. This is the
instance of the Rust example:

```python
from campion import stable_matching

# Each proposer ranks a different receiver first, and each receiver ranks first the
# proposer that ranks it second. Both matchings are stable, and their ranks tie.
marriage = stable_matching.TwoSided([[0, 1], [1, 0]], [[1, 0], [0, 1]], weights=[[4, 1], [3, 1]])

lightest = stable_matching.optimal(marriage, "weight")
print(lightest.receivers, lightest.cost)
```

```text
[1 0] 2
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. `stable_matching.read` reads a
file in Campion's stable matching format instead, though not a compressed one.

The result is an `OptimalMatching`, whose `receivers` are a read-only NumPy `int64` array
with each proposer's receiver, or -1 for an unmatched proposer, and whose `cost` is an
`int`. They match Rust's exactly. Python has no certificate and no checker, so to check a
result, use the Rust ones. A capacity above one, the weight objective without weights,
costs past the [range](#range-and-errors), an unknown objective and everything that the
model refuses raise `ValueError`. The solve releases the GIL.

## C++

`campion::stable_matching::optimal` takes a `stable_matching::TwoSided` with every capacity
one and an `Objective`, `Egalitarian` or `Weight`. `TwoSidedBuilder::add_weighted_proposer`
gives a proposer one weight per entry of its list; once one proposer has weights, every
proposer needs them. This is the instance of the Rust example:

```cpp
#include <campion/stable_matching/Objective.hpp>
#include <campion/stable_matching/OptimalMatching.hpp>
#include <campion/stable_matching/TwoSided.hpp>
#include <campion/stable_matching/TwoSidedBuilder.hpp>
#include <campion/stable_matching/free_functions.hpp>

namespace stable_matching = campion::stable_matching;

// Each proposer ranks a different receiver first, and each receiver ranks first the
// proposer that ranks it second. Both matchings are stable, and their ranks tie.
auto builder = stable_matching::TwoSidedBuilder::create();
builder->add_weighted_proposer(std::array<uint32_t, 2>{0, 1}, std::array<int64_t, 2>{4, 1});
builder->add_weighted_proposer(std::array<uint32_t, 2>{1, 0}, std::array<int64_t, 2>{3, 1});
builder->add_receiver(std::array<uint32_t, 2>{1, 0}, 1);
builder->add_receiver(std::array<uint32_t, 2>{0, 1}, 1);

auto marriage = builder->build().ok().value();
auto lightest = stable_matching::optimal(*marriage, stable_matching::Objective::Weight).ok().value();
// lightest->receivers() holds 1 and 0, and lightest->cost() is 2.
```

Lists hold agent ids counting from zero, one less than in a file, best first, and an
agent lists another exactly when that one lists it back. Each `add_` call returns the new
agent's id, and no call keeps a span. `build` leaves the builder empty, even when it
refuses the lists with a `stable_matching::ModelError` such as `Asymmetric`. `read`
instead takes the bytes of a file in Campion's stable matching format, though not a
compressed one, and refuses a file of the other kind with `ReadError::OtherKind`.

The result's `receivers()` hold each proposer's receiver as an `int64_t`, or -1 for an
unmatched proposer, and `cost()` its cost under the objective. They match Rust's exactly,
and the span stays valid while the result lives. C++ has no certificate and no checker, so
to check a result, use the Rust ones. Each refusal is an error result rather than an
exception, a `stable_matching::SolveError`: `CapacityAboveOne`, `NoWeights` for the weight
objective without weights, `Overflow` for costs past the [range](#range-and-errors), and
`Panic` for a bug.

## Measured results

These figures come from `benchmarks/stable-matching-optimal.toml`, which has a 60-second
time limit. They were measured at commit `ceef8c15` on an Apple M1 Max with 10 logical
cores and 64 GiB of memory, running macOS. The time is that of the solve alone, from one
run of each instance. To reproduce them, run this from a clean checkout. The output is
evidence, so it is not committed.

```sh
just bench benchmarks/stable-matching-optimal.toml > target/stable-matching-optimal.jsonl
```

| Instance | Proposers | Receivers | Egalitarian cost | Microseconds |
|---|---:|---:|---:|---:|
| `marriage-6-6-1.stable` | 6 | 6 | 21 | 98 |
| `marriage-300-1.stable` | 300 | 300 | 10,293 | 1,900 |
| `marriage-2000-1500-1.stable` | 2,000 | 1,500 | 46,743 | 5,661 |

All three runs finished with an optimal outcome, matching the known value, and no
contradiction.

The manifest holds three stable marriage instances generated by
`campion_stable_matching::generators::UniformTwoSided`, solved in the default egalitarian
mode: 6 by 6 with lists of about 70%, 300 by 300 with complete lists, and 2,000 proposers
and 1,500 receivers with lists of about 5%. The first optimum comes from the oracle, and the
others are regression values, the solver's own results accepted by `check_optimal`. The
manifest test solves each instance again, checks the result, and compares the smallest with
the oracle.

### Preference cultures

`benchmarks/stable-matching-optimal-cultures.toml` holds eight stable marriage instances
with complete lists. Four have 1,000 agents per side, one from each of four cultures as
Boehmer, Heeger and Szufa define them: the impartial culture, Mallows's model with a
normalised dispersion of 0.5, the 2-D Euclidean culture and the attributes culture in two
dimensions. The other four come from Irving and Leather's family, with exponentially many
stable matchings, perturbed as Siala and O'Sullivan perturb them: size 256 unperturbed and
with swaps of 10% and 30% of each list's length, and size 1,024 with 10%.

`crates/campion-stable-matching/tests/optimal_timing.rs` counts the rotations and sparse
precedence arcs of each instance, and times three steps apart: building the rotation
poset, the whole egalitarian solve, which builds the poset first, and the replay of
`check_optimal`. It ran at commit `05691e0`, with this test and the generators added, in
release mode on the machine above, three times, while other builds held its 1-minute load
average between 190 and 203 on its 10 cores. Each time is the median, in microseconds, of
the medians of the three runs of 11 timings each, with the fastest timing in brackets. The
last column is the median solve time of three runs of the manifest at the same commit and
load, as the runner records it.

```sh
cargo test --release -p campion-stable-matching --test optimal_timing -- --ignored --nocapture
just bench benchmarks/stable-matching-optimal-cultures.toml > target/stable-matching-optimal-cultures.jsonl
```

| Instance | Rotations | Arcs | Rotation poset | Solve | Replay | Runner |
|---|---:|---:|---:|---:|---:|---:|
| `impartial-1000-1` | 163 | 6,887 | 16,639 (16,353) | 19,011 (18,329) | 16,150 (15,489) | 25,502 |
| `mallows-500-1000-1` | 32 | 236 | 23,746 (19,656) | 31,920 (21,880) | 15,506 (14,314) | 24,045 |
| `euclidean-1000-1` | 0 | 0 | 17,257 (15,698) | 19,375 (18,154) | 13,615 (13,110) | 19,396 |
| `attributes-2-1000-1` | 14 | 0 | 45,637 (36,070) | 44,718 (36,876) | 16,667 (15,435) | 45,058 |
| `irving-leather-256-0-1` | 32,640 | 65,024 | 7,837 (7,661) | 13,384 (12,673) | 9,720 (9,315) | 13,663 |
| `irving-leather-256-10-1` | 138 | 4,031 | 1,449 (1,371) | 1,783 (1,683) | 1,733 (1,602) | 2,017 |
| `irving-leather-256-30-1` | 55 | 805 | 987 (964) | 1,185 (1,156) | 1,029 (1,005) | 1,252 |
| `irving-leather-1024-10-1` | 265 | 18,104 | 21,423 (19,757) | 25,015 (23,646) | 23,359 (21,681) | 25,543 |

All runs of the manifest were optimal, with no contradiction and no changed regression
value. The figures show four things:

- The number of rotations depends on the culture, from 0 to 163 among the 1,000-agent
  instances. The Euclidean instance has none, because both sides rank by the same
  distance, which leaves one stable matching. Irving and Leather's unperturbed instance
  of size 256 has 32,640 rotations and 65,024 arcs; swaps of 10% leave 138 rotations,
  and swaps of 30% leave 55.
- Building the rotation poset takes 74% to 100% of the solve, except on the unperturbed
  instance, where the elimination costs and the minimum cut over 32,640 rotations take
  the other 41%, about 5.5 milliseconds.
- The poset of the attributes instance takes 2.7 times as long as the impartial one, with
  14 rotations and no arcs. The likely cause is the two Gale-Shapley runs that the poset
  starts from: agents who largely agree on who is best reject more proposals. The test
  neither times Gale-Shapley on its own nor counts proposals, so this is not measured.
- The replay takes 37% to 97% of the solve time. It checks the certificate without the
  solver's rotation search, so it stays.

Under this load the slowest single timing of a step was up to ten times its fastest, so
these medians compare steps within a run better than they give absolute times. The
runner's times agree with the solve column to within 35%.

## References

- R. W. Irving, P. Leather and D. Gusfield, An efficient algorithm for the "optimal"
  stable marriage, Journal of the ACM 34(3), 1987.
- D. Gusfield and R. W. Irving, The Stable Marriage Problem: Structure and Algorithms, MIT
  Press, 1989.
- J.-C. Picard, Maximal closure of a graph and applications to combinatorial problems,
  Management Science 22(11), 1976.
- Y. Dinitz, Algorithm for solution of a problem of maximum flow in networks with power
  estimation, Soviet Mathematics Doklady 11, 1970.
- R. W. Irving and P. Leather, The complexity of counting stable marriages, SIAM Journal
  on Computing 15(3), 1986.
- M. Siala and B. O'Sullivan, Rotation-based formulation for stable matching, CP 2017,
  https://doi.org/10.1007/978-3-319-66158-2_17.
- N. Boehmer, K. Heeger and S. Szufa, A map of diverse synthetic stable matching
  instances, Journal of Artificial Intelligence Research 79, 2024.
