+++
schema_version = 1
id = "clustering-005"
key = "kmeans-1d"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-003"]
+++
# Add exact one-dimensional k-means

## Outcome

`clustering.kmeans_1d` returns an optimal k-means clustering of one-dimensional points with status `Optimal`, from the library, the command and a manifest whose known optima it proves.

## Context

Read the exact one-dimensional item in the [brief](../brief.md), including its numerical-stability rule, and Grønlund et al., https://arxiv.org/abs/1701.07204 (the divide-and-conquer DP over sorted points with O(1) segment costs). For example, raw `Σx² − (Σx)²/m` on `[1e12, 1e12 + 1, 1e12 + 2]` gives a large negative value in binary64 where the SSE is 2, which can change the DP's choices. Points with d ≠ 1 are a typed error. Add it to the command and give it a manifest of generated one-dimensional instances whose known optima are the DP's own results, with the smallest also checked by the oracle.

## Done when

- [x] The DP's partition equals an optimal one from the brute-force oracle, compared by the checker's independently recomputed SSE, on small generated instances including duplicate values, k = n, large translated coordinates, tightly spaced values and cancellation-sensitive segments.
- [x] A property test shows that permuting the input leaves the optimal SSE unchanged, and that the SSE never rises when k grows.
- [x] Points with d ≠ 1 give a typed error, and the page states what `Optimal` means in floating point.
- [x] `benchmarks/clustering-kmeans-1d.toml` runs with no contradiction, the page exists and the registry test passes.

## Validation

- Run `just rust`.

## Result

Add the exact 1-D k-means solver: an O(k n log n) divide-and-conquer DP over sorted points with centred double-double segment costs, typed NotOneDimensional error, runner, CLI and bench adapters, a LineClusters benchmark manifest with oracle-checked results, registry entry, docs page and oracle and property tests.

Validation:

- just rust (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings) exited 0
- Independent verification against snapshot Wdc2d0376a0c85c32 passed: oracle agreement for every k, permutation and monotonicity proptests, manifest and registry tests pass
