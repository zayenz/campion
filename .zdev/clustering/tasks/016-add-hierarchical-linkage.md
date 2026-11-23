+++
schema_version = 1
id = "clustering-016"
key = "linkage"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clustering-012"]
+++
# Add hierarchical linkage

## Outcome

`clustering.linkage` builds single, complete, average or Ward dendrograms in SciPy's linkage-matrix convention, cuts them into k flat clusters, and an independent checker confirms every merge.

## Context

Read the "Linkage", "Clusterings" and "Checkers" items in the [brief](../brief.md), and Müllner, https://arxiv.org/abs/1109.2378 (the nearest-neighbour chain algorithm and the Lance-Williams formulas). Single linkage is dense Prim. Ward accepts `Points` or a matrix the caller declares squared Euclidean, never an unqualified matrix; it keeps squared linkage distances internally and reports height sqrt(2·ΔSSE), Euclidean-scale as `scipy.cluster.hierarchy.linkage(..., method="ward")` does. Single and complete stay generic over `Cost`; average and Ward use `f64`. The NN-chain finds merges out of order, so sort them stably by height before output and renumber clusters, as SciPy's implementation does. The recorded cost is the sum of merge heights. The command is `campion clustering linkage` with a method option and an optional k for a flat cut.

## Done when

- [x] The checker confirms each merge joins a closest pair under the method, recomputed from the definition, on small generated inputs for all four methods, and rejects a merge of a non-closest pair, a wrong height, an invalid or reused child and a wrong size.
- [x] Single-linkage heights equal the sorted weights of `campion_graph`'s minimum spanning forest on the complete graph.
- [x] Ward on the points [0] and [2] and on their declared squared-distance matrix gives height 2; multi-merge fixtures check heights, child renumbering and sizes after stable sorting.
- [x] Cutting into k clusters applies the first n − k merges and returns their k components, including k = n and k = 1.
- [x] `benchmarks/clustering-linkage.toml` runs with no contradiction, the page exists and the registry test passes.

## Validation

- Run `just rust`.

## Result

Add hierarchical agglomerative clustering (single, complete, average, Ward) with dense Prim and NN-chain, an independent replay checker, dendrogram cut, runner/CLI/bench integration, benchmark manifest, docs and an experimental algorithms.toml entry

Validation:

- just rust passed (fmt, clippy -D warnings incl. clustering-experimental features, workspace tests, doc build)
- Independent verification against snapshot W57445598c5264deb passed with no findings
