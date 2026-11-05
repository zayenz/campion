#include <campion/free_functions.hpp>
#include <campion/pbqp/Int64GraphBuilder.hpp>
#include <campion/pbqp/free_functions.hpp>

#include <array>
#include <cstdint>
#include <cstdlib>
#include <exception>
#include <iostream>
#include <utility>

namespace pbqp = campion::pbqp;

namespace {

/// Returns the value of `result`, ending the program if it holds an error.
template <typename T, typename E> T value_of(campion::diplomat::result<T, E> result) {
    auto value = std::move(result).ok();
    if (!value) {
        std::exit(EXIT_FAILURE);
    }
    return std::move(*value);
}

} // namespace

int main() try {
    auto builder = pbqp::Int64GraphBuilder::create();
    const std::array<int64_t, 2> first_costs{150, 25};
    const std::array<int64_t, 2> second_costs{50, 100};
    const std::array<int64_t, 4> matrix{0, 200, 150, 50};
    const auto first = value_of(builder->add_node(first_costs));
    const auto second = value_of(builder->add_node(second_costs));
    value_of(builder->add_edge(first, second, 2, 2, matrix));
    const auto graph = value_of(builder->build());
    const auto result = value_of(pbqp::solve(*graph, pbqp::Config::BruteForce, 60.0));
    const auto cost = result->cost();
    if (result->status() != pbqp::Status::Optimal || !cost) {
        return EXIT_FAILURE;
    }
    std::cout << campion::version() << ' ' << *cost << '\n';
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return EXIT_FAILURE;
}
