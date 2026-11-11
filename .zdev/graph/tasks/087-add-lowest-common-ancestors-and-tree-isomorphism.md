+++
schema_version = 1
id = "graph-087"
key = "trees-lca-isomorphism"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add lowest common ancestors and tree isomorphism

## Outcome

Library functions answer lowest-common-ancestor queries in constant time after O(n log n) preprocessing (sparse table) and decide rooted and unrooted tree isomorphism by AHU canonical forms.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). LCA through an Euler tour and a sparse-table range minimum, iterative so deep trees do not overflow the stack. AHU canonical forms for rooted trees, and through the centre or centres for unrooted ones. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [ ] LCA answers agree with walking parent pointers on generated trees, and a path of a million nodes is preprocessed without overflowing the stack.
- [ ] Isomorphism agrees with brute force over node permutations on small trees, and every relabelled random tree is isomorphic to its original.

## Validation

- Run `just rust`.
