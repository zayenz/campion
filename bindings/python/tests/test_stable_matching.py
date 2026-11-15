from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest
from campion import stable_matching

FIXTURES = Path(__file__).parents[3] / "crates/campion-stable-matching/tests/fixtures"


def read_fixture(name: str) -> stable_matching.TwoSided | stable_matching.Roommates:
    return stable_matching.read(FIXTURES / f"{name}.stable")


# The command-line tests in crates/campion-cli/tests/stable_matching.rs assert the same
# matchings and costs for these fixtures, counting agents from 1 and unmatched as 0.


def test_gale_shapley_solves_the_cli_fixture():
    hospitals = read_fixture("hospitals")
    assert isinstance(hospitals, stable_matching.TwoSided)

    receivers = stable_matching.gale_shapley(hospitals)

    assert receivers.tolist() == [0, 0, 1]
    assert not receivers.flags.writeable


def test_irving_solves_the_cli_fixture():
    roommates = read_fixture("roommates")
    assert isinstance(roommates, stable_matching.Roommates)

    partners = stable_matching.irving(roommates)

    assert not isinstance(partners, stable_matching.StablePartition)
    assert partners.tolist() == [3, 2, 1, 0]


def test_irving_proves_that_the_cli_fixture_has_no_stable_matching():
    roommates = read_fixture("unstable-roommates")
    assert isinstance(roommates, stable_matching.Roommates)

    partition = stable_matching.irving(roommates)

    assert isinstance(partition, stable_matching.StablePartition)
    assert partition.parties == [[0, 1, 2]]


@pytest.mark.parametrize(
    ("objective", "receivers", "cost"),
    [("egalitarian", [0, 3, 2, 1], 15), ("weight", [0, 3, 1, 2], 8)],
)
def test_optimal_solves_the_cli_fixture(objective: stable_matching.Objective, receivers: list[int], cost: int):
    marriage = read_fixture("marriage")
    assert isinstance(marriage, stable_matching.TwoSided)

    found = stable_matching.optimal(marriage, objective)

    assert found.receivers.tolist() == receivers
    assert found.cost == cost


def test_lists_build_the_instance_of_a_file():
    # The hospitals fixture: hospital 0 has two places, and resident 2 accepts only
    # hospital 1.
    hospitals = stable_matching.TwoSided([[0, 1], [1, 0], [1]], [[1, 0], [0, 2, 1]], capacities=[2, 1])

    assert (hospitals.proposer_count, hospitals.receiver_count) == (3, 2)
    assert stable_matching.gale_shapley(hospitals).tolist() == [0, 0, 1]


def test_optimal_takes_weights_from_lists():
    # Each proposer ranks a different receiver first, and each receiver ranks first the
    # proposer that ranks it second, so both matchings are stable.
    marriage = stable_matching.TwoSided([[0, 1], [1, 0]], [[1, 0], [0, 1]], weights=[[4, 1], [3, 1]])

    egalitarian = stable_matching.optimal(marriage)
    lightest = stable_matching.optimal(marriage, "weight")

    assert (egalitarian.receivers.tolist(), egalitarian.cost) == ([0, 1], 6)
    assert (lightest.receivers.tolist(), lightest.cost) == ([1, 0], 2)


def test_roommates_with_weights_and_an_unmatched_agent():
    # Agents 0 and 1 accept each other only, and agent 2 accepts no one.
    roommates = stable_matching.Roommates([[1], [0], []], weights=[[5], [5], []])

    partners = stable_matching.irving(roommates)

    assert roommates.agent_count == 3
    assert not isinstance(partners, stable_matching.StablePartition)
    assert partners.tolist() == [1, 0, -1]


@pytest.mark.parametrize(
    ("build", "message"),
    [
        (lambda: stable_matching.TwoSided([[0]], [[]]), "does not list it back"),
        (lambda: stable_matching.Roommates([[1], []]), "does not list it back"),
        (lambda: stable_matching.Roommates([[0]]), "lists itself"),
        (lambda: stable_matching.TwoSided([[0]], [[0]], capacities=[0]), "capacity zero"),
        (lambda: stable_matching.TwoSided([[0]], [[0]], weights=[[1, 2]]), "weights for a list of 1"),
        (lambda: stable_matching.Roommates([[1], [0]], weights=[[1], [2]]), "different weights"),
        (lambda: stable_matching.TwoSided([[-1]], [[]]), "32 bits"),
        (lambda: stable_matching.TwoSided([[0]], [[0]], weights=[[2**63]]), "64 bits"),
    ],
)
def test_builders_raise_for_what_the_model_refuses(build: Callable[[], Any], message: str):
    with pytest.raises(ValueError, match=message):
        build()


def test_optimal_raises_for_what_it_refuses():
    hospitals = read_fixture("hospitals")
    assert isinstance(hospitals, stable_matching.TwoSided)
    unweighted = stable_matching.TwoSided([[0]], [[0]])

    with pytest.raises(ValueError, match="needs capacity one"):
        stable_matching.optimal(hospitals)
    with pytest.raises(ValueError, match="weights"):
        stable_matching.optimal(unweighted, "weight")
    with pytest.raises(ValueError, match="unknown objective"):
        stable_matching.optimal(unweighted, "fair")  # ty: ignore[invalid-argument-type]


def test_read_reports_the_line_at_fault(tmp_path: Path):
    path = tmp_path / "asymmetric.stable"
    path.write_text("marriage 1 1\nproposer 1 1 0\nreceiver 1 0\n")

    with pytest.raises(ValueError, match="line 2: proposer 0 lists receiver 0"):
        stable_matching.read(path)
