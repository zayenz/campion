+++
schema_version = 1
key = "core"
area = "pbqp"
title = "S1: working state, reductions and heuristic"
+++
# S1: working state, reductions and heuristic

## Objective

The solver's working state over the immutable Instance, the reductions as kernel operations, the RN heuristic with backpropagation, and its harness and bindings, built to D15-D19 so S2 searches on the same state.

## Boundaries

- Build the working state to D4 and D15-D19 even where S1 does not use a hook yet.
- No branch and bound or cost propagation beyond what reductions need; those are the exact slice.
