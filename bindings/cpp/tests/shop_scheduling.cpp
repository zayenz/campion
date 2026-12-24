#include <campion/shop_scheduling/BuildError.hpp>
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/InstanceBuilder.hpp>
#include <campion/shop_scheduling/ReadError.hpp>
#include <campion/shop_scheduling/Rule.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/SearchSchedule.hpp>
#include <campion/shop_scheduling/Shop.hpp>
#include <campion/shop_scheduling/SolveError.hpp>
#include <campion/shop_scheduling/Statistics.hpp>
#include <campion/shop_scheduling/Status.hpp>
#include <campion/shop_scheduling/free_functions.hpp>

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
#include <string>
#include <vector>

namespace {

namespace shop_scheduling = campion::shop_scheduling;
using shop_scheduling::BuildError;
using shop_scheduling::ReadError;
using shop_scheduling::Rule;
using shop_scheduling::Shop;
using shop_scheduling::SolveError;
using shop_scheduling::Status;

template <typename T> bool holds(campion::diplomat::span<const T> actual, const std::vector<T> &expected) {
    return std::vector<T>(actual.begin(), actual.end()) == expected;
}

/// Returns the bytes of a fixture of `crates/campion-shop-scheduling/tests/fixtures`.
std::vector<uint8_t> fixture_bytes(const std::string &name) {
    std::ifstream file(CAMPION_SHOP_SCHEDULING_FIXTURES "/" + name, std::ios::binary);
    expect(file.is_open());
    return {std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>()};
}

std::unique_ptr<shop_scheduling::Instance> read_fixture(const std::string &name) {
    return value_of(shop_scheduling::Instance::read(fixture_bytes(name)));
}

// The command-line tests in crates/campion-cli/tests/shop.rs assert the same makespans,
// machine orders, statuses, lower bounds and node counts for these fixtures.

void johnson_solves_the_cli_fixture() {
    const auto schedule = value_of(shop_scheduling::johnson(*read_fixture("two-machines.shop")));

    expect(schedule->makespan() == 12);
    expect(holds<size_t>(schedule->machine_orders(), {4, 0, 2, 5, 1, 3}));
    expect(holds<size_t>(schedule->machine_offsets(), {0, 3, 6}));
    expect(holds<int64_t>(schedule->starts(), {1, 4, 4, 10, 0, 1}));
}

void neh_solves_the_cli_fixture_above_its_lower_bound() {
    const auto instance = read_fixture("three-machines.shop");
    const auto schedule = value_of(shop_scheduling::neh(*instance));

    expect(schedule->makespan() == 15);
    expect(holds<size_t>(schedule->machine_orders(), {3, 6, 0, 4, 7, 1, 5, 8, 2}));
    expect(holds<size_t>(schedule->machine_offsets(), {0, 3, 6, 9}));
    expect(holds<int64_t>(schedule->starts(), {5, 8, 13, 0, 1, 6, 1, 6, 10}));
    expect(shop_scheduling::makespan_lower_bound(*instance).ok() == 10);
}

void giffler_thompson_solves_the_cli_fixture_under_each_rule() {
    const auto instance = read_fixture("three-routes.shop");
    const auto schedule = value_of(shop_scheduling::giffler_thompson(*instance, Rule::Mwkr));

    expect(schedule->makespan() == 8);
    expect(holds<size_t>(schedule->machine_orders(), {0, 4, 8, 3, 1, 7, 6, 2, 5}));
    expect(holds<size_t>(schedule->machine_offsets(), {0, 3, 6, 9}));
    expect(shop_scheduling::makespan_lower_bound(*instance).ok() == 7);
    expect(value_of(shop_scheduling::giffler_thompson(*instance, Rule::Spt))->makespan() == 9);
}

void tabu_search_solves_the_cli_fixture_above_its_lower_bound() {
    const auto instance = read_fixture("three-routes.shop");
    const auto found = value_of(shop_scheduling::tabu_search(*instance, {}, {}));

    expect(found->status() == Status::Feasible);
    expect(found->schedule().makespan() == 8);
    expect(holds<size_t>(found->schedule().machine_orders(), {0, 4, 8, 3, 1, 7, 6, 2, 5}));
    expect(found->lower_bound() == 7);

    const auto capped = value_of(shop_scheduling::tabu_search(*instance, {}, 5));
    expect(capped->status() == Status::Feasible);
    expect(capped->schedule().makespan() == 8);
    expect(capped->lower_bound() == 7);
    expect(capped->statistics().nodes == 5);
}

void shifting_bottleneck_proves_the_cli_fixtures_optimal() {
    const auto instance = read_fixture("reoptimised.shop");
    const auto reoptimised = value_of(shop_scheduling::shifting_bottleneck(*instance, {}, {}));

    expect(reoptimised->status() == Status::Optimal);
    expect(reoptimised->schedule().makespan() == 15);
    expect(holds<size_t>(reoptimised->schedule().machine_orders(), {0, 4, 7, 5, 2, 8, 3, 6, 1}));
    expect(reoptimised->lower_bound() == 15);

    const auto routes = value_of(shop_scheduling::shifting_bottleneck(*read_fixture("three-routes.shop"), {}, {}));
    expect(routes->status() == Status::Optimal);
    expect(routes->schedule().makespan() == 8);
    expect(holds<size_t>(routes->schedule().machine_orders(), {0, 4, 8, 3, 1, 7, 6, 2, 5}));

    const auto capped = value_of(shop_scheduling::shifting_bottleneck(*instance, {}, 0));
    expect(capped->status() == Status::Feasible);
    expect(capped->schedule().makespan() == 16);
    expect(capped->lower_bound() == 12);
    expect(capped->statistics().nodes == 0);
}

void a_search_reports_a_bad_time_limit_and_stops_at_zero() {
    const auto instance = read_fixture("three-routes.shop");
    for (const double time_limit : {-1.0, std::numeric_limits<double>::quiet_NaN()}) {
        expect(shop_scheduling::tabu_search(*instance, time_limit, {}).err() == SolveError::InvalidTimeLimit);
        expect(shop_scheduling::shifting_bottleneck(*instance, time_limit, {}).err() == SolveError::InvalidTimeLimit);
    }

    // Giffler and Thompson's schedule is the result of a search that may not start.
    const auto tabu = value_of(shop_scheduling::tabu_search(*instance, 0.0, 0));
    expect(tabu->schedule().makespan() == 8 && tabu->statistics().nodes == 0);
    const auto bottleneck = value_of(shop_scheduling::shifting_bottleneck(*instance, 0.0, {}));
    expect(bottleneck->schedule().makespan() == 8 && bottleneck->statistics().nodes == 0);
}

void a_solver_refuses_an_instance_outside_its_class() {
    const auto job_shop = read_fixture("three-routes.shop");
    expect(shop_scheduling::johnson(*job_shop).err() == SolveError::WrongShop);
    expect(shop_scheduling::neh(*job_shop).err() == SolveError::WrongShop);
    expect(shop_scheduling::johnson(*read_fixture("three-machines.shop")).err() == SolveError::WrongMachineCount);

    auto builder = shop_scheduling::InstanceBuilder::create(Shop::Open, 2);
    const std::array<size_t, 2> machines{0, 1};
    const std::array<int64_t, 2> times{3, 4};
    expect(value_of(builder->add_job(machines, times)) == 0);
    const auto open_shop = value_of(builder->build());
    expect(shop_scheduling::giffler_thompson(*open_shop, Rule::Mwkr).err() == SolveError::WrongShop);
    expect(shop_scheduling::tabu_search(*open_shop, {}, {}).err() == SolveError::WrongShop);
    expect(shop_scheduling::shifting_bottleneck(*open_shop, {}, {}).err() == SolveError::WrongShop);
}

void shifting_bottleneck_refuses_times_beyond_its_range() {
    auto builder = shop_scheduling::InstanceBuilder::create(Shop::Job, 1);
    const std::array<size_t, 1> machine{0};
    const std::array<int64_t, 1> time{(std::numeric_limits<int64_t>::max() / 12) + 1};
    expect(value_of(builder->add_job(machine, time)) == 0);
    const auto instance = value_of(builder->build());

    expect(shop_scheduling::shifting_bottleneck(*instance, {}, {}).err() == SolveError::TimeRange);
    expect(value_of(shop_scheduling::tabu_search(*instance, {}, {}))->schedule().makespan() == time[0]);
}

void a_built_instance_equals_its_file() {
    auto builder = shop_scheduling::InstanceBuilder::create(Shop::Flow, 2);
    const std::array<size_t, 2> machines{0, 1};
    const std::array<std::array<int64_t, 2>, 3> jobs{{{3, 6}, {5, 2}, {1, 2}}};
    for (size_t job = 0; job < jobs.size(); ++job) {
        expect(value_of(builder->add_job(machines, jobs[job])) == job);
    }
    const auto instance = value_of(builder->build());

    expect(instance->equals(*read_fixture("two-machines.shop")));
    expect(instance->shop() == Shop::Flow);
    expect(instance->machine_count() == 2);
    expect(instance->job_count() == 3);
    expect(instance->operation_count() == 6);
}

void the_builder_reports_what_rust_refuses() {
    auto builder = shop_scheduling::InstanceBuilder::create(Shop::Flow, 2);
    const std::array<size_t, 2> machines{0, 1};
    const std::array<size_t, 2> reversed{1, 0};
    const std::array<int64_t, 1> one_time{3};
    const std::array<int64_t, 2> times{3, 4};
    const std::array<int64_t, 2> negative_times{3, -1};

    expect(builder->add_job(machines, one_time).err() == BuildError::LengthMismatch);
    expect(builder->add_job(reversed, times).err() == BuildError::NotFlowRoute);
    expect(builder->add_job(machines, negative_times).err() == BuildError::NegativeProcessingTime);
    expect(shop_scheduling::InstanceBuilder::create(Shop::Job, 0)->build().err() == BuildError::NoMachines);
}

void a_reader_reports_a_file_it_refuses() {
    const std::string text = "not a shop file\n";
    const std::vector<uint8_t> garbage(text.begin(), text.end());
    expect(shop_scheduling::Instance::read(garbage).err() == ReadError::Layout);
    expect(shop_scheduling::Instance::read_taillard(fixture_bytes("two-flow-shops.taillard")).err() ==
           ReadError::SeveralInstances);

    const auto job_shop = value_of(shop_scheduling::Instance::read_taillard(fixture_bytes("job-shop.taillard")));
    expect(job_shop->shop() == Shop::Job);
    expect(job_shop->operation_count() == 9);
}

} // namespace

int main() try {
    johnson_solves_the_cli_fixture();
    neh_solves_the_cli_fixture_above_its_lower_bound();
    giffler_thompson_solves_the_cli_fixture_under_each_rule();
    tabu_search_solves_the_cli_fixture_above_its_lower_bound();
    shifting_bottleneck_proves_the_cli_fixtures_optimal();
    a_search_reports_a_bad_time_limit_and_stops_at_zero();
    a_solver_refuses_an_instance_outside_its_class();
    shifting_bottleneck_refuses_times_beyond_its_range();
    a_built_instance_equals_its_file();
    the_builder_reports_what_rust_refuses();
    a_reader_reports_a_file_it_refuses();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
