+++
schema_version = 1
id = "network-026"
key = "align-network-api-conventions"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Move campion-network's free check functions onto models and name every settings struct Options

## Outcome

Every `campion-network` check is a `check_<certificate>` method on the model it checks, every settings struct is called `Options` in its module, and the documentation says plainly that `campion-network` implements no `campion_core::SolutionChecker`.

## Context

This is the semantic pass that the Python and C++ bindings (network-020, network-021) build on, so they are blocked by it (decided 2026-12-12 after the external review). The bindings mirror where a check lives and what it takes; the Rust spelling of a type name does not constrain the binding names, so do not let a later rename delay them.

Current state, checked against the code on 2026-12-12:

- Free check functions: `pagerank::check(links, options, result)` (`crates/campion-network/src/pagerank/check.rs:26`), `katz::check` (`katz/check.rs:29`), `hits::check` (`hits/check.rs:29`) and `diameter::check(instance, diameter)` (`diameter/check.rs:30`). `docs/conventions.md` asks for methods `model.check_<certificate>()` on the model. `pagerank::Links` and `distance::Instance` are defined in this crate, so the methods can go on them, for example `Links::check_pagerank` and `Instance::check_diameter`. Choose names that leave room for the eccentricity, closeness and betweenness checks of network-027 and its sibling on the same `distance::Instance`.
- Settings structs that repeat the module name: `pagerank::PageRankOptions`, `katz::KatzOptions`, `eigenvector::EigenvectorOptions`, `hits::HitsOptions` and `betweenness::BetweennessOptions`. `louvain::Options` and `leiden::Options` already follow the convention.
- No `SolutionChecker` implementation exists anywhere in `crates/campion-network/src`. `docs/architecture.md:213` says every family checks claimed solutions through `campion_core::SolutionChecker`, and `docs/conventions.md` places checks "beside its `SolutionChecker` implementation". Network measures record summaries (iteration counts, a maximum betweenness, a diameter), not objectives of an assignment, so state the exception in both documents instead of adding an implementation.

Keep `distance::Instance`, `pagerank::Links` and `modularity::Instance` as three inputs. They deliberately differ on parallel edges and loops: distances take the cheapest parallel edge, PageRank and the spectral measures count multiplicity, and modularity sums weights.

## Boundaries

- Update crate docs, examples, the CLI, tests, `crates/campion` re-exports and `docs/conventions.md`.
- Do not change numerical algorithms, convergence criteria, tie-breaking or what a check confirms.
- Do not merge the three input types into one.

## Done when

- [x] `pagerank::check`, `katz::check`, `hits::check` and `diameter::check` are `check_<certificate>` methods on `Links` or `distance::Instance`, and no free check function remains in `campion-network`.
- [x] `PageRankOptions`, `KatzOptions`, `EigenvectorOptions`, `HitsOptions` and `BetweennessOptions` are each named `Options` in their module.
- [x] `docs/conventions.md` drops both `campion-network` deviations and its workspace table names the new methods.
- [x] `docs/architecture.md` and `docs/conventions.md` state that `campion-network` implements no `SolutionChecker` and that its results are checked by the model methods in the workspace table.

## Validation

- cargo test -p campion-network -p campion-cli --locked
- just rust

## Result

campion-network's free check functions are methods on the input they check (Links::check_pagerank, check_katz, check_hits and distance::Instance::check_diameter, bodies unchanged); PageRankOptions, KatzOptions, EigenvectorOptions, HitsOptions and BetweennessOptions are each Options in their module; docs/conventions.md drops campion-network from both deviations and names the methods in its workspace table; docs/architecture.md and docs/conventions.md state that campion-network implements no SolutionChecker because its results are summaries. Tests, bench manifest test, manifest comments and seven algorithm pages updated; no behaviour change.

Validation:

- just rust end to end in the worktree rebased on main; independent verifier pass
