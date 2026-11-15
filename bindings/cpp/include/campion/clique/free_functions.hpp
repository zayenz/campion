#ifndef CAMPION_clique_free_functions_HPP
#define CAMPION_clique_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "Outcome.hpp"
#include "SolveError.hpp"
#include "../diplomat_runtime.hpp"
#include "../graph/Graph.hpp"


namespace campion::clique {
namespace capi {
    extern "C" {

    typedef struct campion_clique_max_clique_result {union {campion::clique::capi::Outcome* ok; campion::clique::capi::SolveError err;}; bool is_ok;} campion_clique_max_clique_result;
    campion_clique_max_clique_result campion_clique_max_clique(const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    typedef struct campion_clique_max_independent_set_result {union {campion::clique::capi::Outcome* ok; campion::clique::capi::SolveError err;}; bool is_ok;} campion_clique_max_independent_set_result;
    campion_clique_max_independent_set_result campion_clique_max_independent_set(const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    typedef struct campion_clique_min_vertex_cover_result {union {campion::clique::capi::Outcome* ok; campion::clique::capi::SolveError err;}; bool is_ok;} campion_clique_min_vertex_cover_result;
    campion_clique_min_vertex_cover_result campion_clique_min_vertex_cover(const campion::graph::capi::Graph* graph, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::clique {

inline campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError> max_clique(const campion::graph::Graph& graph, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::clique::capi::campion_clique_max_clique(graph.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::clique::Outcome>>(std::unique_ptr<campion::clique::Outcome>(campion::clique::Outcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Err<campion::clique::SolveError>(campion::clique::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError> max_independent_set(const campion::graph::Graph& graph, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::clique::capi::campion_clique_max_independent_set(graph.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::clique::Outcome>>(std::unique_ptr<campion::clique::Outcome>(campion::clique::Outcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Err<campion::clique::SolveError>(campion::clique::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError> min_vertex_cover(const campion::graph::Graph& graph, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::clique::capi::campion_clique_min_vertex_cover(graph.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::clique::Outcome>>(std::unique_ptr<campion::clique::Outcome>(campion::clique::Outcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::clique::Outcome>, campion::clique::SolveError>(campion::diplomat::Err<campion::clique::SolveError>(campion::clique::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_clique_free_functions_HPP
