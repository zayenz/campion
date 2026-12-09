+++
schema_version = 1
id = "pbqp-139"
key = "pbqp-config-to-options"
area = "pbqp"
status = "open"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Align PBQP heuristic::Config and exact::Config naming with family Options convention

## Outcome

campion-pbqp either renames heuristic::Config and exact::Config to Options across Rust and bindings, or records an explicit ADR explaining why PBQP keeps Config for preset configurations.

## Context

docs/conventions.md notes that campion_pbqp::heuristic::Config and exact::Config deviate from the workspace Options naming convention. Because PBQP exposes named preset constants (like exact::Config::DFS_BAB_WDEG_EDAC) across Rust, Python, and C++ preview bindings, deciding between renaming to Options versus codifying Config as an intentional distinction needs a human decision.

## Boundaries

- If renamed, update Rust facade, CLI, Python, C++ FFI/headers (via just ffi-generate), and docs/algorithms/pbqp-*.md together.
- If kept as Config, document the distinction in an ADR and update docs/conventions.md.

## Done when

- [ ] The naming decision for heuristic::Config and exact::Config is settled and applied consistently across code and docs.
- [ ] docs/conventions.md no longer lists an unresolved PBQP Config naming deviation.
- [ ] All Rust, Python, and C++ checks pass.

## Validation

- just check
