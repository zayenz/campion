+++
schema_version = 1
key = "corpus"
area = "pbqp"
title = "S0b: corpus and runner"
+++
# S0b: corpus and runner

## Objective

Generators for register-allocation-like, instruction-selection-like and grid/MRF instances, and a runner adapter that reads every supported format, so S1 and S2 can be measured on structured instances.

## Boundaries

- Generators stay behind the generators feature and are deterministic per seed on every platform (D11).
- No LLVM build or dumped corpus; that waits for corpus hosting (open question 5).
