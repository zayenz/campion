+++
schema_version = 1
key = "compiler-corpus"
area = "pbqp"
title = "S0c: compiler corpus"
+++
# S0c: compiler corpus

## Objective

Dump PBQP graphs from LLVM register allocation over open-source programs, publish them in a separate data repository, and run them as the compiler track from the harness.

## Boundaries

- Never SPEC or any program whose licence forbids redistribution; record provenance and licence per program (D11).
- Dumped instances are never committed to campion; manifests fetch them by URL and checksum.
