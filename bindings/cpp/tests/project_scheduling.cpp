#include <campion/project_scheduling/BuildError.hpp>
#include <campion/project_scheduling/CpmAnalysis.hpp>
#include <campion/project_scheduling/CriticalPath.hpp>
#include <campion/project_scheduling/MultipassSchedule.hpp>
#include <campion/project_scheduling/Profile.hpp>
#include <campion/project_scheduling/ProfileError.hpp>
#include <campion/project_scheduling/Project.hpp>
#include <campion/project_scheduling/ProjectBuilder.hpp>
#include <campion/project_scheduling/ReadError.hpp>
#include <campion/project_scheduling/Rule.hpp>
#include <campion/project_scheduling/Scheme.hpp>
#include <campion/project_scheduling/SgsSchedule.hpp>
#include <campion/project_scheduling/SolveError.hpp>
#include <campion/project_scheduling/StnOutcome.hpp>
#include <campion/project_scheduling/StnStatus.hpp>
#include <campion/project_scheduling/free_functions.hpp>

#include "check.hpp"

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <limits>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace {

namespace project_scheduling = campion::project_scheduling;
using project_scheduling::BuildError;
using project_scheduling::ProfileError;
using project_scheduling::ReadError;
using project_scheduling::Rule;
using project_scheduling::Scheme;
using project_scheduling::SolveError;
using project_scheduling::StnStatus;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

/// Returns the bytes of a fixture of `crates/campion-project-scheduling/tests/fixtures`.
std::vector<uint8_t> fixture_bytes(const std::string &name) {
    std::ifstream file(CAMPION_PROJECT_SCHEDULING_FIXTURES "/" + name, std::ios::binary);
    expect(file.is_open());
    return {std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
}

std::unique_ptr<project_scheduling::Project> read_fixture(const std::string &name) {
    return value_of(project_scheduling::Project::read(fixture_bytes(name)));
}

/// Builds the project of textbook.project.
std::unique_ptr<project_scheduling::Project> textbook() {
    auto builder = project_scheduling::ProjectBuilder::create();
    const std::array<int64_t, 6> durations{3, 2, 4, 3, 2, 1};
    for (const int64_t duration : durations) {
        value_of(builder->add_activity(duration));
    }
    const std::array<std::array<size_t, 2>, 6> precedences{{{0, 2}, {0, 3}, {1, 3}, {2, 4}, {3, 4}, {3, 5}}};
    for (const auto [first, second] : precedences) {
        value_of(builder->add_precedence(first, second, durations[first]));
    }
    return value_of(builder->build());
}

/// Builds the project of rcpsp.project.
std::unique_ptr<project_scheduling::Project> rcpsp() {
    auto builder = project_scheduling::ProjectBuilder::create();
    const size_t resource = value_of(builder->add_resource(2));
    const std::array<std::array<int64_t, 2>, 4> activities{{{3, 2}, {2, 1}, {2, 1}, {1, 2}}};
    for (const auto [duration, demand] : activities) {
        const size_t activity = value_of(builder->add_activity(duration));
        value_of(builder->set_demand(activity, resource, demand));
    }
    value_of(builder->add_precedence(0, 3, 3));
    value_of(builder->add_precedence(1, 2, 2));
    return value_of(builder->build());
}

// The command-line tests in crates/campion-cli/tests/project.rs assert the same costs,
// starts and bounds for these fixtures.

void cpm_analyses_the_cli_fixture() {
    const auto analysis = value_of(project_scheduling::cpm(*read_fixture("textbook.project")));

    expect(analysis->duration() == 9);
    expect(holds<int64_t>(analysis->earliest_starts(), {0, 0, 3, 3, 7, 6}));
    expect(holds<int64_t>(analysis->latest_starts(), {0, 2, 3, 4, 7, 8}));
    expect(holds<int64_t>(analysis->slacks(), {0, 2, 0, 1, 0, 2}));
    const auto *critical_path = analysis->critical_path();
    expect(critical_path != nullptr);
    if (critical_path != nullptr) {
        expect(critical_path->first() == 0);
        expect(holds<size_t>(critical_path->precedences(), {0, 3}));
    }
}

void cpm_refuses_a_cyclic_network() {
    expect(project_scheduling::cpm(*read_fixture("cyclic.project")).err() == SolveError::Cyclic);
    expect(project_scheduling::cpm(*read_fixture("late-deadline.project")).err() == SolveError::DeadlineBelowDuration);
}

void stn_finds_the_earliest_starts_of_the_cli_fixture() {
    const auto outcome = value_of(project_scheduling::stn(*read_fixture("cyclic.project"), false));

    expect(outcome->status() == StnStatus::Consistent);
    expect(outcome->start_sum() == 2);
    expect(holds<int64_t>(outcome->earliest_starts(), {0, 2}));
    expect(outcome->minimal_network().empty());
}

void stn_finds_the_minimal_network_of_an_rcpsp_max_file() {
    const auto project = value_of(project_scheduling::Project::read_rcpsp_max(fixture_bytes("small.sch")));

    const auto outcome = value_of(project_scheduling::stn(*project, true));

    expect(outcome->status() == StnStatus::Consistent);
    expect(outcome->start_sum() == 19);
    expect(holds<int64_t>(outcome->earliest_starts(), {0, 0, 4, 6, 9}));
    const int64_t none = -std::numeric_limits<int64_t>::max();
    // clang-format off
    expect(holds<int64_t>(outcome->minimal_network(), {
        0,    0,    4,    6,    9,
        none, 0,    4,    6,    9,
        none, -6,   0,    2,    5,
        none, none, none, 0,    3,
        none, none, none, none, 0,
    }));
    // clang-format on
}

void stn_returns_a_positive_cycle_of_lags() {
    const auto outcome = value_of(project_scheduling::stn(*read_fixture("inconsistent.project"), false));

    expect(outcome->status() == StnStatus::Inconsistent);
    expect(holds<size_t>(outcome->cycle(), {1, 0}));
}

void the_schemes_schedule_the_cli_fixture_under_lft() {
    const auto project = read_fixture("rcpsp.project");

    const auto serial = value_of(project_scheduling::serial_sgs(*project, Rule::Lft));
    const auto parallel = value_of(project_scheduling::parallel_sgs(*project, Rule::Lft));

    for (const auto *schedule : {serial.get(), parallel.get()}) {
        expect(holds<int64_t>(schedule->starts(), {2, 0, 5, 7}));
        expect(schedule->makespan() == 8 && schedule->lower_bound() == 6);
    }
}

void multipass_schedules_a_psplib_file() {
    const auto project = value_of(project_scheduling::Project::read_psplib(fixture_bytes("small.sm")));

    const auto best = value_of(project_scheduling::multipass(*project));

    expect(holds<int64_t>(best->starts(), {0, 2, 0, 6, 2, 9}));
    expect(best->makespan() == 9 && best->lower_bound() == 7);
    expect(best->scheme() == Scheme::Serial && best->rule() == Rule::Lft);
}

void forward_backward_schedules_the_cli_fixture() {
    const auto schedule = value_of(project_scheduling::forward_backward(*read_fixture("rcpsp.project")));

    expect(schedule->makespan() == 8 && schedule->lower_bound() == 6);
}

void the_heuristics_refuse_a_maximum_lag() {
    const auto project = read_fixture("maximum-lag.project");

    expect(project_scheduling::serial_sgs(*project, Rule::Lft).err() == SolveError::NotClassical);
    expect(project_scheduling::multipass(*project).err() == SolveError::NotClassical);
}

void a_built_project_equals_its_file() {
    const auto built = textbook();

    expect(built->equals(*read_fixture("textbook.project")));
    expect(rcpsp()->equals(*read_fixture("rcpsp.project")));
    expect(!built->equals(*rcpsp()));
    expect(built->activity_count() == 6 && built->precedence_count() == 6 && built->resource_count() == 0);
    expect(built->deadline() == std::nullopt);
}

void a_maximum_lag_is_a_reversed_precedence() {
    auto builder = project_scheduling::ProjectBuilder::create();
    const size_t first = value_of(builder->add_activity(1));
    const size_t second = value_of(builder->add_activity(1));
    value_of(builder->add_precedence(first, second, 2));
    expect(value_of(builder->add_maximum_lag(first, second, 4)) == 1);

    expect(value_of(builder->build())->equals(*read_fixture("cyclic.project")));
}

void the_builder_reports_what_rust_refuses() {
    auto builder = project_scheduling::ProjectBuilder::create();
    const size_t resource = value_of(builder->add_resource(1));
    const size_t activity = value_of(builder->add_activity(2));

    expect(builder->set_demand(activity, resource, 2).err() == BuildError::DemandAboveCapacity);
    expect(builder->add_precedence(activity, activity, 0).err() == BuildError::SelfPrecedence);
    expect(builder->add_precedence(activity, 5, 0).err() == BuildError::UnknownActivity);
    expect(builder->set_deadline(-1).err() == BuildError::NegativeDeadline);
    expect(value_of(builder->build())->activity_count() == 1);
    // The build left the builder empty, so the next build has no activities.
    expect(value_of(builder->build())->activity_count() == 0);
}

void read_reports_a_file_it_refuses() {
    const std::string not_a_project = "project two\n";
    const std::vector<uint8_t> bytes(not_a_project.begin(), not_a_project.end());
    expect(project_scheduling::Project::read(bytes).err() == ReadError::Layout);
}

void a_profile_finds_where_an_activity_fits() {
    auto profile = value_of(project_scheduling::Profile::create(2));
    value_of(profile->add(0, 4, 1));
    value_of(profile->add(2, 3, 1));

    expect(profile->capacity() == 2 && profile->load_at(3) == 2);
    expect(value_of(profile->earliest_fit(0, 2, 1)) == 0);
    expect(value_of(profile->earliest_fit(1, 2, 1)) == 4);
    expect(value_of(profile->earliest_fit(0, 1, 3)) == std::nullopt);
    expect(value_of(profile->fits(4, 2, 1)) && !value_of(profile->fits(1, 2, 1)));

    value_of(profile->reset(1));
    expect(profile->capacity() == 1 && profile->load_at(3) == 0);
}

void a_profile_refuses_what_could_overflow() {
    auto profile = value_of(project_scheduling::Profile::create(1));
    const int64_t max = std::numeric_limits<int64_t>::max();

    expect(profile->add(0, -1, 1).err() == ProfileError::NegativeDuration);
    expect(profile->add(0, 1, -1).err() == ProfileError::NegativeDemand);
    expect(profile->add(max - 1, 2, 1).err() == ProfileError::TimeRange);
    expect(profile->add(std::numeric_limits<int64_t>::min(), 1, 1).err() == ProfileError::TimeRange);
    value_of(profile->add(0, 1, max));
    expect(profile->fits(0, 1, 1).err() == ProfileError::DemandRange);
    expect(project_scheduling::Profile::create(-1).err() == ProfileError::NegativeCapacity);
    expect(profile->reset(-1).err() == ProfileError::NegativeCapacity);
}

} // namespace

int main() try {
    cpm_analyses_the_cli_fixture();
    cpm_refuses_a_cyclic_network();
    stn_finds_the_earliest_starts_of_the_cli_fixture();
    stn_finds_the_minimal_network_of_an_rcpsp_max_file();
    stn_returns_a_positive_cycle_of_lags();
    the_schemes_schedule_the_cli_fixture_under_lft();
    multipass_schedules_a_psplib_file();
    forward_backward_schedules_the_cli_fixture();
    the_heuristics_refuse_a_maximum_lag();
    a_built_project_equals_its_file();
    a_maximum_lag_is_a_reversed_precedence();
    the_builder_reports_what_rust_refuses();
    read_reports_a_file_it_refuses();
    a_profile_finds_where_an_activity_fits();
    a_profile_refuses_what_could_overflow();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
