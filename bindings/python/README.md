# Campion Python bindings

The `campion` Python package wraps a single PyO3 extension (`campion._campion`,
built from `bindings/python/src`) with typed Python modules and `.pyi` stubs in
`bindings/python/campion`. One extension is used so Rust objects such as
`campion.graph.Graph` pass across family modules without copying
([ADR 0003](../../docs/adr/0003-one-python-extension.md)).

Only preview and stable algorithms are exposed; experimental algorithms stay in
Rust.

## Exposed modules

- `campion.pbqp`
- `campion.graph`
- `campion.path_search`
- `campion.network`
- `campion.flow`
- `campion.clique`
- `campion.clustering`
- `campion.project_scheduling`
- `campion.machine_scheduling`
- `campion.shop_scheduling`
- `campion.stable_matching`

See the [algorithm index](../../docs/algorithms/README.md) for per-algorithm
Python examples, argument rules, and error types.

## Example

```python
from campion import graph

network = graph.Digraph(4, [0, 0, 1, 1, 2], [1, 2, 2, 3, 3])
found = graph.maximum_flow(network, [3, 2, 1, 2, 3], 0, 3)
print(found.value, found.flows)
```

Array arguments expect NumPy arrays (or sequences converted by NumPy) of the
explicit dtype each solver requires (`int64`, `float32`, or `float64` in native
byte order); nothing is cast implicitly. Solves release the GIL.

## Build and test

From the repository root, using `uv` and `just`:

```sh
just python
```

This runs `maturin develop --locked`, `ruff format --check`, `ruff check`,
`ty check`, and `pytest`. Keep the `.pyi` stubs in `bindings/python/campion`
aligned with any changes to `bindings/python/src`.
