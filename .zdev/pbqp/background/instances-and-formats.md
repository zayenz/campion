# Instances, formats and benchmarks

Read this when you work on I/O converters (S0), the corpus and generators
(S0–S2) or the benchmark harness (S1 onwards).

Provenance: the format and benchmark facts come from the cited
documentation and papers, fetched 2026-11-04. **Unverified** marks claims
that could not be checked.

## Formats to read or write

- **LLVM `.pbqpgraph`.** The text dump is described in
  [reference-implementations.md](reference-implementations.md). Costs are
  floats with about 6 significant digits. Register-class annotations must be
  stripped or kept as labels.
- **pbqp-papa JSON.** Costs are row-major with `"∞"` strings, plus
  `rows`/`columns`/`source`/`target` fields
  (<https://github.com/Maxopoly/pbqp-papa>).
- **toulbar2 `.wcsp`**
  (<https://toulbar2.github.io/toulbar2/formats/wcspformat.html>).
  - The header is `name N maxdom nfun UB`, followed by a line of domain
    sizes.
  - Each function is written as `arity scope… default ntuples` followed by
    tuple lines.
  - Costs are non-negative integers, and any cost ≥ UB means forbidden.
  - A negative arity or tuple count marks a shared table.
- **toulbar2 `.cfn`**
  (<https://toulbar2.github.io/toulbar2/formats/cfnformat.html>).
  - The syntax is lenient JSON.
  - `problem.mustbe` sets the bound and its decimal precision.
  - Functions can be dense or sparse with `defaultcost`, and tables can be
    shared.
  - Costs can be decimal, negative or `inf`.
- **UAI `MARKOV`.** Factor tables hold probabilities. Converting them gives
  costs −log p, so imported UAI instances are float-cost.
- **OpenGM2 hdf5.** `crates/campion-pbqp/formats/opengm.md` describes it.

## Benchmark sources

- **Cost Function Library**
  (<https://forge.inrae.fr/thomas.schiex/cost-function-library>), with
  directories `biqmaclib, crafted, qaplib, qplib, random, real, tsplib`.
  `real/` includes CELAR, ProteinDesign (`protein`), SPOT5, pedigree and
  linkage. A 2024 citable dataset release exists.
- **Hurley et al. 2016** collection: 3026 instances in 5 formats, available
  (checked 2026-11-12) at `genoweb.toulouse.inrae.fr/~degivry/evalgm`.
  Campion refuses its ProteinDesign `.wcsp` files, whose upper bound equals
  the cost sum, so use the UAI files. `CVPR/CVPR_uai.tar.xz` holds the
  OpenGM order-2 sets as UAI, which needs no HDF5
  ([persistency-measure.md](persistency-measure.md)).
- **Pairwise families, usable directly as PBQP**, per Hurley et al.'s
  arity table:
  - CFN: CELAR (d=44), ProteinDesign (d=198, complete graphs), Auction,
    Warehouse.
  - PIC2011: DBN, Grid, ObjectDetection, ProteinFolding (d=503),
    Segmentation, ImageAlignment.
  - CVPR/OpenGM: ColorSeg, InPainting, ObjectSeg, PhotoMontage, SceneDecomp,
    ChineseChars, Matching, MatchingStereo.
  - MaxCSP: BlackHole, Langford, Geometric, EHI, QCP, Coloring, Composed.
- **Not pairwise**, so these must be excluded or binarised: Linkage,
  Pedigree, SPOT5, ProteinInteraction, GeomSurf.
- **OpenGM2 order-2 sets** (Kappes et al.): mrf-stereo, mrf-inpainting,
  mrf-photomontage, color-seg(-N4/N8), inpainting-N4/N8, object-seg,
  dtf-chinesechar, brain-*, scene-decomp, matching, protein-folding,
  knott-3d, modularity-clustering, image-seg.

## Compiler PBQP instances

- No public corpus exists. The only public instances are the three
  pbqp-papa files.
- The agreed sources are:
  - a debug LLVM build with `-regalloc=pbqp -pbqp-dump-graphs` over the LLVM
    test-suite and other open-source code (not SPEC, which cannot be
    redistributed);
  - Campion generators;
- The licence of dumped instances follows the compiled programs. Record
  the provenance and licence for each program in the corpus manifest.
