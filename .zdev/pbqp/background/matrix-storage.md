# Matrix storage: bytes and read time

Read this before proposing sparse, bitmask-only or class-structured matrices,
or a stored transpose, for D4. It holds the measurements of pbqp-096.

**Answer: do not build any of them.** The case rests on memory. On the compiler
track the distinct matrices that edges use are at most 0.6 MB, beside
30–109 MB of search state on the three largest graphs. On the instances with
real or structured costs the best form saves 0.4 to 1.4 MB.

On time the case is weaker, because no kernel over another form was built.
Reading entries takes 16–65% of a solve on most instances; only VdbeExec,
compressBlock and GenerateConstraintChecks stay at 16% or less. The share is
large for 0/∞ matrices too: 31–33% on ecjpake_zkp_write (d ≤ 31) and 25–27%
on layout. But a new form does not remove that work. Each option has its own
delta, so a scan for the least cost must still visit every finite entry of a
line, on compiler graphs and layout as well. What a form could save is the
load and the ∞ test of each entry, and visits to ∞ entries. The stored masks
already allow the last two for 0/∞ matrices, without a new form. §5 says what
would reopen the question.

## 1. Method

Measured on 30 December 2026 on an Apple M1 Max with 64 GB and 10 cores,
macOS 27, rustc 1.98.1, default release profile, commit `70403622` plus a
probe patch. The harness, the patch and the raw results are in
`/Users/zayenz/projects/campion-evidence/campion/pbqp-096/`, which is not
tracked; `run.sh` there rebuilds everything.

Load was 64–110 during the profiles, so no wall time is quoted. Byte counts
and read counts are exact and do not depend on load. Time shares come from
samples of the program counter on a CPU-time timer, about 100 a second.

A sample is attributed through its inline stack, which `atos -i` expands, and
the compiled function that `nm` lists at its address. It counts as *entry
reads* if one of these is an accessor that every hot read goes through, or a
function whose body reads entries; `shares.py` lists all of those in the
crate. The second rule also takes in the domain iterator, the comparisons and
stalls charged to a later instruction. Finding a matrix from its edge id is
counted apart (*lookup*), because every form needs it.

The shares are estimates, not bounds. When the compiler inlines a reader into
a larger function, some of its instructions are charged to that function.
§3 therefore also gives a *ceiling*, which adds all samples of every compiled
function that holds a reader, and of two functions that `atos` could not
expand. A first version of these figures was too low, because it missed
generic functions and several readers.

Instances:

- all 30 graphs of `benchmarks/pbqp-compiler.toml` for bytes, and five of
  them for time: the three largest, and two that search under
  `pbqp.dfs_bab_wdeg_edac`;
- `CELAR6-SUB1` (d = 44) and the protein side-chain instance `1aho`
  (d ≤ 55), the largest real domains at hand. The reader refuses `1aho` as
  published, because its bound lies below the cost total, so the local copy
  has a larger bound, which may change its search;
- the default generated layout instance (d ≤ 64), and generated dense
  instances with random costs and d up to 180 and 293.

Left out: every real instance with d above 55. The ProteinDesign (d = 198)
and ProteinFolding (d up to 503) entries of the hard track could not be
fetched, because their host did not answer. The generated instances stand in
for them on time, but not on memory, because random costs have no structure.
Also not measured: other cost types, proofs and threads.

## 2. Bytes

Instances store each distinct matrix once, dense, with an ∞ bitmask per row
and per column. KB (1024 bytes), for matrices that some edge uses:

| Instance | nodes, edges | matrices | costs | masks | whole instance | 0/∞ as masks | sparse over a constant | row and column classes | best per matrix |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| sqlite3VdbeExec.1 | 4118, 28170 | 83 | 444 | 170 | 3284 | 0.6 | 0.6 | 394 | 0.6 |
| sqlite3GenerateConstraintChecks.0 | 883, 40809 | 55 | 273 | 108 | 3729 | 0.4 | 0.4 | 232 | 0.4 |
| BZ2_compressBlock.2 | 1900, 13662 | 102 | 133 | 103 | 1360 | 0.8 | 0.8 | 113 | 0.8 |
| 1aho | 64, 544 | 542 | 864 | 626 | 3150 | 851 | 715 | 458 | 457 |
| CELAR6-SUB1 | 14, 300 | 103 | 1558 | 354 | 1960 | 1558 | 1237 | 1185 | 997 |
| layout | 3153, 3488 | 643 | 1807 | 973 | 3547 | 405 | 395 | 1663 | 387 |
| dense, d ≤ 180 | 14, 91 | 91 | 6555 | 814 | 14810 | 6555 | 6555 | 6555 | 6555 |
| dense, d ≤ 293 | 30, 435 | 435 | 52227 | 5522 | 115789 | 52227 | 52227 | 52227 | 52227 |

The four candidate columns replace the *costs* column; the masks stay. None
of these columns counts the matrix struct and its `Vec` header, 40 bytes a
matrix.

- All 568 matrices of the 30 compiler graphs hold only 0 and ∞, so their
  bitmasks already say everything. Dropping the costs would save 444 KB at
  most. Sharing has already saved the rest: without it the matrices of
  VdbeExec would take 135 MB.
- Real costs compress less than twofold: 1.9 times on 1aho and 1.6 times on
  CELAR6-SUB1.
- Instances also keep matrices that no edge reads during search. Those left
  over when `add_edge` transposed them away take 126 KB on VdbeExec and 144 KB
  on GenerateConstraintChecks. Original costs, kept beside the normalised
  ones, take 1366 KB on 1aho and as much as the used matrices on the dense
  instances. Another form would shrink these copies too, but dropping them
  needs none.
- The masks are mostly headers, 32 bytes for each row and column. Stored flat,
  they would take 34 KB instead of 170 on VdbeExec and 125 instead of 626 on
  1aho.

The rest of the memory, in MB. *Search state* is the peak heap that the solve
adds to the instance; *reading* is the peak heap while the file is read.
*Peak resident* is the range over the three profiled runs.

| Instance | instance | search state | reading | peak resident |
| --- | ---: | ---: | ---: | ---: |
| VdbeExec | 3.2 | 32 | 369 | 416–419 |
| GenerateConstraintChecks | 3.6 | 109 | 447 | 566–570 |
| compressBlock | 1.3 | 30 | 91 | 133–137 |
| 1aho | 3.1 | 1.9 | 14 | 29–30 |
| CELAR6-SUB1 | 1.9 | 2.6 | 22 | 38–40 |
| layout | 3.5 | 16 | 16 | 48–51 |
| dense, d ≤ 293 | 113 | 102 | 204 | 299–300 |

The peak on compiler graphs is the text and its parsed form, not matrices.
Since pbqp-145 the reader gives Iris a dump in pieces, and *reading* is 162 on
VdbeExec and 186 on GenerateConstraintChecks, of which the file itself is 157
and 182.
RII and RM create few matrices: over a whole solve, 10 MB on layout and at
most 2.7 MB elsewhere, counted without the release on undo.

## 3. Time

Share of samples, in %, at a fixed node limit, as the range over three runs.
The sampling error of one run is about ±3. *Sum* adds the three columns
before it.

| Instance | entry reads | masks | the clique slot's own ∞ copy | sum | ceiling | lookup |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| VdbeExec | 2–3 | 6–7 | 0 | 8–10 | 25–28 | 51–53 |
| GenerateConstraintChecks | 14–16 | 2–3 | 20–27 | 37–44 | 44–51 | 15–22 |
| compressBlock | 4–5 | 7–9 | 6–9 | 17–20 | 29–32 | 28–31 |
| convertToWithoutRowidTable | 16–19 | 1 | 0 | 17–20 | 23–26 | 2–3 |
| ecjpake_zkp_write | 31–33 | 0–1 | 0 | 32–33 | 40–41 | 3–4 |
| layout | 25–27 | 0–1 | 0 | 25–27 | 26–28 | 43–48 |
| 1aho | 42–45 | 1–2 | 1 | 44–47 | 48–51 | 4–5 |
| CELAR6-SUB1 | 52–54 | 1 | 0 | 53–55 | 57–58 | 1 |
| dense, d ≤ 180 | 63–65 | 0 | 0 | 63–65 | 64–66 | 0–1 |
| dense, d ≤ 293 | 24–25 | 0 | 0 | 24–25 | 24–25 | 0 |

On the last row 70–72% of the samples are first writes into newly grown trail
memory. Of the rest, entry reads are about 85%.

Layout reads 22 million entries in one node, most of them in RII. Its largest
share is still lookup, because `reparametrised_cost` finds the edge's matrix
again for every entry. Another form would not remove that. Since pbqp-144 a
scan finds the matrix once: lookup is at most 0.3% of the samples on layout and
18–19% on VdbeExec.

## 4. Columns

A column scan strides by d, as no transpose is stored. Columns are 28–43% of
the reads on most instances (62% on compressBlock, 91% on VdbeExec). Strides
of more than 256 bytes make up 38–43% of reads on CELAR6-SUB1 and the dense
instances, 17% on layout, 12% on 1aho and at most 1% on the compiler graphs.

*Ratio* is what one read down a column costs, in samples, against one along a
row, as the range over three runs. *Saving* is the share of the solve that
would go if a transpose made the two cost the same.

| Instance | ratio | saving |
| --- | ---: | ---: |
| ecjpake_zkp_write | 1.42–1.55 | 3.7–5.0% |
| convertToWithoutRowidTable | 1.13–1.37 | 0.7–1.5% |
| GenerateConstraintChecks | 0.84–1.21 | 0–0.8% |
| VdbeExec | 0.53–1.90 | 0–1.0% |
| compressBlock, layout | below 1 | 0 |
| 1aho | 1.03–1.30 | 0.4–3.6% |
| CELAR6-SUB1 | 0.82–1.03 | 0–0.6% |
| dense, d ≤ 180 | 0.97–1.16 | 0–3.7% |
| dense, d ≤ 293 | 1.21–1.30 | 2.1–2.7% |

The ratio is rough. Rows and columns are read by different mixes of kernels,
and a kernel that does more per entry raises the ratio of its side. This
probably explains ecjpake, whose matrices of at most 7.5 KB fit in the L1
cache, so that a transpose would save less there than the table says. On
VdbeExec and compressBlock few samples fall in reads at all. The first version
of the figures, which missed part of the row scans, gave up to 9.4% on dense,
d ≤ 180.

The transpose would double the bytes of the costs.

## 5. What would reopen it

Either of these, on an instance that a track needs:

- a solve runs short of memory, its distinct matrices are more than half of
  the peak resident memory, and one of the forms of §2 at least halves them;
- a profile at a fixed node count on a real instance with d of 100 or more
  shows column reads costing at least twice row reads, with at least 20% of
  the samples in them. A transpose could then save 10% or more.

The first instances to try are the ProteinDesign and ProteinFolding entries
of `benchmarks/pbqp-hard.toml`, once their host answers.
