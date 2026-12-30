+++
schema_version = 1
id = "graph-103"
key = "python-planarity-edge-colouring"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-102"]
+++
# Reach planarity and edge colouring from Python

## Outcome

Planarity testing and edge colouring are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-g12` (`graph-077`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Planarity returns its embedding or its Kuratowski subdivision, and edge colouring returns a colour per edge, each as arrays. A non-bipartite graph with parallel edges raises the typed error that Rust returns. The `.pyi` stubs stay in step with the extension.

## Done when

- [x] Each algorithm has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] The pytests cover a planar graph, a non-planar graph and the refused multigraph.

## Validation

- Run `just check`.

## Result

campion.graph has planarity, which returns an Embedding or a KuratowskiSubdivision, is_planar for the verdict alone, and colour_edges. A non-bipartite graph with parallel edges raises ParallelEdgesError.

Validation:

- Independent review PASS with no findings: 500 random multigraphs match the CLI and NetworkX's planarity verdicts, and 325 subdivisions of 400 denser graphs are valid
- just python 943 passed, just rust 4,713 passed; just cpp not run, because the change touches nothing it builds
