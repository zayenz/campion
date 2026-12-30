+++
schema_version = 1
id = "graph-104"
key = "cpp-planarity-edge-colouring"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-102"]
+++
# Reach planarity and edge colouring from C++

## Outcome

Planarity testing and edge colouring are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-g12` (`graph-078`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Planarity returns its embedding or its Kuratowski subdivision, and edge colouring returns a colour per edge. A non-bipartite graph with parallel edges gives the typed error that Rust returns. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [x] Each algorithm has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] The ctests cover a planar graph, a non-planar graph and the refused multigraph.

## Validation

- Run `just check`.

## Result

campion::graph has planarity, whose outcome holds an Embedding or a KuratowskiSubdivision and gives a null pointer for the other, is_planar for the verdict alone, and colour_edges. A non-bipartite graph with parallel edges returns EdgeColouringError::ParallelEdges.

Validation:

- Independent review PASS with no findings: 400 random graphs match the CLI, with a sanitised C++ program
- just cpp 21 of 21 after the reviewer's suggested rename of test_planarity to planarity; just rust exit 0 before the rebase; just python not run, because the change touches nothing it builds
