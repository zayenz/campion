+++
schema_version = 1
id = "clustering-025"
key = "python-integer-eps"
area = "clustering"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Keep a Python integer DBSCAN radius exact on an int64 matrix

## Outcome

`campion.clustering.dbscan` on an `int64` matrix uses a Python integer `eps` exactly, so two objects 2⁵³ + 1 apart are neighbours at radius 2⁵³ + 1. A float `eps` keeps its documented floor semantics.

## Context

`dbscan` in `bindings/python/campion/clustering.py` (around lines 204–216) types `eps` as `float`, and the native `dbscan` in `bindings/python/src/clustering.rs` (around lines 456–470) takes `eps: f64` and, for an `int64` matrix, passes `eps.floor() as i64`. A Python integer is converted to `f64` before the floor, so 2⁵³ + 1 becomes 2⁵³. With two objects at distance 2⁵³ + 1, `min_points = 2` and `eps = 2**53 + 1`, the mathematical threshold makes them one cluster and the converted one makes both noise. `Dissimilarity` accepts that matrix (`crates/campion-clustering/src/dissimilarity.rs`, around lines 93–124), DBSCAN compares with ≤ (`dbscan.rs`, around lines 129–162), and the C++ bridge already takes an integer threshold, so only the Python boundary loses precision.

Accept a Python `int` and convert it to `i64` exactly for an `int64` matrix; a value above `i64::MAX` keeps today's meaning of an unbounded radius, and a negative one is the existing invalid-eps error. On a `float64` matrix an integer converts to `f64` as now. Update the stub in `bindings/python/campion/_campion/clustering.pyi` and the docstring.

## Boundaries

- No change to the Rust DBSCAN algorithm or to the C++ bridge.
- Do not dispatch on anything but the matrix dtype and the Python type of `eps`.

## Done when

- [x] A Python test with two objects 2⁵³ + 1 apart, `min_points = 2` and `eps = 2**53 + 1` gets one cluster, and the same case with `eps = 2**53` gets two noise objects.
- [x] A float `eps` on an `int64` matrix still counts as its floor, and existing DBSCAN tests pass.
- [x] The `.pyi` stub and the docstring give `eps` as `int | float` and state the integer rule.

## Validation

- `just python`

## Result

Python dbscan keeps an int or NumPy integer radius exact on an int64 matrix (native path present since 24261b4: a Python int eps is extracted as i64, anything past i64 covers every distance, floats are floored, NaN or negative refused); the docstring states the rule, tests cover 2**53+1 exactness for int, np.int64 and np.uint64, 2**63, a negative radius and floor behaviour of float radii. The stub keeps eps: float (int is accepted under the numeric tower; ruff PYI041 rejects int | float).

Validation:

- just python (825 passed) and just rust passed in the worktree; independent verifier pass
