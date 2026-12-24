#include <campion/shop_scheduling/BuildError.hpp>
#include <campion/shop_scheduling/Instance.hpp>
#include <campion/shop_scheduling/InstanceBuilder.hpp>
#include <campion/shop_scheduling/ReadError.hpp>
#include <campion/shop_scheduling/Schedule.hpp>
#include <campion/shop_scheduling/Shop.hpp>
#include <campion/shop_scheduling/SolveError.hpp>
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
#include <memory>
#include <string>
#include <vector>

namespace {

namespace shop_scheduling = campion::shop_scheduling;
using shop_scheduling::BuildError;
using shop_scheduling::ReadError;
using shop_scheduling::Shop;
using shop_scheduling::SolveError;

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
// machine orders and lower bound for these fixtures.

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

void a_solver_refuses_an_instance_outside_its_class() {
    const auto job_shop = read_fixture("three-routes.shop");
    expect(shop_scheduling::johnson(*job_shop).err() == SolveError::WrongShop);
    expect(shop_scheduling::neh(*job_shop).err() == SolveError::WrongShop);
    expect(shop_scheduling::johnson(*read_fixture("three-machines.shop")).err() == SolveError::WrongMachineCount);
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
    a_solver_refuses_an_instance_outside_its_class();
    a_built_instance_equals_its_file();
    the_builder_reports_what_rust_refuses();
    a_reader_reports_a_file_it_refuses();

    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
