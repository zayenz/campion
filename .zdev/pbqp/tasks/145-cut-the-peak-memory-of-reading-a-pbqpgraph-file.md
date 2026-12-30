+++
schema_version = 1
id = "pbqp-145"
key = "pbqpgraph-peak-memory"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
blocked_by = []
+++
# Cut the peak memory of reading a .pbqpgraph file

## Outcome

Reading an LLVM `.pbqpgraph` dump needs memory in proportion to the file and the instance, with a much smaller factor than today, and accepts and refuses the same files with the same errors.

## Context

pbqp-096 measured the peak heap while a compiler graph is read ([matrix-storage.md](../background/matrix-storage.md) §2): 447 MB on sqlite3GenerateConstraintChecks and 369 MB on sqlite3VdbeExec, for instances of 3.6 and 3.2 MB, so reading sets the peak resident memory of the whole solve. A dump writes every matrix out in full, and the builder shares equal ones. `src/formats/pbqpgraph.rs` reads the file with the Iris spec `formats/pbqpgraph.iris`, which keeps every cost list as text until the whole file is parsed ([ADR 0005](../../../docs/adr/0005-instance-formats-through-iris.md)). First measure where the bytes go: the input, Iris's data, `data_lines`, and the parsed costs before the builder shares them. The other readers may have the same shape; measure `.pbqp` and `.wcsp` once to say whether they do.

## Boundaries

- The file is still read through an Iris spec, as ADR 0005 decides. If the bytes are Iris's own, reduce what Campion asks it to keep, or record what a change in Iris would have to give; do not change Iris in this task.
- The language accepted, the errors with their line numbers, the node order, labels, digits and matrix ids stay the same.
- No new dependency.

## Done when

- [ ] The task result splits the peak by what holds it, before the change, with the file size beside it.
- [ ] The peak heap while reading sqlite3GenerateConstraintChecks and sqlite3VdbeExec is at most half of today's, or the result shows what prevents it and what remains to be done in Iris.
- [ ] Every graph of `benchmarks/pbqp-compiler.toml` reads to an equal instance before and after, and tests cover the error cases of the reader with their lines, malformed input across any new internal boundary included.
- [ ] Reading takes no more CPU time than before on the two graphs, within the spread of the measurement.

## Validation

- Run `just check`.
- Keep each measuring script to about a minute.
