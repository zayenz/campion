+++
schema_version = 1
id = "network-027"
key = "network-workspace-checks"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-026"]
+++
# Add independent result checks for eigenvector, eccentricity, closeness, and betweenness workspaces

## Outcome

EigenvectorWorkspace, EccentricityWorkspace, ClosenessWorkspace, and BetweennessWorkspace outputs have independent check methods on the network model (with witnesses where applicable, such as residual bounds for eigenvector and extremal/BFS checks for distances).

## Context

docs/conventions.md highlights that EigenvectorWorkspace, EccentricityWorkspace, ClosenessWorkspace, and BetweennessWorkspace currently have no checker or witness, unlike diameter, pagerank, katz, and hits.

## Boundaries

- Keep workspace solve loops zero-allocation; check methods may allocate only if needed outside the hot path.
- Document clearly what each check certifies (for example eigen-equation residual for eigenvector centrality, exact distance/path consistency for eccentricity/closeness/betweenness).

## Done when

- [ ] Model check methods exist for eigenvector, eccentricity, closeness, and betweenness outputs.
- [ ] Property or unit tests verify valid results pass and tampered outputs are rejected.
- [ ] docs/conventions.md workspace table is updated to record the new checks.

## Validation

- cargo test -p campion-network --locked
- just rust
