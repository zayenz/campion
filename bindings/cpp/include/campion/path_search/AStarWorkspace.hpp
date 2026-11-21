#ifndef CAMPION_path_search_AStarWorkspace_HPP
#define CAMPION_path_search_AStarWorkspace_HPP

#include "AStarWorkspace.d.hpp"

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
#include "QueryStatus.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::path_search::capi::AStarWorkspace* campion_path_search_AStarWorkspace_create(void);

    typedef struct campion_path_search_AStarWorkspace_query_directed_result {union {campion::path_search::capi::QueryStatus ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_AStarWorkspace_query_directed_result;
    campion_path_search_AStarWorkspace_query_directed_result campion_path_search_AStarWorkspace_query_directed(campion::path_search::capi::AStarWorkspace* self, const campion::graph::capi::Digraph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source, uint32_t target, campion::diplomat::capi::DiplomatI64View heuristic);

    typedef struct campion_path_search_AStarWorkspace_query_undirected_result {union {campion::path_search::capi::QueryStatus ok; campion::path_search::capi::PathError err;}; bool is_ok;} campion_path_search_AStarWorkspace_query_undirected_result;
    campion_path_search_AStarWorkspace_query_undirected_result campion_path_search_AStarWorkspace_query_undirected(campion::path_search::capi::AStarWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatI64View weights, uint32_t source, uint32_t target, campion::diplomat::capi::DiplomatI64View heuristic);

    int64_t campion_path_search_AStarWorkspace_distance(const campion::path_search::capi::AStarWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_AStarWorkspace_path(const campion::path_search::capi::AStarWorkspace* self);

    void campion_path_search_AStarWorkspace_destroy(AStarWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::path_search::AStarWorkspace> campion::path_search::AStarWorkspace::create() {
    auto result = campion::path_search::capi::campion_path_search_AStarWorkspace_create();
    return std::unique_ptr<campion::path_search::AStarWorkspace>(campion::path_search::AStarWorkspace::FromFFI(result));
}

inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> campion::path_search::AStarWorkspace::query(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, campion::diplomat::span<const int64_t> heuristic) {
    auto result = campion::path_search::capi::campion_path_search_AStarWorkspace_query_directed(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()},
        source,
        target,
        {heuristic.data(), heuristic.size()});
    return result.is_ok ? campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Ok<campion::path_search::QueryStatus>(campion::path_search::QueryStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> campion::path_search::AStarWorkspace::query(const campion::graph::Graph& graph, campion::diplomat::span<const int64_t> weights, uint32_t source, uint32_t target, campion::diplomat::span<const int64_t> heuristic) {
    auto result = campion::path_search::capi::campion_path_search_AStarWorkspace_query_undirected(this->AsFFI(),
        graph.AsFFI(),
        {weights.data(), weights.size()},
        source,
        target,
        {heuristic.data(), heuristic.size()});
    return result.is_ok ? campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Ok<campion::path_search::QueryStatus>(campion::path_search::QueryStatus::FromFFI(result.ok))) : campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError>(campion::diplomat::Err<campion::path_search::PathError>(campion::path_search::PathError::FromFFI(result.err)));
}

inline int64_t campion::path_search::AStarWorkspace::distance() const {
    auto result = campion::path_search::capi::campion_path_search_AStarWorkspace_distance(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::AStarWorkspace::path() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_AStarWorkspace_path(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::AStarWorkspace* campion::path_search::AStarWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::AStarWorkspace*>(this);
}

inline campion::path_search::capi::AStarWorkspace* campion::path_search::AStarWorkspace::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::AStarWorkspace*>(this);
}

inline const campion::path_search::AStarWorkspace* campion::path_search::AStarWorkspace::FromFFI(const campion::path_search::capi::AStarWorkspace* ptr) {
    return reinterpret_cast<const campion::path_search::AStarWorkspace*>(ptr);
}

inline campion::path_search::AStarWorkspace* campion::path_search::AStarWorkspace::FromFFI(campion::path_search::capi::AStarWorkspace* ptr) {
    return reinterpret_cast<campion::path_search::AStarWorkspace*>(ptr);
}

inline void campion::path_search::AStarWorkspace::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_AStarWorkspace_destroy(reinterpret_cast<campion::path_search::capi::AStarWorkspace*>(ptr));
}


#endif // CAMPION_path_search_AStarWorkspace_HPP
