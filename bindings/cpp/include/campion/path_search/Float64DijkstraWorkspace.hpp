#ifndef CAMPION_path_search_Float64DijkstraWorkspace_HPP
#define CAMPION_path_search_Float64DijkstraWorkspace_HPP

#include "Float64DijkstraWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "../graph/Digraph.hpp"
#include "../graph/Graph.hpp"
#include "PathError.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::path_search::capi::Float64DijkstraWorkspace* campion_path_search_Float64DijkstraWorkspace_create(void);

    typedef struct campion_path_search_Float64DijkstraWorkspace_shortest_paths_directed_result {union { campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_Float64DijkstraWorkspace_shortest_paths_directed_result;
    campion_path_search_Float64DijkstraWorkspace_shortest_paths_directed_result campion_path_search_Float64DijkstraWorkspace_shortest_paths_directed(campion::path_search::capi::Float64DijkstraWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    typedef struct campion_path_search_Float64DijkstraWorkspace_shortest_paths_undirected_result {union { campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_Float64DijkstraWorkspace_shortest_paths_undirected_result;
    campion_path_search_Float64DijkstraWorkspace_shortest_paths_undirected_result campion_path_search_Float64DijkstraWorkspace_shortest_paths_undirected(campion::path_search::capi::Float64DijkstraWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatF64View weights, uint32_t source);

    campion::diplomat::capi::DiplomatF64View campion_path_search_Float64DijkstraWorkspace_distances(const campion::path_search::capi::Float64DijkstraWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_Float64DijkstraWorkspace_parents(const campion::path_search::capi::Float64DijkstraWorkspace* self);

    void campion_path_search_Float64DijkstraWorkspace_destroy(Float64DijkstraWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::path_search::Float64DijkstraWorkspace> campion::path_search::Float64DijkstraWorkspace::create() {
    auto result = campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_create();
    return std::unique_ptr<campion::path_search::Float64DijkstraWorkspace>(campion::path_search::Float64DijkstraWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::path_search::PathError> campion::path_search::Float64DijkstraWorkspace::shortest_paths(const campion::graph::Digraph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_shortest_paths_directed(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::path_search::PathError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::path_search::PathError> campion::path_search::Float64DijkstraWorkspace::shortest_paths(const campion::graph::Graph& graph, campion::diplomat::span<const double> weights, uint32_t source) {
    auto result = campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_shortest_paths_undirected(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()},
        source);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::path_search::PathError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline campion::diplomat::span<const double> campion::path_search::Float64DijkstraWorkspace::distances() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_distances(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::Float64DijkstraWorkspace::parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_parents(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::path_search::capi::Float64DijkstraWorkspace* campion::path_search::Float64DijkstraWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::Float64DijkstraWorkspace*>(this);
}

inline campion::path_search::capi::Float64DijkstraWorkspace* campion::path_search::Float64DijkstraWorkspace::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::Float64DijkstraWorkspace*>(this);
}

inline const campion::path_search::Float64DijkstraWorkspace* campion::path_search::Float64DijkstraWorkspace::FromFFI(const campion::path_search::capi::Float64DijkstraWorkspace* ptr) {
    return reinterpret_cast<const campion::path_search::Float64DijkstraWorkspace*>(ptr);
}

inline campion::path_search::Float64DijkstraWorkspace* campion::path_search::Float64DijkstraWorkspace::FromFFI(campion::path_search::capi::Float64DijkstraWorkspace* ptr) {
    return reinterpret_cast<campion::path_search::Float64DijkstraWorkspace*>(ptr);
}

inline void campion::path_search::Float64DijkstraWorkspace::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_Float64DijkstraWorkspace_destroy(reinterpret_cast<campion::path_search::capi::Float64DijkstraWorkspace*>(ptr));
}


#endif // CAMPION_path_search_Float64DijkstraWorkspace_HPP
