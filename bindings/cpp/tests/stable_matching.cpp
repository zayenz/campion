#include <campion/stable_matching/ModelError.hpp>
#include <campion/stable_matching/Objective.hpp>
#include <campion/stable_matching/OptimalMatching.hpp>
#include <campion/stable_matching/ReadError.hpp>
#include <campion/stable_matching/Roommates.hpp>
#include <campion/stable_matching/RoommatesBuilder.hpp>
#include <campion/stable_matching/RoommatesOutcome.hpp>
#include <campion/stable_matching/RoommatesStatus.hpp>
#include <campion/stable_matching/SolveError.hpp>
#include <campion/stable_matching/TwoSided.hpp>
#include <campion/stable_matching/TwoSidedBuilder.hpp>
#include <campion/stable_matching/TwoSidedMatching.hpp>
#include <campion/stable_matching/free_functions.hpp>

#include "check.hpp"

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <memory>
#include <string>
#include <vector>

namespace {

namespace stable_matching = campion::stable_matching;
using stable_matching::ModelError;
using stable_matching::Objective;
using stable_matching::ReadError;
using stable_matching::RoommatesStatus;
using stable_matching::SolveError;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

/// Returns the bytes of a fixture of `crates/campion-stable-matching/tests/fixtures`.
std::vector<uint8_t> fixture_bytes(const std::string &name) {
    std::ifstream file(CAMPION_STABLE_MATCHING_FIXTURES "/" + name + ".stable", std::ios::binary);
    expect(file.is_open());
    return {std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
}

std::unique_ptr<stable_matching::TwoSided> read_two_sided(const std::string &name) {
    return value_of(stable_matching::TwoSided::read(fixture_bytes(name)));
}

std::unique_ptr<stable_matching::Roommates> read_roommates(const std::string &name) {
    return value_of(stable_matching::Roommates::read(fixture_bytes(name)));
}

// The command-line tests in crates/campion-cli/tests/stable_matching.rs assert the same
// matchings and costs for these fixtures, counting agents from 1 and unmatched as 0.

void gale_shapley_solves_the_cli_fixture() {
    const auto hospitals = read_two_sided("hospitals");

    const auto matching = value_of(stable_matching::gale_shapley(*hospitals));

    expect(hospitals->proposer_count() == 3 && hospitals->receiver_count() == 2);
    expect(holds<int64_t>(matching->receivers(), {0, 0, 1}));
}

void irving_solves_the_cli_fixture() {
    const auto roommates = read_roommates("roommates");

    const auto outcome = value_of(stable_matching::irving(*roommates));

    expect(outcome->status() == RoommatesStatus::Stable);
    expect(holds<int64_t>(outcome->roommates(), {3, 2, 1, 0}));
}

void irving_proves_that_the_cli_fixture_has_no_stable_matching() {
    const auto roommates = read_roommates("unstable-roommates");

    const auto outcome = value_of(stable_matching::irving(*roommates));

    expect(outcome->status() == RoommatesStatus::Infeasible);
    expect(holds<uint32_t>(outcome->party_agents(), {0, 1, 2}));
    expect(holds<size_t>(outcome->party_offsets(), {0, 3}));
}

void optimal_solves_the_cli_fixture() {
    const auto marriage = read_two_sided("marriage");

    const auto egalitarian = value_of(stable_matching::optimal(*marriage, Objective::Egalitarian));
    const auto lightest = value_of(stable_matching::optimal(*marriage, Objective::Weight));

    expect(holds<int64_t>(egalitarian->receivers(), {0, 3, 2, 1}));
    expect(egalitarian->cost() == 15);
    expect(holds<int64_t>(lightest->receivers(), {0, 3, 1, 2}));
    expect(lightest->cost() == 8);
}

void lists_build_the_instance_of_a_file() {
    // The hospitals fixture: hospital 0 has two places, and resident 2 accepts only
    // hospital 1.
    auto builder = stable_matching::TwoSidedBuilder::create();
    expect(builder->add_proposer(std::array<uint32_t, 2>{0, 1}) == 0);
    builder->add_proposer(std::array<uint32_t, 2>{1, 0});
    builder->add_proposer(std::array<uint32_t, 1>{1});
    builder->add_receiver(std::array<uint32_t, 2>{1, 0}, 2);
    expect(builder->add_receiver(std::array<uint32_t, 3>{0, 2, 1}, 1) == 1);

    const auto hospitals = value_of(builder->build());

    expect(holds<int64_t>(value_of(stable_matching::gale_shapley(*hospitals))->receivers(), {0, 0, 1}));
    expect(stable_matching::optimal(*hospitals, Objective::Egalitarian).err() == SolveError::CapacityAboveOne);
}

void weighted_lists_build_the_instance_of_a_file() {
    // The roommates fixture, whose agent 3 accepts only agent 0.
    auto builder = stable_matching::RoommatesBuilder::create();
    builder->add_weighted_agent(std::array<uint32_t, 3>{1, 3, 2}, std::array<int64_t, 3>{5, 2, -1});
    builder->add_weighted_agent(std::array<uint32_t, 2>{2, 0}, std::array<int64_t, 2>{7, 5});
    builder->add_weighted_agent(std::array<uint32_t, 2>{0, 1}, std::array<int64_t, 2>{-1, 7});
    builder->add_weighted_agent(std::array<uint32_t, 1>{0}, std::array<int64_t, 1>{2});

    const auto roommates = value_of(builder->build());

    expect(roommates->agent_count() == 4);
    expect(holds<int64_t>(value_of(stable_matching::irving(*roommates))->roommates(), {3, 2, 1, 0}));
}

void builders_report_what_rust_refuses() {
    auto marriage = stable_matching::TwoSidedBuilder::create();
    marriage->add_proposer(std::array<uint32_t, 1>{0});
    const std::vector<uint32_t> nobody;
    marriage->add_receiver(nobody, 1);
    expect(marriage->build().err() == ModelError::Asymmetric);
    // The failed build left the builder empty, so the next build has no agents.
    expect(value_of(marriage->build())->proposer_count() == 0);

    auto roommates = stable_matching::RoommatesBuilder::create();
    roommates->add_weighted_agent(std::array<uint32_t, 1>{1}, std::array<int64_t, 1>{4});
    roommates->add_agent(std::array<uint32_t, 1>{0});
    expect(roommates->build().err() == ModelError::WeightCount);
}

void read_refuses_the_other_kind_of_file() {
    expect(stable_matching::TwoSided::read(fixture_bytes("roommates")).err() == ReadError::OtherKind);
    expect(stable_matching::Roommates::read(fixture_bytes("marriage")).err() == ReadError::OtherKind);
    const std::string not_a_file = "marriage two\n";
    const std::vector<uint8_t> bytes(not_a_file.begin(), not_a_file.end());
    expect(stable_matching::TwoSided::read(bytes).err() == ReadError::Layout);
}

} // namespace

int main() try {
    gale_shapley_solves_the_cli_fixture();
    irving_solves_the_cli_fixture();
    irving_proves_that_the_cli_fixture_has_no_stable_matching();
    optimal_solves_the_cli_fixture();
    lists_build_the_instance_of_a_file();
    weighted_lists_build_the_instance_of_a_file();
    builders_report_what_rust_refuses();
    read_refuses_the_other_kind_of_file();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
