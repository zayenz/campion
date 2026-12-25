"""Tests the tie-break key and the derived manifests of benchmarks/pbqp_study.py."""

import tomllib
from pathlib import Path

import pytest
from pbqp_study import (
    CONFIGURATIONS,
    HEURISTICS,
    configuration,
    derive_manifest,
    expected_run_configuration,
    features,
    primal_key,
)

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
        solver: key + (0, 0, 0, 0, 0) for solver, key in PATTERN_KEYS.items()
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
    assert features("pbqp.dfs_bab_max_degree_edac") == (3, 0, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_edac_luby") == (3, 0, 0, 0, 0, 1, 0, 0, 0)
    assert features("pbqp.dfs_bab_max_degree_edac_luby") == (3, 0, 0, 1, 0, 1, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_luby") == (3, 0, 0, 1, 0, 1, 0, 0, 0)
    assert features("pbqp.hbfs_edac") == (3, 0, 0, 0, 1, 0, 0, 0, 0)
    assert features("pbqp.hbfs_max_degree_edac") == (3, 0, 0, 1, 1, 0, 0, 0, 0)
    assert features("pbqp.hbfs_wdeg_edac") == (3, 0, 0, 1, 1, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_vac_root") == (5, 0, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_vac") == (6, 0, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_lap") == (7, 0, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_subst") == (3, 3, 0, 1, 0, 0, 0, 0, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_be") == (3, 0, 0, 1, 0, 0, 0, 1, 0)
    assert features("pbqp.dfs_bab_wdeg_edac_dds") == (3, 0, 0, 1, 0, 0, 0, 0, 1)


def test_rii_at_the_root_ranks_between_rii_off_and_rii_during_search():
    assert features("pbqp.dfs_bab_wdeg_edac_rii_root") == (3, 0, 1, 1, 0, 0, 0, 0, 0)
    tied = ["pbqp.dfs_bab_wdeg_edac_rii", "pbqp.dfs_bab_wdeg_edac_rii_root", "pbqp.dfs_bab_wdeg_edac"]
    assert sorted(tied, key=features) == [
        "pbqp.dfs_bab_wdeg_edac",
        "pbqp.dfs_bab_wdeg_edac_rii_root",
        "pbqp.dfs_bab_wdeg_edac_rii",
    ]


def test_a_tie_goes_to_dfs_without_restarts_under_the_same_ordering():
    tied = ["pbqp.hbfs_wdeg_edac", "pbqp.dfs_bab_wdeg_edac_luby", "pbqp.dfs_bab_wdeg_edac"]
    assert min(tied, key=features) == "pbqp.dfs_bab_wdeg_edac"


def test_parallel_ids_get_their_keys_per_thread_count():
    for threads in (1, 2, 4, 8):
        assert features(f"pbqp.phbfs_wdeg_edac@{threads}") == (3, 0, 0, 1, 3, 0, 0, 0, 0)
        assert features(f"pbqp.dhbfs_wdeg_edac@{threads}") == (3, 0, 0, 1, 4, 0, 0, 0, 0)
    # A portfolio has its workers' features: the third worker restarts and the fifth runs RII.
    assert features("pbqp.portfolio@1") == (3, 0, 0, 1, 2, 0, 0, 0, 0)
    assert features("pbqp.portfolio@2") == (3, 0, 0, 1, 2, 0, 0, 0, 0)
    assert features("pbqp.portfolio@4") == (3, 0, 0, 1, 2, 1, 0, 0, 0)
    assert features("pbqp.portfolio@8") == (3, 0, 2, 1, 2, 1, 0, 0, 0)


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
    derived = tomllib.loads(
        derive_manifest(
            manifest.read_text(), "pbqp.phbfs_wdeg_edac@4", configuration("pbqp.phbfs_wdeg_edac@4"), manifest
        )
    )
    assert derived["solver"] == "pbqp.phbfs_wdeg_edac"
    assert {str(entry.get("options")) for entry in derived["instance"]} == {"{'threads': 4}"}
    sequential = tomllib.loads(
        derive_manifest(manifest.read_text(), "pbqp.hbfs_wdeg_edac", configuration("pbqp.hbfs_wdeg_edac"), manifest)
    )
    assert all("options" not in entry for entry in sequential["instance"])


def test_primal_ids_get_their_keys():
    assert features("pbqp.dfs_bab_wdeg_edac_ls") == (3, 0, 0, 1, 0, 0, 1, 0, 0)
    # The primal portfolio's only exact worker is the default, so it has no restart feature.
    assert features("pbqp.portfolio_primal@4") == (3, 0, 0, 1, 2, 0, 2, 0, 0)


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
