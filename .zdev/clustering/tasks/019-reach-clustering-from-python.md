+++
schema_version = 1
id = "clustering-019"
key = "python"
area = "clustering"
status = "open"
afk = true
blocked_by = ["clustering-018"]
+++
# Reach clustering from Python

## Outcome

Every preview clustering algorithm is available from `campion.clustering`, taking NumPy arrays, with the same results as Rust.

## Context

Read "Python input" and "Zero-copy input" in the [brief](../brief.md) and follow the `campion.path_search` binding in `bindings/python`; unlike it, points must not be copied into vectors. Add the compatible `numpy` Rust crate to `campion-python`; the wheel already depends on `numpy>=2` in `pyproject.toml`. Points are C-contiguous `(n, d)` `float32` or `float64` arrays passed to the solver as borrowed coordinates; other layouts may be copied, and other dtypes are a `TypeError`. Dissimilarity matrices are square arrays, checked for symmetry. Return labels and centroids as NumPy arrays and dendrograms as SciPy-shaped `(n − 1, 4)` arrays. Keep the `.pyi` stubs in step.

## Done when

- [ ] Each algorithm has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] For C-contiguous `float32` and `float64` inputs, a test shows that the Rust solver reads the original array storage rather than a copy; a wrong dtype or shape raises a clear error.
- [ ] A dendrogram from Python is a `(n − 1, 4)` `float64` array equal to the committed fixture's expected linkage matrix.

## Validation

- Run `just check`.
