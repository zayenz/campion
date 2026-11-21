"""Tests the tie-break key of benchmarks/pbqp_study.py."""

import pytest
from pbqp_study import CONFIGURATIONS, features

# The keys that the id pattern of pbqp-045, pbqp-110 and pbqp-117 gave: consistency, dead-end
# elimination, RII and ordering. Explicit metadata keeps them and appends strategy and restart.
PATTERN_KEYS = {
    "pbqp.dfs_bab": (0, 0, 0, 0),
    "pbqp.dfs_bab_ratio": (0, 0, 0, 1),
    "pbqp.dfs_bab_max_degree": (0, 0, 0, 1),
    "pbqp.dfs_bab_wdeg": (0, 0, 0, 1),
    "pbqp.dfs_bab_fdac": (1, 0, 0, 0),
    "pbqp.dfs_bab_edac": (3, 0, 0, 0),
    "pbqp.dfs_bab_wdeg_fdac": (1, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac": (3, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_fdac_rii": (1, 0, 1, 1),
    "pbqp.dfs_bab_wdeg_edac_rii": (3, 0, 1, 1),
    "pbqp.dfs_bab_wdeg_fdac_alt": (2, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_alt": (4, 0, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_dee": (3, 1, 0, 1),
    "pbqp.dfs_bab_wdeg_edac_dee_sns": (3, 2, 0, 1),
}


def test_pattern_ids_keep_their_keys():
    assert {solver: features(solver) for solver in PATTERN_KEYS} == {
        solver: key + (0, 0) for solver, key in PATTERN_KEYS.items()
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
    assert features("pbqp.dfs_bab_max_degree_edac") == (3, 0, 0, 1, 0, 0)
    assert features("pbqp.dfs_bab_edac_luby") == (3, 0, 0, 0, 0, 1)
    assert features("pbqp.dfs_bab_max_degree_edac_luby") == (3, 0, 0, 1, 0, 1)
    assert features("pbqp.dfs_bab_wdeg_edac_luby") == (3, 0, 0, 1, 0, 1)
    assert features("pbqp.hbfs_edac") == (3, 0, 0, 0, 1, 0)
    assert features("pbqp.hbfs_max_degree_edac") == (3, 0, 0, 1, 1, 0)
    assert features("pbqp.hbfs_wdeg_edac") == (3, 0, 0, 1, 1, 0)


def test_a_tie_goes_to_dfs_without_restarts_under_the_same_ordering():
    tied = ["pbqp.hbfs_wdeg_edac", "pbqp.dfs_bab_wdeg_edac_luby", "pbqp.dfs_bab_wdeg_edac"]
    assert min(tied, key=features) == "pbqp.dfs_bab_wdeg_edac"


def test_every_configuration_has_a_key():
    for solver in CONFIGURATIONS:
        features(solver)


def test_an_id_without_metadata_is_refused():
    with pytest.raises(SystemExit, match="no entry in CONFIGURATIONS"):
        features("pbqp.dfs_bab_unknown")
