#include <campion/machine_scheduling/ActivitySelection.hpp>
#include <campion/machine_scheduling/Approximation.hpp>
#include <campion/machine_scheduling/BuildError.hpp>
#include <campion/machine_scheduling/CarlierSchedule.hpp>
#include <campion/machine_scheduling/CarlierWorkspace.hpp>
#include <campion/machine_scheduling/Instance.hpp>
#include <campion/machine_scheduling/InstanceBuilder.hpp>
#include <campion/machine_scheduling/IntervalError.hpp>
#include <campion/machine_scheduling/IntervalInstance.hpp>
#include <campion/machine_scheduling/IntervalInstanceBuilder.hpp>
#include <campion/machine_scheduling/IntervalPartition.hpp>
#include <campion/machine_scheduling/JpsWorkspace.hpp>
#include <campion/machine_scheduling/Objective.hpp>
#include <campion/machine_scheduling/ParallelSchedule.hpp>
#include <campion/machine_scheduling/PreemptiveSchedule.hpp>
#include <campion/machine_scheduling/ReadError.hpp>
#include <campion/machine_scheduling/Schedule.hpp>
#include <campion/machine_scheduling/Sequence.hpp>
#include <campion/machine_scheduling/SolveError.hpp>
#include <campion/machine_scheduling/Statistics.hpp>
#include <campion/machine_scheduling/Status.hpp>
#include <campion/machine_scheduling/WeightedSelection.hpp>
#include <campion/machine_scheduling/free_functions.hpp>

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

namespace machine_scheduling = campion::machine_scheduling;
using machine_scheduling::BuildError;
using machine_scheduling::IntervalError;
using machine_scheduling::Objective;
using machine_scheduling::ReadError;
using machine_scheduling::SolveError;
using machine_scheduling::Status;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

/// Whether `schedule` has exactly the pieces whose jobs, machines, starts and ends the
/// vectors give, in that order.
bool has_pieces(const machine_scheduling::Schedule &schedule, const std::vector<size_t> &jobs,
                const std::vector<size_t> &machines, const std::vector<int64_t> &starts,
                const std::vector<int64_t> &ends) {
    return holds(schedule.jobs(), jobs) && holds(schedule.machines(), machines) && holds(schedule.starts(), starts) &&
           holds(schedule.ends(), ends);
}

/// Returns the bytes of a fixture of `crates/campion-machine-scheduling/tests/fixtures`.
std::vector<uint8_t> fixture_bytes(const std::string &name) {
    std::ifstream file(CAMPION_MACHINE_SCHEDULING_FIXTURES "/" + name, std::ios::binary);
    expect(file.is_open());
    return {std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
}

std::unique_ptr<machine_scheduling::Instance> read_fixture(const std::string &name) {
    return value_of(machine_scheduling::Instance::read(fixture_bytes(name)));
}

std::unique_ptr<machine_scheduling::IntervalInstance> read_intervals(const std::string &name) {
    return value_of(machine_scheduling::IntervalInstance::read(fixture_bytes(name)));
}

// The command-line tests in crates/campion-cli/tests/machine.rs assert the same values,
// starts, bounds, witnesses and node counts for these fixtures.

void the_sequencing_rules_solve_the_cli_fixtures() {
    const auto smith = value_of(machine_scheduling::smith(*read_fixture("weighted-completion.machine")));
    expect(smith->value() == 59);
    expect(holds<int64_t>(smith->schedule().starts(), {1, 5, 0, 7}));
    expect(holds<size_t>(smith->order(), {2, 0, 1, 3}));

    const auto edd = value_of(machine_scheduling::edd(*read_fixture("lateness.machine")));
    expect(edd->value() == 1);
    expect(holds<int64_t>(edd->schedule().starts(), {2, 0, 5}));

    const auto moore_hodgson = value_of(machine_scheduling::moore_hodgson(*read_fixture("late-jobs.machine")));
    expect(moore_hodgson->value() == 1);
    expect(holds<int64_t>(moore_hodgson->schedule().starts(), {0, 7, 2, 3}));

    const auto lawler_moore = value_of(machine_scheduling::lawler_moore(*read_fixture("weighted-late-jobs.machine")));
    expect(lawler_moore->value() == 1);
    expect(holds<int64_t>(lawler_moore->schedule().starts(), {8, 0, 3, 4}));

    const auto lawler = value_of(machine_scheduling::lawler(*read_fixture("max-cost.machine")));
    expect(lawler->value() == 3);
    expect(holds<int64_t>(lawler->schedule().starts(), {4, 0, 3}));
}

void a_rule_refuses_an_instance_outside_its_class() {
    expect(machine_scheduling::edd(*read_fixture("tardiness.machine")).err() == SolveError::WrongObjective);
    expect(machine_scheduling::jps(*read_fixture("lateness.machine")).err() == SolveError::NonPreemptive);
}

void mcnaughton_wraps_the_cli_fixture_around_two_machines() {
    const auto found = value_of(machine_scheduling::mcnaughton(*read_fixture("identical-preemptive.machine")));

    expect(found->value() == 4);
    expect(has_pieces(found->schedule(), {0, 1, 1, 2}, {0, 1, 0, 1}, {0, 0, 3, 1}, {3, 1, 4, 4}));
}

void the_heuristics_report_a_lower_bound() {
    const auto instance = read_fixture("identical-makespan.machine");
    const auto list = value_of(machine_scheduling::list_scheduling(*instance));
    const auto lpt = value_of(machine_scheduling::lpt(*instance));

    for (const auto *approximation : {list.get(), lpt.get()}) {
        expect(approximation->value() == 7 && approximation->lower_bound() == 6);
    }
    expect(holds<int64_t>(list->schedule().starts(), {0, 0, 2, 2, 5}));
    expect(holds<size_t>(list->schedule().machines(), {0, 1, 0, 1, 0}));
}

void spt_and_assignment_minimise_the_total_completion() {
    const auto spt = value_of(machine_scheduling::spt(*read_fixture("identical-completion.machine")));
    expect(spt->value() == 7);
    expect(has_pieces(spt->schedule(), {0, 1, 2}, {0, 0, 1}, {1, 0, 0}, {4, 1, 2}));

    const auto assignment = value_of(machine_scheduling::assignment(*read_fixture("unrelated-completion.machine")));
    expect(assignment->value() == 6);
    expect(has_pieces(assignment->schedule(), {0, 1, 2}, {0, 1, 1}, {0, 0, 1}, {1, 1, 4}));
}

void jps_returns_its_pieces_and_witness() {
    const auto found = value_of(machine_scheduling::jps(*read_fixture("preemptive-lateness.machine")));

    expect(found->value() == 1);
    expect(has_pieces(found->schedule(), {0, 1, 0, 2, 0}, {0, 0, 0, 0, 0}, {0, 1, 3, 6, 8}, {1, 3, 6, 8, 9}));
    expect(holds<size_t>(found->witness(), {2}));
}

void one_jps_workspace_solves_several_instances() {
    auto workspace = machine_scheduling::JpsWorkspace::create();
    expect(workspace->max_lateness() == std::nullopt && workspace->schedule().jobs().empty());

    // The jobs of preemptive-lateness.machine.
    const std::array<int64_t, 3> release_dates{0, 1, 6};
    const std::array<int64_t, 3> processing_times{5, 2, 2};
    const std::array<int64_t, 3> due_dates{9, 3, 7};
    value_of(workspace->solve(release_dates, processing_times, due_dates));
    expect(workspace->max_lateness() == 1);
    expect(holds<int64_t>(workspace->completions(), {9, 3, 8}));
    expect(has_pieces(workspace->schedule(), {0, 1, 0, 2, 0}, {0, 0, 0, 0, 0}, {0, 1, 3, 6, 8}, {1, 3, 6, 8, 9}));
    expect(holds<size_t>(workspace->witness(), {2}));

    // Two jobs due at 2 need 4 from time 0, so together they are 2 late.
    const std::array<int64_t, 2> no_release{0, 0};
    const std::array<int64_t, 2> lengths{3, 1};
    const std::array<int64_t, 2> due{2, 2};
    value_of(workspace->solve(no_release, lengths, due));
    expect(workspace->max_lateness() == 2);
    expect(has_pieces(workspace->schedule(), {0, 1}, {0, 0}, {0, 3}, {3, 4}));
    expect(holds<size_t>(workspace->witness(), {0, 1}));

    expect(workspace->solve(no_release, processing_times, due).err() == SolveError::LengthMismatch);
    expect(workspace->max_lateness() == std::nullopt && workspace->witness().empty());
}

void carlier_proves_the_cli_fixture_optimal() {
    const auto found = value_of(machine_scheduling::carlier(*read_fixture("release-lateness.machine"), {}, {}));

    expect(found->status() == Status::Optimal);
    expect(found->value() == 2 && found->lower_bound() == 2);
    expect(holds<int64_t>(found->schedule().starts(), {5, 1, 3}));
}

void a_node_limit_stops_carlier_with_a_lower_bound_below_its_schedule() {
    const auto instance = read_fixture("hard-release-lateness.machine");

    const auto capped = value_of(machine_scheduling::carlier(*instance, {}, 5));
    expect(capped->status() == Status::Feasible);
    expect(capped->value() == 108 && capped->lower_bound() == 106);
    expect(capped->statistics().nodes == 5);

    const auto proven = value_of(machine_scheduling::carlier(*instance, {}, {}));
    expect(proven->status() == Status::Optimal);
    expect(proven->value() == 107 && proven->lower_bound() == 107);
    expect(proven->statistics().nodes == 244);

    expect(machine_scheduling::carlier(*instance, -1.0, {}).err() == SolveError::InvalidTimeLimit);
}

void one_carlier_workspace_solves_several_instances() {
    auto workspace = machine_scheduling::CarlierWorkspace::create();

    // Job 0 is due at 100 and job 1, released at 1, at 0. Schrage's schedule starts job 0
    // at 0, so job 1 completes at 11, but waiting for job 1 completes it at 2.
    const std::array<int64_t, 2> heads{0, 1};
    const std::array<int64_t, 2> processing_times{10, 1};
    const std::array<int64_t, 2> tails{-100, 0};
    value_of(workspace->solve(heads, processing_times, tails, {}, {}));
    expect(workspace->is_optimal());
    expect(holds<size_t>(workspace->sequence(), {1, 0}));
    expect(holds<int64_t>(workspace->starts(), {2, 1}));
    expect(workspace->makespan() == 2 && workspace->lower_bound() == 2);

    const std::array<int64_t, 1> head{3};
    const std::array<int64_t, 1> length{4};
    const std::array<int64_t, 1> tail{1};
    value_of(workspace->solve(head, length, tail, {}, 1));
    expect(workspace->is_optimal() && workspace->statistics().nodes == 1);
    expect(holds<int64_t>(workspace->starts(), {3}));
    expect(workspace->makespan() == 8);

    expect(workspace->solve(heads, length, tails, {}, {}).err() == SolveError::LengthMismatch);
    expect(workspace->makespan() == std::nullopt && workspace->sequence().empty());
}

void activity_selection_returns_its_stabbing_points() {
    const auto selection = value_of(machine_scheduling::activity_selection(*read_intervals("activities.intervals")));

    expect(holds<size_t>(selection->intervals(), {0, 3, 7}));
    expect(holds<int64_t>(selection->points(), {3, 6, 10}));
    expect(machine_scheduling::activity_selection(*read_intervals("weighted.intervals")).err() ==
           SolveError::NonUnitWeight);
}

void weighted_intervals_returns_its_weighted_points() {
    const auto selection = value_of(machine_scheduling::weighted_intervals(*read_intervals("weighted.intervals")));

    expect(selection->value() == 14);
    expect(holds<size_t>(selection->intervals(), {1, 3, 7}));
    expect(holds<int64_t>(selection->point_times(), {3, 4, 6, 10}));
    expect(holds<int64_t>(selection->point_weights(), {2, 2, 7, 3}));
}

void interval_partitioning_returns_a_point_of_maximum_depth() {
    const auto partition = value_of(machine_scheduling::interval_partitioning(*read_intervals("activities.intervals")));

    expect(partition->machine_count() == 4);
    expect(holds<size_t>(partition->machines(), {1, 2, 0, 1, 3, 2, 0, 1}));
    expect(partition->point() == 3);
}

void a_built_instance_equals_its_file() {
    auto builder = machine_scheduling::InstanceBuilder::single(Objective::MaxCost);
    const std::array<int64_t, 3> processing_times{2, 3, 1};
    for (const int64_t processing_time : processing_times) {
        value_of(builder->add_job(processing_time));
    }
    value_of(builder->set_due_date(0, 3));
    value_of(builder->set_due_date(1, 4));
    const std::array<int64_t, 2> times{0, 5};
    const std::array<int64_t, 2> costs{0, 4};
    value_of(builder->set_step_cost(2, times, costs));
    value_of(builder->add_precedence(1, 0));
    const auto built = value_of(builder->build());

    expect(built->equals(*read_fixture("max-cost.machine")));
    expect(built->job_count() == 3 && built->machine_count() == 1 && built->objective() == Objective::MaxCost);

    auto unrelated = machine_scheduling::InstanceBuilder::unrelated(2, Objective::WeightedCompletion);
    const std::array<std::array<int64_t, 2>, 3> durations{{{1, 4}, {2, 1}, {3, 3}}};
    for (const auto &duration : durations) {
        value_of(unrelated->add_unrelated_job(duration));
    }
    expect(value_of(unrelated->build())->equals(*read_fixture("unrelated-completion.machine")));
}

void the_builder_reports_what_rust_refuses() {
    auto builder = machine_scheduling::InstanceBuilder::single(Objective::MaxLateness);
    const size_t job = value_of(builder->add_job(2));

    expect(builder->add_job(-1).err() == BuildError::NegativeProcessingTime);
    expect(builder->set_due_date(5, 0).err() == BuildError::UnknownJob);
    const std::array<int64_t, 1> times{0};
    const std::array<int64_t, 2> costs{0, 1};
    expect(builder->set_step_cost(job, times, costs).err() == BuildError::StepLengthMismatch);
    expect(builder->build().err() == BuildError::MissingDueDate);
    // The build left the builder without jobs, so the next build succeeds.
    expect(value_of(builder->build())->job_count() == 0);

    const std::array<int64_t, 1> slow{0};
    expect(machine_scheduling::InstanceBuilder::uniform(slow, Objective::Makespan)->build().err() ==
           BuildError::SpeedBelowOne);
}

void a_built_interval_instance_equals_its_file() {
    auto builder = machine_scheduling::IntervalInstanceBuilder::create();
    const std::array<int64_t, 8> starts{1, 3, 0, 5, 3, 5, 6, 8};
    const std::array<int64_t, 8> ends{4, 5, 6, 7, 9, 9, 10, 11};
    const std::array<int64_t, 8> weights{2, 4, 4, 7, 2, 1, 6, 3};
    for (size_t interval = 0; interval < starts.size(); ++interval) {
        expect(builder->add_interval(starts.at(interval), ends.at(interval), weights.at(interval)) == interval);
    }
    const auto built = value_of(builder->build());

    expect(built->equals(*read_intervals("weighted.intervals")) && built->interval_count() == 8);

    builder->add_interval(2, 2, 1);
    expect(builder->build().err() == IntervalError::Empty);
}

void read_reports_a_file_it_refuses() {
    const std::string not_an_instance = "machine-scheduling two\n";
    const std::vector<uint8_t> bytes(not_an_instance.begin(), not_an_instance.end());
    expect(machine_scheduling::Instance::read(bytes).err() == ReadError::Layout);
    expect(machine_scheduling::IntervalInstance::read(bytes).err() == ReadError::Layout);
}

} // namespace

int main() try {
    the_sequencing_rules_solve_the_cli_fixtures();
    a_rule_refuses_an_instance_outside_its_class();
    mcnaughton_wraps_the_cli_fixture_around_two_machines();
    the_heuristics_report_a_lower_bound();
    spt_and_assignment_minimise_the_total_completion();
    jps_returns_its_pieces_and_witness();
    one_jps_workspace_solves_several_instances();
    carlier_proves_the_cli_fixture_optimal();
    a_node_limit_stops_carlier_with_a_lower_bound_below_its_schedule();
    one_carlier_workspace_solves_several_instances();
    activity_selection_returns_its_stabbing_points();
    weighted_intervals_returns_its_weighted_points();
    interval_partitioning_returns_a_point_of_maximum_depth();
    a_built_instance_equals_its_file();
    the_builder_reports_what_rust_refuses();
    a_built_interval_instance_equals_its_file();
    read_reports_a_file_it_refuses();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
