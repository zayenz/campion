+++
schema_version = 1
id = "structure-029"
key = "solver-id-prefixes"
area = "structure"
status = "open"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Resolve solver ID prefix mismatches with crate names in algorithms.toml

## Outcome

Solver IDs in algorithms.toml, benchmark manifests, CLI records, and docs/conventions.md follow one unambiguous naming convention without undocumented prefix exceptions.

## Context

docs/conventions.md flags that algorithms.toml uses prefixes stable.*, project.*, and machine.* while the crates are named campion-stable-matching, campion-project-scheduling, and campion-machine-scheduling (and CLI subcommands use stable-matching, project, and machine). Deciding whether to align solver IDs to crate suffixes or codify short family slugs in an ADR requires a human decision before changing run-record IDs.

## Boundaries

- If solver IDs are renamed, update algorithms.toml, runner adapters, benchmark manifests, tests, and docs/algorithms/*.md together so registry tests stay green.
- If short prefixes are kept intentionally, document the exact slug rule in docs/conventions.md and remove the deviation entry.

## Done when

- [ ] The naming rule for family prefixes across crate names, solver IDs, and CLI subcommands is settled.
- [ ] Registry, manifests, CLI, and docs/conventions.md match the chosen rule with no remaining undocumented mismatch.
- [ ] Workspace registry consistency tests pass.

## Validation

- cargo test --workspace --locked
- just rust
