# Resource-constrained path solvers compared with ESPPRC

This page compares the three solvers of `campion-resource-constrained-path` with
[ESPPRC](https://github.com/rezamirjaliliphd/ESPPRC), a C++17 bidirectional labelling solver
with resource buckets. The comparison is for information, so it sets no speed target. It was
measured with the change that added this comparison, on top of commit `44ad59b0`, on a shared
machine with a load average between 377 and 450. That is about 40 times its 10 cores, so all
times were **measured under load**. Treat the absolute times as rough. The paired ratios and
the counters say more.

## Findings

- No two runs disagreed on the cost of any round. Every returned path passed the harness's
  own check. On the 8 instances with 10 nodes, all 32 rounds also matched exhaustive
  enumeration. Since no cost disagreed, no cost disagreement needed investigating.
- On the 27 generated instances that every solver finished, Campion's forward labelling took
  0.17% to 42% of ESPPRC's time (median paired ratios 0.0017 to 0.42). The four
  smallest ratios, 0.0017 to 0.017, were on instances with 40 or 62 customers and tight
  budgets. On the three dense ones among them (`g40-d1.0-tight-low`, `g40-d1.0-tight-high`
  and `g62-d1.0-tight-low`), 64% to 79% of ESPPRC's profiled time fell outside the
  extension and join stages that its profiler times.
- ESPPRC did better on the fixtures whose first resource counts edges, except `wide40`, where
  forward labelling took 0.77 times its time. On `sri14` forward labelling took 18 times
  ESPPRC's time. On `sri20` and `wide40_deep` no Campion solver finished a round in 60 s, and
  forward labelling still had not finished round 0 of either after 600 s. ESPPRC finished all
  four rounds of them in 10.4 s and 6.6 s. On
  `drone20` the result went the other way: ESPPRC needed 514 s for round 1, and forward
  labelling 1.3 s.
- Campion's bidirectional solver stored 1.04 to 2.2 times as many labels as forward labelling
  and was slower than it on every timed instance (median paired ratios 1.17 to 11.9). Its
  split by edge count lets each half-search extend paths to about (n − 1)/2 edges. On most
  inputs the budgets cap paths below that, so each half may search nearly as much as forward
  labelling does. The label counts fit that explanation, but no run counted the halves
  separately. ESPPRC splits at a moving halfway point of its critical resource instead.
- Bucket screening stored the same labels as the plain join. It made 0% to 75% fewer
  dominance tests and up to 99.99% fewer join tests. Where the plain join took more than a
  millisecond, screening took 0.45 to 1.02 times its time, and less on 15 of those 19
  instances. On the smallest instances it took up to 1.3 times as long. It was never faster
  than forward labelling.
- ESPPRC counted far fewer labels than Campion on the fixtures: 28,605 labels extended on
  `sri14` against 252,177 labels stored by forward labelling. These counters measure different
  things (see [Counters](#counters)). ESPPRC compares unreachable-node sets, not visited sets:
  extending a label marks every node that a single edge cannot reach within the budgets. No
  run isolated what that contributes. Its bounds pruning changed its counts little on
  `sri14` and not at all on `truck`.

## Solvers and settings

| Solver | What runs |
|---|---|
| `labelling` | `labelling::LabellingWorkspace`, forward labelling |
| `bidirectional` | `bidirectional::BidirectionalWorkspace::default()`, the plain join |
| `bucket-screened` | `BidirectionalWorkspace::with_bucket_screening()`, buckets on resource 0, at most 16 per node |
| `espprc` | ESPPRC's `bidirectional::BiDirectional`, configured through the setters its Python wrapper `solve_espprc` calls |

ESPPRC runs with `elementary` on, both directions, bounds pruning on, bitwise visited sets
and its default bucket options (adaptive buckets, bucket dominance, extension and join
screening, initial width 5). It collects no
path lists and has no time limit or threshold. Its floor-cost coefficients (`cg_cut_pi`) are
zero and its lower resource bounds (`min_res`) are zero. Its critical resource is resource 0,
except on `truck`, whose fixture names resource 1. ESPPRC's validated setting requires an
increasing critical resource, and every input here has a positive increment on that resource
on every edge. The `drone20` and `truck` fixtures ask for bounds pruning, and the SRI fixtures
leave the wrapper's default, which is off. The driver turns it on everywhere. With it off,
ESPPRC on `sri14` found the same costs and extended 3% to 5% more labels per round.

- **ESPPRC revision:** `163258d14db25129fcfea3ecf1aba3997717218b` (2026-12-22, which includes
  "Fix ESPPRC resource minima, completion bounds and full path costs"). Licence: MIT, copyright
  Reza Mirjalili. It derives from cspy by David Torres Sanchez, also MIT. Campion's
  repository holds none of ESPPRC's code or fixtures.
- **ESPPRC build:** `benchmarks/espprc/CMakeLists.txt` compiles `benchmarks/espprc/driver.cc`
  with ESPPRC's `src/cc` files out of ESPPRC's tree. It uses AppleClang 21.0.0, C++17,
  `-O3 -Wno-unused-function -Wno-uninitialized` (ESPPRC's own flags) and CMake's `Release`
  type. ESPPRC's `cmake/Dependencies.cmake` fetches fmt 10.2.1, spdlog 1.14.1 and LEMON 1.3.1
  into the build directory, and the recipe stops CMake from using installed fmt or spdlog.
  LEMON needs `-Wno-register` under Clang in C++17. Nothing links OpenMP, so ESPPRC runs
  serially.
- **Campion build:** rustc 1.98.1, the workspace's default release profile, and the example
  `espprc_reference` of `campion-resource-constrained-path`.
- **Machine:** Apple M1 Max, 10 cores, 64 GB, macOS 27.0.1. One thread per solver.
- **Repetitions:** each instance is first solved once by every solver to validate it. Every
  instance on which all four agreed and finished is then timed 5 times. Each repetition runs
  the four solvers in an order that rotates, and a sample is the sum of the four rounds'
  times. The tables give the median with the fastest and slowest sample, and the median of
  the 5 paired ratios with the least and greatest.
- **What is timed:** each driver times the solve of each round alone. ESPPRC's time is
  `run()`, which includes its per-solve preprocessing. Neither time includes reading the file,
  building the graph (`Instance::new`, or ESPPRC's `addNodes` and `addEdge`) or repricing
  (`Instance::set_costs`). ESPPRC has no way to reprice, so its driver builds a new solver for
  each round, outside the timer. Campion's instance computes its least consumption to the sink
  and from the source once, in `Instance::new`, and keeps it between rounds.
- **Timeout:** 60 s for one solver's run of all four rounds. A run that hits it is incomplete:
  the rounds it printed stand, and the others have no result, which is not infeasibility.

## How the two sides see the same problem

Both drivers read one instance file per instance. The harness writes it and checks every
answer against it.

- **Elementarity:** both solvers look for elementary paths. ESPPRC runs with `elementary` on
  and bitwise visited sets, which allow at most 64 nodes, the same limit as Campion's.
- **Costs:** the file holds signed integer costs. Campion reads them as `i64`. ESPPRC reads
  them as `double`, which holds every integer up to 2⁵³ exactly, and no sum here comes close.
  `drone20` has fractional costs, all multiples of 1/190, so the harness multiplies its costs
  by 190. Scaling all costs by one positive factor keeps the order of all paths. Round 0 then
  gives −14274 on both sides, which is the fixture's recorded −75.1263157894737 times 190.
  ESPPRC took 3.47 s on the original costs and 3.21 s on the scaled ones (one run each).
- **Source and sink:** every input models the depot as a source node and a separate sink
  node, ESPPRC's convention. No edge enters the source and none leaves the sink. Campion would
  also accept a source equal to the sink, but no input uses that. ESPPRC reports a path as
  nodes, and no input has parallel edges, so the nodes fix the edges.
- **Resources:** consumption is additive and nonnegative, with an upper budget per resource
  and no lower bound. The fixtures' resources 2 and 3 consume multiples of 0.5, so the harness
  doubles those resources and their budgets. In general it multiplies each resource by the
  least integer that makes its values whole, and rounds the budget down. That keeps every
  integer sum on the same side of the budget.
- **Floor costs:** the SRI fixtures add floor-cost terms through `cg_cut_pi`. Campion has no
  such terms, so the harness drops them. Their recorded reference costs therefore do not apply.
  `drone20` and `truck` have no such terms, and round 0 matches their recorded costs, −14274
  (scaled) and −205.
- **Small case:** ESPPRC's README example, a start, one customer and an end, gives the path
  through the customer at cost −2 in every solver. Once the edge into the customer costs 5,
  every solver gives the direct edge at cost 0. The 8 generated instances with 10 nodes are
  small enough for `brute_force::elementary_paths`. All 32 of their rounds match its
  optimum.

## Inputs

**ESPPRC's bundled fixtures,** in `python/espprc/data`, each checked against the SHA-256
checksum in its manifest:

| Fixture | Nodes | Edges | Resources (budgets after conversion) | Conversion |
|---|---:|---:|---|---|
| `drone20` | 22 | 420 | 26, 8 | costs × 190 |
| `sri20` | 22 | 421 | 8, 20, 10, 10 | resources 2 and 3 × 2; floor costs dropped |
| `sri14` | 16 | 211 | 8, 20, 10, 10 | as `sri20` |
| `sri14_sets` | 81 | 211 | | **unsupported:** 81 nodes, more than Campion's 64. It is `sri14` with renamed nodes and isolated nodes added. |
| `wide40` | 42 | 1,641 | 4, 8, 10, 10 | as `sri20` |
| `wide40_deep` | 42 | 1,641 | 6, 12, 10, 10 | as `sri20` |
| `truck` | 14 | 157 | 10, 480 | none; ESPPRC's critical resource is 1 |

**Generated instances,** seeded by name in `generated_case` of `benchmarks/espprc_reference.py`.
They are vehicle-routing pricing graphs. The source and the sink are the depot, and customers
are random points in a 100 by 100 square. Every customer has an edge from the source and an
edge to the sink, and each ordered pair of customers has an edge with probability `d`.
Resource 0 is the travel time, the rounded distance plus 1. Resource 1 is the load: an edge
consumes its head's demand, from 1 to 10, and an edge into the sink consumes nothing. The grid
is 8, 20, 40 and 62 customers (10 to 64 nodes) × `d` 0.3 and 1.0 × budgets for about 3
(`tight`) or 5 (`loose`) customers per route × prices up to half (`low`) or twice (`high`) the
mean travel time. That gives 32 instances. Each name reads
`g<customers>-d<density>-<budgets>-<prices>`.

**Pricing sequence:** every instance has 4 rounds of costs, and every solver solves them in
order. A generated round's edge cost is its travel time minus a fresh seeded price of its
head, as new duals would set it. A fixture's round 0 is its own costs. Rounds 1 to 3 subtract
a seeded price of the edge's head, up to the median absolute cost.

## Validation

No two runs that finished a round disagreed on its cost. The harness also checks every returned
path itself: it must start at the source, follow edges of the instance, end at the sink,
repeat no node, stay within every budget and cost what the solver reported. Every path passed.
A run that returns no path passes the check, and only agreement on the cost can judge it.
ESPPRC's empty path is not a proof of infeasibility, but every round finished here returned
a path.

These runs did not finish within the 60 s timeout:

| Instance | Incomplete | Finished by |
|---|---|---|
| `drone20` | ESPPRC after round 0 | all three Campion solvers |
| `sri20`, `wide40_deep` | all three Campion solvers, in round 0 | ESPPRC |
| `g40-d0.3-loose-high` | bidirectional, in round 3 | labelling, bucket-screened, ESPPRC |
| `g62-d0.3-loose-high` | all three Campion solvers, in round 0 | ESPPRC |
| `g40-d1.0-loose-high`, `g62-d1.0-loose-low`, `g62-d1.0-loose-high` | all four, in round 0 | none |

After the measurements, single runs with a 600 s timeout and no timing control checked some
of these. ESPPRC finished `drone20`'s round 1 after 514 s, at the same cost as Campion's,
−16348. Forward labelling finished round 0 of `g62-d0.3-loose-high` after 506 s, at ESPPRC's
cost, −584, after 14.4 billion dominance tests. It did not finish round 0 of `sri20` or
`wide40_deep`.

## Times

Milliseconds for all four rounds, median [fastest, slowest] of 5. The ratios are medians of the
paired ratios [least, greatest]. Below 1, the first-named solver was faster.

| Instance | labelling ms | bidirectional ms | bucket-screened ms | ESPPRC ms | labelling/ESPPRC | bidirectional/ESPPRC | bucket-screened/ESPPRC | bucket-screened/bidirectional |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `sri14` | 9,676 [9,081, 12,432] | 28,213 [23,577, 30,376] | 16,544 [13,858, 16,751] | 495 [428, 690] | 18.3 [14.2, 24.7] | 55.5 [34.6, 71] | 32.4 [23.1, 35.2] | 0.594 [0.456, 0.702] |
| `wide40` | 329 [267, 373] | 911 [849, 1,169] | 788 [602, 1,088] | 393 [354, 467] | 0.771 [0.743, 1.01] | 2.39 [1.93, 2.87] | 2.17 [1.37, 2.68] | 0.864 [0.71, 0.931] |
| `truck` | 20.2 [17.9, 25.3] | 49.5 [46.5, 57.4] | 44.0 [42.3, 89.4] | 21.7 [21.5, 56.8] | 0.88 [0.349, 1.04] | 2.14 [0.835, 2.67] | 1.97 [1.48, 2.84] | 0.918 [0.767, 1.89] |
| `g8-d0.3-tight-low` | 0.015 [0.014, 0.027] | 0.028 [0.023, 0.044] | 0.054 [0.029, 0.059] | 0.383 [0.375, 1.51] | 0.0374 [0.0175, 0.071] | 0.06 [0.0284, 0.118] | 0.0787 [0.0358, 0.146] | 1.31 [0.653, 2.44] |
| `g8-d0.3-tight-high` | 0.027 [0.026, 0.049] | 0.054 [0.054, 0.143] | 0.070 [0.068, 0.071] | 0.705 [0.701, 0.787] | 0.0378 [0.033, 0.0695] | 0.0772 [0.0692, 0.203] | 0.0985 [0.0908, 0.0989] | 1.27 [0.474, 1.31] |
| `g8-d0.3-loose-low` | 0.012 [0.011, 0.012] | 0.022 [0.021, 0.033] | 0.027 [0.026, 0.028] | 0.457 [0.437, 0.900] | 0.0252 [0.0134, 0.026] | 0.0476 [0.0241, 0.0721] | 0.0569 [0.03, 0.0622] | 1.24 [0.852, 1.26] |
| `g8-d0.3-loose-high` | 0.053 [0.053, 0.101] | 0.116 [0.114, 0.144] | 0.146 [0.141, 0.267] | 1.09 [1.08, 1.90] | 0.0482 [0.0279, 0.0934] | 0.106 [0.0758, 0.113] | 0.134 [0.0742, 0.229] | 1.26 [0.979, 2.33] |
| `g8-d1.0-tight-low` | 0.022 [0.022, 0.043] | 0.043 [0.042, 0.081] | 0.052 [0.051, 0.101] | 0.894 [0.876, 1.94] | 0.0251 [0.0209, 0.0484] | 0.0485 [0.0223, 0.0902] | 0.0583 [0.0262, 0.113] | 1.22 [0.655, 1.25] |
| `g8-d1.0-tight-high` | 0.091 [0.048, 0.419] | 0.107 [0.106, 0.109] | 0.130 [0.126, 0.244] | 1.20 [1.18, 6.32] | 0.0415 [0.0144, 0.128] | 0.089 [0.0168, 0.0905] | 0.106 [0.0378, 0.11] | 1.23 [1.18, 2.25] |
| `g8-d1.0-loose-low` | 0.023 [0.023, 0.023] | 0.045 [0.044, 0.086] | 0.054 [0.053, 0.104] | 1.12 [1.11, 2.16] | 0.0204 [0.0106, 0.0209] | 0.0399 [0.0393, 0.0713] | 0.0473 [0.0249, 0.0934] | 1.16 [0.628, 2.38] |
| `g8-d1.0-loose-high` | 0.284 [0.280, 0.586] | 0.574 [0.568, 1.04] | 0.615 [0.613, 1.11] | 4.61 [4.56, 10.2] | 0.062 [0.0276, 0.129] | 0.124 [0.0566, 0.228] | 0.133 [0.0604, 0.244] | 1.07 [1.07, 1.09] |
| `g20-d0.3-tight-low` | 0.084 [0.083, 0.164] | 0.175 [0.174, 0.513] | 0.197 [0.192, 0.386] | 2.24 [2.22, 2.26] | 0.0374 [0.0367, 0.0738] | 0.0783 [0.0776, 0.231] | 0.0873 [0.0855, 0.174] | 1.1 [0.408, 2.21] |
| `g20-d0.3-tight-high` | 0.126 [0.125, 0.132] | 0.511 [0.273, 0.567] | 0.581 [0.308, 0.676] | 3.06 [3.03, 5.42] | 0.0412 [0.0231, 0.0433] | 0.164 [0.0503, 0.185] | 0.107 [0.0986, 0.223] | 1.02 [0.602, 2.48] |
| `g20-d0.3-loose-low` | 0.054 [0.048, 0.107] | 0.087 [0.087, 0.187] | 0.104 [0.099, 0.372] | 1.30 [1.24, 4.63] | 0.0389 [0.0103, 0.0833] | 0.0702 [0.0187, 0.151] | 0.08 [0.0224, 0.286] | 1.2 [0.544, 3.93] |
| `g20-d0.3-loose-high` | 5.51 [5.48, 8.62] | 20.0 [17.5, 36.9] | 11.7 [9.57, 12.3] | 16.3 [13.2, 22.1] | 0.416 [0.248, 0.455] | 1.07 [1.02, 2.79] | 0.72 [0.484, 0.933] | 0.48 [0.334, 0.691] |
| `g20-d1.0-tight-low` | 0.270 [0.269, 0.551] | 1.14 [0.569, 2.39] | 0.582 [0.574, 1.25] | 15.3 [9.89, 31.8] | 0.022 [0.0085, 0.0349] | 0.0752 [0.0359, 0.116] | 0.0393 [0.0376, 0.0588] | 0.509 [0.501, 1.09] |
| `g20-d1.0-tight-high` | 0.811 [0.806, 1.66] | 1.92 [1.92, 3.22] | 1.83 [1.81, 3.76] | 18.3 [14.0, 20.7] | 0.0443 [0.0392, 0.118] | 0.129 [0.093, 0.23] | 0.129 [0.0886, 0.205] | 0.939 [0.725, 1.95] |
| `g20-d1.0-loose-low` | 1.61 [1.61, 3.14] | 6.77 [4.01, 7.60] | 3.30 [3.28, 3.30] | 32.9 [29.0, 50.7] | 0.0488 [0.0317, 0.108] | 0.231 [0.0795, 0.236] | 0.0999 [0.0652, 0.113] | 0.488 [0.432, 0.821] |
| `g20-d1.0-loose-high` | 811 [581, 1,058] | 2,648 [1,912, 3,342] | 1,405 [980, 1,867] | 4,135 [3,405, 5,044] | 0.177 [0.147, 0.277] | 0.601 [0.482, 0.778] | 0.34 [0.247, 0.433] | 0.557 [0.485, 0.632] |
| `g40-d0.3-tight-low` | 0.496 [0.490, 1.56] | 1.06 [0.970, 2.09] | 1.02 [1.01, 1.91] | 23.1 [15.7, 34.6] | 0.0256 [0.0215, 0.0451] | 0.0501 [0.0293, 0.0941] | 0.0526 [0.0293, 0.0828] | 1 [0.487, 1.8] |
| `g40-d0.3-tight-high` | 1.26 [0.643, 1.28] | 1.54 [1.46, 1.88] | 1.54 [1.48, 3.02] | 17.0 [16.6, 22.3] | 0.0573 [0.0378, 0.0741] | 0.0858 [0.0688, 0.111] | 0.0931 [0.0664, 0.178] | 1.02 [0.949, 1.61] |
| `g40-d0.3-loose-low` | 6.51 [6.07, 9.34] | 20.8 [20.4, 24.6] | 13.5 [12.6, 16.6] | 147 [67.5, 203] | 0.0458 [0.032, 0.0899] | 0.151 [0.102, 0.335] | 0.0975 [0.0749, 0.186] | 0.62 [0.555, 0.801] |
| `g40-d1.0-tight-low` | 3.58 [3.21, 6.98] | 7.38 [7.33, 12.8] | 7.50 [6.86, 10.3] | 823 [697, 1,248] | 0.00431 [0.00258, 0.00848] | 0.00983 [0.00589, 0.0147] | 0.00921 [0.00601, 0.0148] | 1.02 [0.579, 1.4] |
| `g40-d1.0-tight-high` | 4.66 [4.63, 10.3] | 12.9 [11.6, 16.8] | 10.7 [9.75, 11.4] | 1,255 [1,130, 1,278] | 0.00413 [0.00369, 0.00814] | 0.0101 [0.00919, 0.0149] | 0.00854 [0.00763, 0.0101] | 0.757 [0.672, 0.914] |
| `g40-d1.0-loose-low` | 2,767 [2,447, 3,174] | 8,105 [7,782, 8,761] | 3,868 [3,532, 4,627] | 10,862 [9,767, 11,231] | 0.25 [0.221, 0.292] | 0.79 [0.716, 0.834] | 0.354 [0.323, 0.435] | 0.448 [0.436, 0.595] |
| `g62-d0.3-tight-low` | 1.85 [1.85, 10.3] | 4.05 [4.00, 6.95] | 4.05 [4.03, 7.25] | 109 [70.3, 144] | 0.017 [0.0128, 0.112] | 0.05 [0.0278, 0.0757] | 0.0441 [0.028, 0.0576] | 1.01 [0.582, 1.79] |
| `g62-d0.3-tight-high` | 10.7 [8.55, 17.0] | 24.8 [23.0, 33.2] | 18.8 [17.6, 21.7] | 425 [264, 484] | 0.0282 [0.0177, 0.0643] | 0.0585 [0.0476, 0.1] | 0.051 [0.0364, 0.0691] | 0.735 [0.566, 0.875] |
| `g62-d0.3-loose-low` | 63.3 [59.6, 159] | 826 [737, 1,022] | 407 [237, 461] | 1,837 [1,607, 1,975] | 0.0341 [0.032, 0.0988] | 0.429 [0.401, 0.636] | 0.206 [0.129, 0.287] | 0.468 [0.322, 0.493] |
| `g62-d1.0-tight-low` | 6.09 [6.05, 8.78] | 13.8 [13.5, 39.6] | 14.1 [12.6, 23.2] | 3,871 [3,040, 4,246] | 0.00166 [0.00148, 0.00227] | 0.00444 [0.00337, 0.0102] | 0.00425 [0.00342, 0.00548] | 0.958 [0.455, 1.04] |
| `g62-d1.0-tight-high` | 209 [95.1, 286] | 787 [757, 839] | 561 [380, 615] | 9,008 [8,185, 9,847] | 0.0234 [0.0116, 0.029] | 0.0874 [0.0852, 0.0956] | 0.0593 [0.0464, 0.0691] | 0.678 [0.485, 0.811] |

Even on 10 nodes ESPPRC took 0.38 to 4.6 ms for four rounds, against 0.012 to 0.28 ms for
forward labelling. Its profiler put 23% to 77% of that time outside its extension and join
stages.

## Counters

The counters come from the validation run, summed over the four rounds. Campion counts the
labels it stores, the dominance tests between a new label and a listed one, the forward and
backward pairs the join examines, and the bucket bound tests of screening. ESPPRC's profiled
run counts the labels it extends, the label pairs it compares for dominance and the label
pairs it joins. Profiling adds timers to ESPPRC, so that run is neither timed nor compared. The two
sets do not measure the same events: a Campion label can be stored and dropped before it is
extended, and ESPPRC's dominance pairs follow its own indexing. Compare each solver's counts
across instances rather than across solvers. Bucket screening stores the same labels as the
plain join on every instance, so its column omits them.

| Instance | labelling labels / dominance | bidirectional labels / dominance / join | bucket-screened dominance / join / bucket | ESPPRC labels extended / dominance pairs / join pairs |
|---|---:|---:|---:|---:|
| `drone20` | 120 k / 343.0 M | 240 k / 690.6 M / 150.4 M | 532.0 M / 128.7 M / 4.3 M | 23 k / 1.4 M / 52.8 M (round 0 only) |
| `sri20` | incomplete | incomplete | incomplete | 107 k / 2.1 M / 8.8 M |
| `sri14` | 252 k / 1,377.6 M | 498 k / 2,675.7 M / 535.5 M | 1,547.3 M / 60 k / 9.2 M | 29 k / 561 k / 1.3 M |
| `wide40` | 70 k / 33.4 M | 137 k / 63.5 M / 26.5 M | 58.8 M / 4,361 / 684 k | 4,630 / 117 k / 463 k |
| `wide40_deep` | incomplete | incomplete | incomplete | 108 k / 934 k / 19.4 M |
| `truck` | 18 k / 5.7 M | 35 k / 10.9 M / 2.3 M | 7.0 M / 2.2 M / 230 k | 3,547 / 63 k / 60 k |
| `g20-d0.3-loose-high` | 8,763 / 1.5 M | 17 k / 2.8 M / 1.1 M | 1.4 M / 14 k / 183 k | 3,484 / 79 k / 3,278 |
| `g20-d1.0-loose-high` | 62 k / 54.5 M | 123 k / 109.1 M / 34.3 M | 64.8 M / 5.5 M / 2.1 M | 43 k / 1.1 M / 14.8 M |
| `g40-d1.0-tight-high` | 6,086 / 583 k | 12 k / 1.2 M / 451 k | 636 k / 70 k / 85 k | 5,317 / 124 k / 370 k |
| `g40-d1.0-loose-low` | 68 k / 92.6 M | 137 k / 185.1 M / 80.7 M | 127.7 M / 567 k / 2.7 M | 78 k / 2.8 M / 1.0 M |
| `g62-d0.3-loose-low` | 32 k / 10.6 M | 70 k / 24.0 M / 10.5 M | 14.7 M / 33 k / 825 k | 37 k / 527 k / 1,692 |
| `g62-d1.0-tight-high` | 39 k / 19.2 M | 79 k / 38.3 M / 12.8 M | 22.3 M / 1.1 M / 928 k | 38 k / 728 k / 9.3 M |

The validation records hold the counts of every instance. Screening removed the fewest join
tests on `truck`, 6.5% against 14% on `drone20` and 99.99% on `sri14`. On `truck`, resource 0,
which Campion buckets on, counts stops: each edge consumes 0 or 1 of a budget of 10. ESPPRC
buckets on its critical resource, travel time, instead. These measurements did not vary the
bucket resource or the cap of 16 buckets per node.

## Trade-offs and limitations

- **Split rule.** Campion's split by edge count is exact whatever the resource increments. A
  halfway split on one resource could miss a path that crosses the half on an edge that
  consumes nothing (see [the bidirectional module](../../crates/campion-resource-constrained-path/src/bidirectional.rs)).
  Here it cost up to twice the labels. On the SRI and wide fixtures, for example, the first
  resource allows at most 4 to 8 edges, and both halves search up to that limit. ESPPRC's
  moving halfway split relies on its critical resource increasing on every edge, which held
  on every input here.
- **Dominance.** ESPPRC's unreachable-node sets let a label dominate others whose budgets
  already exclude the same nodes. Campion's visited sets do not. On the SRI and wide fixtures,
  whose first resource allows at most 4 to 8 edges, that gap is the likeliest cause of the
  difference in label counts, though no run isolated it. The generated instances favoured
  Campion. ESPPRC's profiled time went to different stages on different instances. It went
  mostly to work outside extension and join on `g40-d1.0-tight-low`, `g40-d1.0-tight-high`
  and `g62-d1.0-tight-low`. Joining took most of it on `drone20`'s round 0 (3.0 of 3.6
  seconds) and on `g20-d1.0-loose-high` (2.5 of 4.9 seconds), and half on
  `g62-d1.0-tight-high` (3.28 of 6.57 seconds). Extension took most of it on
  `g40-d1.0-loose-low` (8.25 of 9.59 seconds).
- **Repricing.** Campion keeps the instance and the workspace between rounds. ESPPRC builds a
  new solver for each round, outside the timer here, and repeats its preprocessing inside
  `run()` each time.
- **Which side the setup favours.** Timing ESPPRC's preprocessing in every round, while
  Campion keeps its resource bounds from `Instance::new`, favours Campion, most on the
  smallest instances. Turning on bounds pruning and bitwise sets favours ESPPRC. Bucketing on
  resource 0 holds back Campion's screening on `truck`.
- **Not measured:** ESPPRC's floor-cost (SRI) terms, time windows, parallel modes, lower
  resource bounds and its time limit. Campion's interrupted outcomes, graphs over 64 nodes,
  parallel edges and a source equal to the sink. ESPPRC reports no termination status, and a
  run that hit the harness's timeout counts as incomplete, never as infeasible.
- **Load.** Every figure was measured at a load average of 377 to 450 on 10 cores.
  The slowest of 5 samples was up to 8.6 times the fastest (forward labelling on
  `g8-d1.0-tight-high`).

## Reproduce

```sh
just espprc-reference
```

The recipe clones ESPPRC into `target/espprc/source` and checks out the pinned revision. It
builds the driver in `target/espprc/build`, builds the example `espprc_reference` in release
mode, and runs `benchmarks/espprc_reference.py` with any options it is given. The script
writes the instance files and the records `validation.jsonl` and `timing.jsonl` to
`target/espprc/results`, or to `--out DIR`. `--match REGEX` selects instances by name,
`--repeats N` sets the repetitions (5) and `--timeout SECONDS` the timeout of a run (60). The
runs above held the shared measurement lock in four parts, each with its own `--out`:

```sh
just espprc-reference --out target/espprc/results-fixtures --match '^(drone20|sri|wide|truck)'
just espprc-reference --out target/espprc/results-g8-g20 --match '^g(8|20)-'
just espprc-reference --out target/espprc/results-g40 --match '^g40-'
just espprc-reference --out target/espprc/results-g62 --match '^g62-'
```

They took 15, 1, 10 and 17 minutes. The tables come from those runs' printed output and
`timing.jsonl`. After the measurements, the example's workspaces moved into boxes, it began to
print the cost that the solver returned rather than the cost of its path, and the script's
printed ratios changed format. None of this was timed again.
