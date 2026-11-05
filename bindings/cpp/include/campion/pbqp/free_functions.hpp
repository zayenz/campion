#ifndef CAMPION_pbqp_free_functions_HPP
#define CAMPION_pbqp_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Config.hpp"
#include "Float64Graph.hpp"
#include "Float64Result.hpp"
#include "Int64Graph.hpp"
#include "Int64Result.hpp"
#include "SolveError.hpp"


namespace campion::pbqp {
namespace capi {
    extern "C" {

    typedef struct campion_pbqp_solve_float64_result {union {campion::pbqp::capi::Float64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_float64_result;
    campion_pbqp_solve_float64_result campion_pbqp_solve_float64(const campion::pbqp::capi::Float64Graph* graph, campion::pbqp::capi::Config config, campion::diplomat::capi::OptionF64 time_limit);

    typedef struct campion_pbqp_solve_int64_result {union {campion::pbqp::capi::Int64Result* ok; campion::pbqp::capi::SolveError err;}; bool is_ok;} campion_pbqp_solve_int64_result;
    campion_pbqp_solve_int64_result campion_pbqp_solve_int64(const campion::pbqp::capi::Int64Graph* graph, campion::pbqp::capi::Config config, campion::diplomat::capi::OptionF64 time_limit);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::pbqp {

inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError> solve(const campion::pbqp::Float64Graph& graph, campion::pbqp::Config config, std::optional<double> time_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_float64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Float64Result>>(std::unique_ptr<campion::pbqp::Float64Result>(campion::pbqp::Float64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Float64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError> solve(const campion::pbqp::Int64Graph& graph, campion::pbqp::Config config, std::optional<double> time_limit) {
    auto result = campion::pbqp::capi::campion_pbqp_solve_int64(graph.AsFFI(),
        config.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::pbqp::Int64Result>>(std::unique_ptr<campion::pbqp::Int64Result>(campion::pbqp::Int64Result::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::pbqp::Int64Result>, campion::pbqp::SolveError>(campion::diplomat::Err<campion::pbqp::SolveError>(campion::pbqp::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_pbqp_free_functions_HPP
