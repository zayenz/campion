+++
schema_version = 1
id = "network-026"
key = "align-network-api-conventions"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Rename *Options structs to Options and move free check functions onto models in campion-network

## Outcome

Every algorithm module in campion-network names its configuration struct Options and exposes verification methods on model/instance types instead of free check functions.

## Context

docs/conventions.md lists two API deviations in crates/campion-network: pagerank::PageRankOptions, katz::KatzOptions, eigenvector::EigenvectorOptions, and hits::HitsOptions repeat the module name instead of using Options, and pagerank::check, katz::check, diameter::check, and hits::check are free functions instead of methods on the model/instance. Cleaning this up before Python and C++ bindings (network-020, network-021) land avoids cementing the deviations.

## Boundaries

- Update crate docs, examples, CLI, tests, and docs/conventions.md.
- Do not change numerical algorithms, convergence criteria, or tie-breaking.

## Done when

- [ ] PageRankOptions, KatzOptions, EigenvectorOptions, and HitsOptions are renamed to Options in their respective modules.
- [ ] diameter::check, pagerank::check, katz::check, and hits::check are methods on the model/instance type.
- [ ] docs/conventions.md removes both campion-network API deviations and all workspace tests and docs pass.

## Validation

- cargo test -p campion-network -p campion-cli --locked
- just rust
