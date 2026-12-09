+++
schema_version = 1
id = "path-search-022"
key = "path-search-witnesses-and-ch-check"
area = "path-search"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Move contraction_hierarchy::check_query onto the model and add optimality/unreachability witnesses for point-to-point workspaces

## Outcome

Point-to-point shortest-path workspaces (QueryWorkspace, AStarWorkspace, BidirectionalWorkspace) expose optimality and unreachability witnesses checkable on the model without rerunning Dijkstra from scratch.

## Context

docs/conventions.md records two gaps in crates/campion-path-search: contraction_hierarchy::check_query is a free function that reruns Dijkstra from scratch instead of verifying a certificate, and QueryWorkspace, AStarWorkspace, and BidirectionalWorkspace return only a path with no optimality or unreachability witness (such as dual potentials or a cut).

## Boundaries

- Keep point-to-point query hot paths fast and zero-allocation; make witness extraction opt-in or lazy if computing full potentials would hurt query throughput.
- Preserve existing bindings and CLI behaviour.

## Done when

- [ ] Check methods live on the path-search model/instance type rather than as a free check_query function.
- [ ] AStarWorkspace, BidirectionalWorkspace, and ContractionHierarchy QueryWorkspace support checking optimality and unreachability via independent witnesses without rerunning full Dijkstra.
- [ ] Tests verify both valid witnesses and tampered distances/paths/unreachable claims, and docs/conventions.md is updated.

## Validation

- cargo test -p campion-path-search --locked
- just check
