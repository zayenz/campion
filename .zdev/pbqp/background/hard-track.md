# The hard pairwise track and toulbar2 on the compiler track

Read this before ranking a bound or search change on the pairwise track, or
before comparing Campion with toulbar2 on the compiler track.

The pairwise track was saturated: the default solves its 43 instances at PAR2
1.17 s, and on the compiler track every configuration proves the same 25 of
30 (`docs/algorithms/pbqp-dfs-bab-wdeg-edac.md`). pbqp-107 added
`benchmarks/pbqp-hard.toml`, a track that the default mostly does not solve
in 60 s, and measured toulbar2 at its defaults on the 30 compiler instances,
which no record held before.

## 1. Provenance

Measured on 29–30 November 2026, 23:03–01:42 local time (UTC+1), on an Apple
M1 Max with 64 GB and 10 cores, macOS 27.0.1, rustc 1.98.1, default release
profile. Campion was commit `c0c6332`, built by `just bench` and recorded as
`dirty: false`. The new manifest was an untracked file in that checkout, so
the solver code is exactly `c0c6332`. toulbar2 was pytoulbar2 1.4.0.1 from the
`toulbar2` dependency group (`uv.lock`), toulbar2 `v1.2.1-446-ge5e9fc74`
([toulbar2-gap.md](toulbar2-gap.md)), run through
`benchmarks/toulbar2_reference.py` with `--configuration defaults
--lc-level 4`. That sets only `LcLevel = 4` (EDAC*), toulbar2's own default,
so every other option is at its default, HBFS and DEE included. Each run is
a fresh process with a 60 s limit, wall clock for Campion and CPU time for
toulbar2. toulbar2's seconds are the wall time of its `Solve`, which is why
its limited runs report more than 60.

Every figure below comes from a file under `target/pbqp-107/` of the task
checkout `/Users/zayenz/projects/campion-pbqp-108`, which is not tracked:
the run records in `runs/`, the load readings in `load.log`, and the tables
in `summaries-*.md`, which `scripts/summarise.py` and
`scripts/record_tables.py` write from those records.

## 2. Load

The load rule of the brief applies (user decision, 2026-11-22): load never
rejects a run, and a figure with a reading above the core count, 10, is
**measured under load**. The runs went one at a time in the order below.
Readings are the one-minute load average (`sysctl -n vm.loadavg`) just before
and just after each run (`load.log`):

| Run | Local time | Before | After |
|---|---|---:|---:|
| Screen, Campion, 50 candidates | 23:03–23:55 | 350.55 | 143.46 |
| Screen, toulbar2, 50 candidates | 23:56–00:31 | 132.38 | 12.14 |
| 1UBI.13p.19aa, toulbar2, 600 s | 00:32–00:42 | 9.61 | 5.69 |
| 1UBI.13p.19aa, Campion, 600 s | 00:42–00:52 | 5.69 | 6.49 |
| `just bench benchmarks/pbqp-hard.toml` | 00:53–01:11 | 7.19 | 22.98 |
| `just toulbar2-reference benchmarks/pbqp-compiler.toml` | 01:11–01:18 | 22.98 | 40.55 |
| Repeat 1, hard subset, Campion | 01:18–01:20 | 27.41 | 52.86 |
| Repeat 2, hard subset, Campion | 01:20–01:22 | 52.86 | 25.89 |
| Repeat 3, hard subset, Campion | 01:22–01:24 | 25.89 | 117.89 |
| Repeat 1, compiler subset, toulbar2 | 01:24–01:30 | 117.89 | 29.58 |
| Repeat 2, compiler subset, toulbar2 | 01:30–01:36 | 29.58 | 7.28 |
| Repeat 3, compiler subset, toulbar2 | 01:36–01:42 | 7.28 | 10.30 |

Every run except the two 600 s runs has a reading above 10, so every time,
PAR2 and proved-within-the-limit count below is measured under load. Proved
optima, root bounds and the node counts of completed proofs do not depend
on load. The cost and bound a run reaches at the limit do (§5). The repeats
in §5 show how much the limit-bound figures move.

## 3. The hard track

**Candidates.** 50 public pairwise instances from the families the brief
names, with checksums:

- CELAR: 16 from the Cost Function Library;
- ProteinDesign: 7, as UAI, and ProteinFolding: 12, from the Hurley et al.
  2016 collection (evalgm);
- PIC2011 Grid: 3, from evalgm;
- QAPLIB: 12 of size 14–16.

OpenGM's other order-2 sets are only in evalgm's `CVPR_uai.tar.xz`, and
manifest archives must be `.tar.gz`, so ProteinFolding, the protein-folding
set of Yanover et al. that OpenGM2 lists among its order-2 sets, stands in
for OpenGM, as in [persistency-measure.md](persistency-measure.md).
`scripts/candidates.py` fetched them and wrote `screen.toml`. The default
proved 15 of the 50 (`runs/screen-campion.jsonl`) and toulbar2 28
(`runs/screen-toulbar2.jsonl`).

**Selection.** The rule was: the default leaves it unsolved, toulbar2 proves
it or a published optimum exists, and the families stay mixed. A few
instances that the default solves in 3–52 s stay in, so that speed-ups
also rank. The manifest's header lists what was left out and why. The 20,
with the run of `just bench benchmarks/pbqp-hard.toml`
(`runs/hard-campion.jsonl`, summary `summaries-record-tables.md`):

| Instance | Status | Cost | Lower bound | Known | Nodes | Seconds |
|---|---|---:|---:|---:|---:|---:|
| CELAR6-SUB2 | optimal | 2746 | 2746 | 2746 | 130,043 | 17.41 |
| CELAR6-SUB3 | feasible | 3079 | 0 | 3079 | 431,139 | 60.00 |
| CELAR6-SUB4 | feasible | 3230 | 0 | 3230 | 413,158 | 60.00 |
| CELAR7-SUB2 | optimal | 173252 | 173252 | 173252 | 248,539 | 30.62 |
| CELAR7-SUB3 | feasible | 203460 | 0 | 203460 | 620,603 | 60.00 |
| CELAR7-SUB4 | feasible | 242443 | 0 | 242443 | 585,631 | 60.00 |
| graph06 | feasible | 15194 | 4111 | 4123 | 157,728 | 60.00 |
| 1CKK | feasible | 1163604 | 937922 | 1131100 | 3,000 | 60.00 |
| 1CM1 | feasible | 1036241 | 913887 | 1036240 | 4,930 | 60.00 |
| 1SY9 | optimal | 746968 | 746968 | 746968 | 476 | 3.53 |
| 2BBN | feasible | 1190704 | 933673 | 1076416 | 2,952 | 60.10 |
| 2FOT | feasible | 1179089 | 1057564 | 1177658 | 4,767 | 60.04 |
| 2HQW | feasible | 1211852 | 1058441 | 1211526 | 6,604 | 60.00 |
| 3BXL | feasible | 1029839 | 908681 | 1029725 | 3,208 | 60.18 |
| 2DHC.14p.19aa | optimal | 0.505792 | 0.505792 | 0.505792 | 5,511 | 5.83 |
| 1UBI.13p.19aa | feasible | 0.121365 | 0.117593 | ≤ 0.121179 | 54,965 | 60.01 |
| grid20x20.f10 | feasible | 107377 | 18136 | 91581 | 1,561,176 | 60.00 |
| had14 | feasible | 2882 | 622 | 2724 | 2,686,921 | 60.00 |
| chr15a | optimal | 9896 | 9896 | 9896 | 132,134 | 3.20 |
| scr15 | optimal | 51140 | 51140 | 51140 | 220,424 | 9.29 |

The default proves 6 and leaves **14 unsolved**, at PAR2 87.49 s, with no
contradiction of a known value (measured under load). In the screen,
under heavier load, it left 15: CELAR7-SUB2 then stopped at the limit, and
CELAR6-SUB2 took 52 s. Of the same 20, toulbar2 at its defaults proved 17
in the screen, each at the manifest's value
(`runs/screen-toulbar2-hard-agree.txt`). It left 1UBI.13p.19aa, grid20x20.f10
and had14 open.

**Known values.** Each has its source in the manifest. In short:

- CELAR: the Cost Function Library's `.ub` files.
- ProteinFolding: the optima that toulbar2 proved in Hurley et al.'s
  `results.csv`.
- grid20x20.f10: proved by CPLEX, MaxHS and daoopt in the same file.
- QAPLIB: the (OPT) `.sln` costs.
- 2DHC.14p.19aa: both solvers proved it here, at Campion's UAI scale.
- 1UBI.13p.19aa: a `best_bound`, toulbar2's 0.121179, the lowest cost any
  run here found. Campion found 0.121365 in 60 s and 0.121254 in 600 s
  (`runs/ubi-campion-600.jsonl`). toulbar2 found 0.121179 in both 60 s and
  600 s, with lower bound 0.119797 at 600 s (`runs/ubi-toulbar2-600.jsonl`).

`listing/results.csv`, `listing/readme.txt` and `listing/sln/` keep the
copies read.

**Observations.**

1. On CELAR the default finds the optimum of all six CELAR6 and CELAR7
   instances. It proves CELAR6-SUB2 and CELAR7-SUB2, but on the other four
   its lower bound stays at 0. The track rewards bound and proof work
   there, not the primal side.
2. On the six ProteinFolding instances it does not prove, the default's
   bound is 10–17% below the optimum after 60 s; it proves 1SY9 in 3.5 s.
   toulbar2 proves these six in 6–38 s. Their size dominates:
   the default completes 2,952–6,604 nodes on them.
3. grid20x20.f10 and had14 stay open for both solvers. They rank the
   primal side and large bound gains. grid20x20.f10's root bound, 18,136,
   matches [persistency-measure.md](persistency-measure.md) §3.

## 4. toulbar2 on the compiler track

`just toulbar2-reference benchmarks/pbqp-compiler.toml --configuration
defaults --lc-level 4` (`runs/compiler-toulbar2.jsonl`). Costs and bounds
are in source units:

| Instance | Status | Cost | Lower bound | Nodes | Seconds |
|---|---|---:|---:|---:|---:|
| aarch64 bzip2 BZ2_bzlibVersion.0 | optimal | 0 | 0 | 0 | 0.000 |
| aarch64 mbedtls mbedtls_dhm_get_value.0 | optimal | 0 | 0 | 0 | 0.001 |
| aarch64 mbedtls mbedtls_x509write_crt_set_serial_raw.0 | optimal | 0 | 0 | 0 | 0.001 |
| aarch64 comd typeNotSupported.0 | optimal | 0 | 0 | 3 | 0.001 |
| x86_64 sqlite sqlite3VdbeIntValue.0 | optimal | 0 | 0 | 0 | 0.000 |
| x86_64 sqlite sqlite3_str_append.0 | optimal | 0 | 0 | 4 | 0.001 |
| aarch64 mbedtls mbedtls_entropy_init.0 | optimal | 1 | 1 | 5 | 0.001 |
| x86_64 sqlite sqlite3_bind_text64.0 | optimal | 0 | 0 | 6 | 0.001 |
| aarch64 mbedtls mbedtls_mpi_core_uint_le_mpi.0 | optimal | 0 | 0 | 12 | 0.002 |
| x86_64 lua str_lower.0 | optimal | 4 | 4 | 1 | 0.000 |
| x86_64 stanford Move.0 | optimal | 4 | 4 | 5 | 0.001 |
| x86_64 mbedtls psa_generate_random.0 | optimal | 9 | 9 | 5 | 0.001 |
| x86_64 sqlite sqlite3ResolveExprNames.0 | optimal | 3 | 3 | 3 | 0.001 |
| x86_64 sqlite quickscan.0 | optimal | 0 | 0 | 8 | 0.001 |
| aarch64 mbedtls mbedtls_ssl_check_record.0 | optimal | 6 | 6 | 4 | 0.001 |
| aarch64 minigmg CG.0 | optimal | 13 | 13 | 5 | 0.001 |
| x86_64 sqlite utf8_width_print.1 | optimal | 6 | 6 | 9 | 0.002 |
| aarch64 mbedtls ecjpake_zkp_write.0 | limit | 21.00157 | 12 | 2,495,756 | 60.654 |
| x86_64 sqlite sqlite3AddDefaultValue.1 | optimal | 11 | 11 | 5 | 0.001 |
| x86_64 sqlite sqlite3SrcListDelete.0 | optimal | 9 | 9 | 2 | 0.001 |
| x86_64 mbedtls x509_get_crt_ext.1 | optimal | 6 | 6 | 5 | 0.001 |
| aarch64 sqlite pragmaVtabConnect.0 | optimal | 11 | 11 | 14 | 0.007 |
| aarch64 mbedtls mbedtls_to_psa_error.0 | optimal | 0 | 0 | 6 | 0.003 |
| aarch64 xsbench load_mats.1 | optimal | 13 | 13 | 19 | 0.007 |
| aarch64 mbedtls mpi_miller_rabin.0 | limit | 78.00062 | 24 | 849,660 | 60.840 |
| x86_64 sqlite convertToWithoutRowidTable.0 | limit | 77.55789 | 25 | 1,649,407 | 63.232 |
| x86_64 sqlite generateSortTail.1 | optimal | 14 | 14 | 25 | 0.013 |
| aarch64 sqlite sqlite3GenerateConstraintChecks.0 | limit | 1166.09344 | 151 | 31,250 | 60.309 |
| x86_64 bzip2 BZ2_compressBlock.2 | limit | 26 | 23 | 1,927,813 | 66.761 |
| aarch64 sqlite sqlite3VdbeExec.1 | optimal | 321 | 321 | 734 | 0.770 |

toulbar2 proves **25 of 30** at PAR2 20.03 s (measured under load). Its 25
optima equal the manifest's known optima
(`runs/compiler-toulbar2-agree.txt`).

Against Campion:

- `pbqp.dfs_bab_wdeg_edac` also proves 25 of 30, at PAR2 20.10 s in
  `docs/algorithms/pbqp-dfs-bab-wdeg-edac.md` and 20.06 s in
  [toulbar2-gap.md](toulbar2-gap.md) §11 (not rerun here), and `pbqp.dfs_bab_wdeg_edac_lap` proves
  30 of 30 at 0.40 s ([toulbar2-gap.md](toulbar2-gap.md) §11, measured under
  load).
- toulbar2 leaves open the same five instances as Campion's default.
- Its lower bound on each of the five is Campion's root bound: 12, 24, 25,
  151 and 23.
- It finds the best-known cost on three of the five: ecjpake_zkp_write
  21.00157, mpi_miller_rabin 78.00062 and BZ2_compressBlock.2 26.
- It trails the manifest's best bound on the other two:
  convertToWithoutRowidTable 77.55789 against 59.06431, and
  sqlite3GenerateConstraintChecks 1166.09344 against 1009.06472. lap proves
  both optima, 59.06431 and 1009.06472; its root bounds on them are
  59.04024 and 1006.33942 (§11).

The Objective's aim on this track, to beat toulbar2 outright, holds for
`pbqp.dfs_bab_wdeg_edac_lap` but not for the default.

## 5. Spread of three repeats

**Campion, hard track.** `target/pbqp-107/repeat-hard.toml` is six
entries of `pbqp-hard.toml`. Its three runs are `runs/repeat-hard-{1,2,3}.jsonl`
(`summaries-repeat-hard.md`). Seconds and nodes are min / median / max:

| Instance | Status | Seconds | Nodes | Cost |
|---|---|---|---|---|
| CELAR6-SUB2 | optimal ×3 | 16.92 / 16.99 / 18.39 | 130,043 ×3 | 2746 |
| CELAR6-SUB3 | limit ×3 | 60.00 / 60.00 / 60.09 | 360,493 / 385,232 / 442,167 | 3079 |
| 1SY9 | optimal ×3 | 3.59 / 3.62 / 5.81 | 476 ×3 | 746968 |
| 2DHC.14p.19aa | optimal ×3 | 5.65 / 5.68 / 5.84 | 5,511 ×3 | 0.505792 |
| chr15a | optimal ×3 | 3.22 / 3.24 / 3.28 | 132,134 ×3 | 9896 |
| scr15 | optimal ×3 | 8.99 / 9.08 / 9.24 | 220,424 ×3 | 51140 |

**toulbar2, compiler track.** `target/pbqp-107/repeat-compiler.toml` is
the five open instances plus the two slowest proved ones. Its three runs are
`runs/repeat-compiler-toulbar2-{1,2,3}.jsonl` (`summaries-repeat-compiler-toulbar2.md`):

| Instance | Status | Seconds | Nodes | Cost |
|---|---|---|---|---|
| ecjpake_zkp_write.0 | limit ×3 | 60.87 / 66.07 / 67.55 | 2,458,256 / 2,461,805 / 2,493,255 | 21.00157 |
| mpi_miller_rabin.0 | limit ×3 | 60.22 / 60.38 / 65.43 | 812,082 / 851,900 / 853,763 | 78.00062 |
| convertToWithoutRowidTable.0 | limit ×3 | 60.16 / 60.32 / 60.57 | 1,663,036 / 1,694,382 / 1,695,956 | 77.55789 |
| sqlite3GenerateConstraintChecks.0 | limit ×3 | 60.18 / 61.12 / 61.19 | 29,300 / 30,030 / 30,062 | 1166.51558 |
| BZ2_compressBlock.2 | limit ×3 | 60.20 / 60.79 / 67.33 | 1,869,449 / 2,010,674 / 2,016,795 | 26 |
| sqlite3VdbeExec.1 | optimal ×3 | 0.780 / 0.789 / 0.792 | 734 ×3 | 321 |
| generateSortTail.1 | optimal ×3 | 0.013 / 0.014 / 0.014 | 25 ×3 | 14 |

*Inference.* A completed proof repeats node for node, and its time stayed
within 9% of its median, except 1SY9's 5.81 s outlier, 60% above its
median, in the run whose reading after was 117.89. A run stopped by the
limit varies in nodes by up to 23% between repeats (CELAR6-SUB3), and
its cost can differ: toulbar2's sqlite3GenerateConstraintChecks found
1166.51558 in all three repeats and 1166.09344 in the main run. A
difference of a few percent in time, or a node count at the limit, is
therefore within noise under this load. So is a change in what is proved
within the limit or the bound reached at the limit: on the same 20
instances the screen proved five and the official run six, because
CELAR7-SUB2 stopped at the limit with bound 0 in the screen and proved
optimal in 30.6 s in the official run. Only root bounds, proved optima
and the node counts of completed proofs are free of load noise.

## 6. Reproducing

From a checkout of `c0c6332` plus `benchmarks/pbqp-hard.toml`, with P =
`target/pbqp-107` and the scripts copied from the task checkout:

```sh
python3 -I $P/scripts/candidates.py $P/downloads $P/screen.toml
cargo build --release --locked -p campion-bench -p campion-cli
$P/scripts/run.sh screen-campion $P/runs/screen-campion.jsonl target/release/campion-bench $P/screen.toml
$P/scripts/run.sh screen-toulbar2 $P/runs/screen-toulbar2.jsonl uv run --locked --isolated \
  --only-group toulbar2 python benchmarks/toulbar2_reference.py target/release/campion \
  $P/screen.toml --configuration defaults --lc-level 4
$P/scripts/run.sh hard-campion $P/runs/hard-campion.jsonl just bench benchmarks/pbqp-hard.toml
$P/scripts/run.sh compiler-toulbar2 $P/runs/compiler-toulbar2.jsonl \
  just toulbar2-reference benchmarks/pbqp-compiler.toml --configuration defaults --lc-level 4
python3 -I $P/scripts/subset.py benchmarks/pbqp-hard.toml $P/repeat-hard.toml CELAR6-SUB2.wcsp.xz \
  CELAR6-SUB3.wcsp.xz 1SY9.wcsp.xz 2DHC.14p.19aa.usingEref_self_digit2.uai.xz chr15a.dat scr15.dat
for i in 1 2 3; do $P/scripts/run.sh repeat-hard-$i $P/runs/repeat-hard-$i.jsonl \
  target/release/campion-bench $P/repeat-hard.toml; done
```

The 600 s runs use `$P/ubi-reference.toml`, and the compiler repeats use
`$P/repeat-compiler.toml`, which `subset.py` writes from
`benchmarks/pbqp-compiler.toml` with the seven names in §5. `run.sh` appends
each run's load readings to `$P/load.log`. `scripts/summarise.py`,
`scripts/agree.py` and `scripts/record_tables.py` write the tables.
