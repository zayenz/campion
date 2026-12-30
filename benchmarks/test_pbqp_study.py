"""Tests the tie-break key, the derived manifests and the ranking of benchmarks/pbqp_study.py."""

import json
import tomllib
from pathlib import Path

import pytest
from pbqp_study import (
    CONFIGURATIONS,
    HARD_MANIFESTS,
    HARD_TRACK,
    HEURISTICS,
    TRACKS,
    configuration,
    expected_run_configuration,
    features,
    primal_key,
    stress,
    summarize,
    with_threads,
)

DEFAULT, LAP, VAC = "pbqp.dfs_bab_wdeg_edac", "pbqp.dfs_bab_wdeg_edac_lap", "pbqp.dfs_bab_wdeg_vac"


def write_runs(
    out: Path, solver: str, seconds: dict[str, float], refused: tuple[str, ...] = (), unproved: tuple[str, ...] = ()
) -> None:
    """Writes a run of `solver` on every entry of the tracks in `seconds`, which gives each entry's
    seconds; `refused` and `unproved` name entries that it refuses or does not prove."""
    for track, elapsed in seconds.items():
        for manifest in map(Path, (TRACKS | {HARD_TRACK: HARD_MANIFESTS})[track]):
            records, usage = [], []
            for entry in tomllib.loads(manifest.read_text())["instance"]:
                name = entry["name"]
                usage.append(
                    {
                        "name": name,
                        "refusal": "VAC needs i64 or i128 costs" if name in refused else None,
                        "cpu_seconds": elapsed,
                        "peak_rss_bytes": 1,
                        "load_before": 1.0,
                    }
                )
                if name not in refused:
                    records.append(record(name, solver, elapsed, proved=name not in unproved))
            path = out / solver / f"{manifest.stem}.jsonl"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("".join(json.dumps(line) + "\n" for line in records))
            path.with_suffix(".usage.jsonl").write_text("".join(json.dumps(line) + "\n" for line in usage))


def record(name: str, solver: str, seconds: float, *, proved: bool) -> dict[str, object]:
    """Returns the parts of a campion-bench record that the study reads: cost 10, root bound 8."""
    return {
        "name": name,
        "commit": {"id": "c0"},
        "known": {"optimum": "10"},
        "run": {
            "schema_version": 5,
            "status": "optimal" if proved else "feasible",
            "costs": {"digits": 0},
            "solution": {"cost": 10},
            "statistics": {"nodes": 1, "elapsed_seconds": seconds},
            "limits": {"time_seconds": 60},
            "solver": {"id": solver, "configuration": {}, "seed": None},
            "trace": {
                "solutions": [{"cost": 10, "elapsed_seconds": 0.0}],
                "bounds": [{"cost": 8, "elapsed_seconds": 0.0}],
            },
        },
    }


# The keys that the id pattern of pbqp-045, pbqp-110 and pbqp-117 gave: consistency, dead-end
# elimination, RII and ordering. Explicit metadata keeps their order and appends strategy, restart
# and primal component; RII during search ranks 2 since RII at the root only (pbqp-133) ranks 1.
PATTERN_KEYS = {
    "pbqp.dfs_bab": (0, 0, 0, 0),
    "pbqp.dfs_bab_ratio": (0, 0, 0, 1),
    "pbqp.dfs_bab_max_degree": (0, 0, 0, 1),
    "pbqp.dfs_bab_wdeg": (0, 0, 0, 1),
    "pbqp.dfs_bab_fdac": (1, 0, 0, 0),
    "pbqp.dfs_bab_edac": (3, 0, 0, 0),
    "pbqp.dfs_bab_wdeg_fdac": (1, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac": (3, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_fdac_rii": (1, 0, 2, 1),
    "pbqp.dfs_bab_wdeg_edac_rii": (3, 0, 2, 1),
    "pbqp.dfs_bab_wdeg_fdac_alt": (2, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_alt": (4, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_dee": (3, 1, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_dee_sns": (3, 2, 0, 1),
}


def test_pattern_ids_keep_their_keys():
    assert {solver: features(solver) for solver in PATTERN_KEYS} == {
        solver: key + (0, 0, 0, 0, 0, 0) for solver, key in PATTERN_KEYS.items()
    }


def test_pbqp_045_ids_keep_their_order():
    ids = [
        "pbqp.dfs_bab_wdeg_edac_rii",
        "pbqp.dfs_bab_wdeg_fdac",
        "pbqp.dfs_bab_ratio",
        "pbqp.dfs_bab_edac",
        "pbqp.dfs_bab_wdeg_edac",
        "pbqp.dfs_bab",
        "pbqp.dfs_bab_fdac",
        "pbqp.dfs_bab_wdeg_fdac_rii",
    ]
    assert sorted(ids, key=features) == [
        "pbqp.dfs_bab",
        "pbqp.dfs_bab_ratio",
        "pbqp.dfs_bab_fdac",
        "pbqp.dfs_bab_wdeg_fdac",
        "pbqp.dfs_bab_wdeg_fdac_rii",
        "pbqp.dfs_bab_edac",
        "pbqp.dfs_bab_wdeg_edac",
        "pbqp.dfs_bab_wdeg_edac_rii",
    ]


def test_strategy_and_restart_ids_get_their_keys():
    assert features("pbqp.dfs_bab_max_degree_edac") == (3, 0, 0, 1, 0, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_edac_luby") == (3, 0, 0, 0, 0, 1, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_max_degree_edac_luby") == (3, 0, 0, 1, 0, 1, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_luby") == (3, 0, 0, 1, 0, 1, 0, 0, 0, 0)
    assert features("pbqp.hbfs_edac") == (3, 0, 0, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.hbfs_max_degree_edac") == (3, 0, 0, 1, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.hbfs_wdeg_edac") == (3, 0, 0, 1, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_vac_root") == (5, 0, 0, 1, 0, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_vac") == (6, 0, 0, 1, 0, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_lap") == (7, 0, 0, 1, 0, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_subst") == (3, 3, 0, 1, 0, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_be") == (3, 0, 0, 1, 0, 0, 0, 1, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_dds") == (3, 0, 0, 1, 0, 0, 0, 0, 1, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_sym") == (3, 0, 0, 1, 0, 0, 0, 0, 0, 1)


def test_rii_at_the_root_ranks_between_rii_off_and_rii_during_search():
    assert features("pbqp.dfs_bab_wdeg_edac_rii_root") == (3, 0, 1, 1, 0, 0, 0, 0, 0, 0)
    tied = ["pbqp.dfs_bab_wdeg_edac_rii", "pbqp.dfs_bab_wdeg_edac_rii_root", "pbqp.dfs_bab_wdeg_edac"]
    assert sorted(tied, key=features) == [
        "pbqp.dfs_bab_wdeg_edac",
        "pbqp.dfs_bab_wdeg_edac_rii_root",
        "pbqp.dfs_bab_wdeg_edac_rii",
    ]


def test_the_s5b_contenders_rank_by_their_added_features():
    contenders = [
        "pbqp.dfs_bab_wdeg_edac",
        "pbqp.dfs_bab_wdeg_edac_dds",
        "pbqp.dfs_bab_wdeg_edac_rii_root",
        "pbqp.dfs_bab_wdeg_edac_rii",
        "pbqp.dfs_bab_wdeg_vac",
        "pbqp.dfs_bab_wdeg_edac_lap",
    ]
    keys = [features(solver) for solver in contenders]
    assert keys == sorted(set(keys))


def test_a_tie_goes_to_dfs_without_restarts_under_the_same_ordering():
    tied = ["pbqp.hbfs_wdeg_edac", "pbqp.dfs_bab_wdeg_edac_luby", "pbqp.dfs_bab_wdeg_edac"]
    assert min(tied, key=features) == "pbqp.dfs_bab_wdeg_edac"


def test_parallel_ids_get_their_keys_per_thread_count():
    for threads in (1, 2, 4, 8):
        assert features(f"pbqp.phbfs_wdeg_edac@{threads}") == (3, 0, 0, 1, 3, 0, 0, 0, 0, 0)
        assert features(f"pbqp.dhbfs_wdeg_edac@{threads}") == (3, 0, 0, 1, 4, 0, 0, 0, 0, 0)
    # A portfolio has its workers' features: the third worker restarts and the fifth runs RII.
    assert features("pbqp.portfolio@1") == (3, 0, 0, 1, 2, 0, 0, 0, 0, 0)
    assert features("pbqp.portfolio@2") == (3, 0, 0, 1, 2, 0, 0, 0, 0, 0)
    assert features("pbqp.portfolio@4") == (3, 0, 0, 1, 2, 1, 0, 0, 0, 0)
    assert features("pbqp.portfolio@8") == (3, 0, 2, 1, 2, 1, 0, 0, 0, 0)


def test_a_tie_between_parallel_configurations_follows_the_key():
    tied = ["pbqp.dhbfs_wdeg_edac@4", "pbqp.portfolio@4", "pbqp.phbfs_wdeg_edac@4"]
    assert sorted(tied, key=features) == ["pbqp.portfolio@4", "pbqp.phbfs_wdeg_edac@4", "pbqp.dhbfs_wdeg_edac@4"]
    tied = ["pbqp.portfolio@8", "pbqp.dhbfs_wdeg_edac@8", "pbqp.phbfs_wdeg_edac@8"]
    assert sorted(tied, key=features) == ["pbqp.phbfs_wdeg_edac@8", "pbqp.dhbfs_wdeg_edac@8", "pbqp.portfolio@8"]


def test_parallel_ids_record_threads_workers_and_k():
    portfolio = configuration("pbqp.portfolio@2")
    assert (portfolio.threads, portfolio.k) == (2, None)
    assert portfolio.workers == ("pbqp.dfs_bab_wdeg_edac", "pbqp.hbfs_wdeg_edac(seed=pbqp.rn_early_llvm)")
    dhbfs = configuration("pbqp.dhbfs_wdeg_edac@4")
    assert (dhbfs.threads, dhbfs.workers, dhbfs.k) == (4, ("pbqp.hbfs_wdeg_edac",) * 4, 8)
    assert configuration("pbqp.dfs_bab_wdeg_edac").threads == 1


def test_a_parallel_manifest_gives_every_entry_its_thread_count():
    manifest = Path("benchmarks/pbqp-dfs-bab.toml")
    original = tomllib.loads(manifest.read_text())
    assert all("options" not in entry for entry in original["instance"])
    derived = tomllib.loads(with_threads(manifest.read_text(), 4))
    assert [entry.pop("options") for entry in derived["instance"]] == [{"threads": 4}] * len(original["instance"])
    assert derived == original


def test_primal_ids_get_their_keys():
    assert features("pbqp.dfs_bab_wdeg_edac_ls") == (3, 0, 0, 1, 0, 0, 1, 0, 0, 0)
    # The primal portfolio's only exact worker is the default, so it has no restart feature.
    assert features("pbqp.portfolio_primal@4") == (3, 0, 0, 1, 2, 0, 2, 0, 0, 0)


def test_a_tie_goes_to_the_configuration_without_a_primal_component():
    assert min(["pbqp.dfs_bab_wdeg_edac_ls", "pbqp.dfs_bab_wdeg_edac"], key=features) == "pbqp.dfs_bab_wdeg_edac"


def test_primal_ids_record_their_settings():
    assert {solver: (config.seed, config.width) for solver, config in HEURISTICS.items()} == {
        "pbqp.rn_llvm": (None, None),
        "pbqp.rn_beam": (None, 16),
        "pbqp.ls_descent": (0, None),
        "pbqp.ls_tabu": (0, None),
        "pbqp.lns": (0, None),
        "pbqp.fusion": (0, None),
    }
    assert all(config.budget for config in HEURISTICS.values())
    assert configuration("pbqp.dfs_bab_wdeg_edac_ls").budget
    primal = configuration("pbqp.portfolio_primal@4")
    assert (primal.threads, primal.workers) == (
        4,
        ("pbqp.dfs_bab_wdeg_edac", "pbqp.lns", "pbqp.ls_descent", "pbqp.fusion"),
    )


def test_expected_run_configurations_match_what_campion_bench_records():
    assert expected_run_configuration("pbqp.rn_beam") == {"width": "16"}
    assert expected_run_configuration("pbqp.lns") == {}
    assert expected_run_configuration("pbqp.portfolio_primal@4") == {
        "threads": "4",
        "workers": "pbqp.dfs_bab_wdeg_edac, pbqp.lns, pbqp.ls_descent, pbqp.fusion",
    }
    # A default portfolio records its whole list at every thread count, after its sharing prefix.
    workers = expected_run_configuration("pbqp.portfolio@4")["workers"]
    assert workers.startswith("share=on; ")
    assert workers.count(", ") == 7


def test_heuristics_are_ranked_by_primal_score_then_time_score():
    scores = {
        "a": {"primal_score": 0.5, "time_score": 1.0},
        "b": {"primal_score": 0.1, "time_score": 9.0},
        "c": {"primal_score": 0.1, "time_score": 2.0},
        "untraced": {"primal_score": None, "time_score": None},
    }
    assert sorted(scores, key=lambda solver: primal_key(scores[solver])) == ["c", "b", "a", "untraced"]


def test_the_layout_track_weighs_as_much_as_each_other_track(tmp_path: Path):
    write_runs(tmp_path, DEFAULT, {"pairwise": 1.0, "compiler": 1.0, "layout": 7.0})
    write_runs(tmp_path, LAP, {"pairwise": 1.0, "compiler": 2.0, "layout": 1.0})
    summary = summarize(tmp_path, [DEFAULT, LAP])
    assert summary["solvers"][DEFAULT]["par2_score"] == pytest.approx(3.0)
    assert summary["solvers"][DEFAULT]["tracks"]["layout"]["root_gap"] == pytest.approx(0.2)
    assert summary["chosen"] == LAP
    assert summary["sensitivity"] is None


def test_a_solver_that_proves_more_ranks_ahead_of_a_faster_one(tmp_path: Path):
    times = {"pairwise": 1.0, "compiler": 1.0, "layout": 1.0}
    write_runs(tmp_path, DEFAULT, times, unproved=("layout-3153-full.pbqp",))
    write_runs(tmp_path, LAP, {track: 50.0 for track in times})
    summary = summarize(tmp_path, [DEFAULT, LAP])
    assert summary["ranking"] == [LAP, DEFAULT]
    assert summary["chosen"] == LAP


def test_a_refused_entry_leaves_the_ranking_and_counts_as_unproved_in_the_sensitivity_ranking(tmp_path: Path):
    refused = ("layout-3153-full.pbqp",)
    write_runs(tmp_path, DEFAULT, {"pairwise": 2.0, "compiler": 2.0, "layout": 2.0})
    write_runs(tmp_path, VAC, {"pairwise": 1.0, "compiler": 1.0, "layout": 1.0}, refused=refused)
    summary = summarize(tmp_path, [DEFAULT, VAC])
    assert summary["refusals"]["layout"] == [("pbqp-layout/layout-3153-full.pbqp", VAC)]
    assert summary["solvers"][DEFAULT]["tracks"]["layout"]["instances"] == 4
    assert summary["chosen"] == VAC
    sensitivity = summary["sensitivity"]
    assert sensitivity["tracks"][VAC]["layout"]["par2"] == pytest.approx((4 * 1.0 + 120.0) / 5)
    assert sensitivity["chosen"] == DEFAULT


def test_the_hard_track_has_its_own_report_and_does_not_enter_the_ranking(tmp_path: Path):
    tracks = {"pairwise": 1.0, "compiler": 1.0, "layout": 1.0}
    write_runs(tmp_path, DEFAULT, tracks)
    write_runs(tmp_path, LAP, {track: 2.0 for track in tracks})
    without_hard = summarize(tmp_path, [DEFAULT, LAP])
    hard_names = tuple(entry["name"] for entry in tomllib.loads(Path(HARD_MANIFESTS[0]).read_text())["instance"])
    write_runs(tmp_path, DEFAULT, {HARD_TRACK: 60.0}, unproved=hard_names)
    write_runs(tmp_path, LAP, {HARD_TRACK: 1.0})
    assert summarize(tmp_path, [DEFAULT, LAP]) == without_hard
    report = stress(tmp_path, [DEFAULT, LAP])
    assert [report["solvers"][solver]["proved"] for solver in (DEFAULT, LAP)] == [0, len(hard_names)]


def test_heuristics_have_no_tie_break_key():
    for solver in HEURISTICS:
        with pytest.raises(SystemExit, match="standalone heuristic"):
            features(solver)


def test_every_exact_configuration_has_a_key():
    for solver, config in CONFIGURATIONS.items():
        if not config.heuristic:
            features(solver)


def test_an_id_without_metadata_is_refused():
    with pytest.raises(SystemExit, match="no entry in CONFIGURATIONS"):
        features("pbqp.dfs_bab_unknown")
