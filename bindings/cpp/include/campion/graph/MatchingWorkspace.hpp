#ifndef CAMPION_graph_MatchingWorkspace_HPP
#define CAMPION_graph_MatchingWorkspace_HPP

#include "MatchingWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Graph.hpp"
#include "SidesError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::MatchingWorkspace* campion_graph_MatchingWorkspace_create(void);

    typedef struct campion_graph_MatchingWorkspace_maximum_bipartite_matching_result {union { campion::graph::capi::SidesError err;}; bool is_ok;} campion_graph_MatchingWorkspace_maximum_bipartite_matching_result;
    campion_graph_MatchingWorkspace_maximum_bipartite_matching_result campion_graph_MatchingWorkspace_maximum_bipartite_matching(campion::graph::capi::MatchingWorkspace* self, const campion::graph::capi::Graph* graph, campion::diplomat::capi::DiplomatBoolView is_right);

    campion::diplomat::capi::DiplomatI64View campion_graph_MatchingWorkspace_mates(const campion::graph::capi::MatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_MatchingWorkspace_edges(const campion::graph::capi::MatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_MatchingWorkspace_cover(const campion::graph::capi::MatchingWorkspace* self);

    uint32_t campion_graph_MatchingWorkspace_phases(const campion::graph::capi::MatchingWorkspace* self);

    uint64_t campion_graph_MatchingWorkspace_searches(const campion::graph::capi::MatchingWorkspace* self);

    void campion_graph_MatchingWorkspace_destroy(MatchingWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::MatchingWorkspace> campion::graph::MatchingWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_create();
    return std::unique_ptr<campion::graph::MatchingWorkspace>(campion::graph::MatchingWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::graph::SidesError> campion::graph::MatchingWorkspace::maximum_bipartite_matching(const campion::graph::Graph& graph, campion::diplomat::span<const bool> is_right) {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_maximum_bipartite_matching(this->AsFFI(),
        graph.AsFFI(),
        {is_right.data(), is_right.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::SidesError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::SidesError>(campion::diplomat::Err<campion::graph::SidesError>(campion::graph::SidesError::FromFFI(result.err)));
}

inline campion::diplomat::span<const int64_t> campion::graph::MatchingWorkspace::mates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_mates(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::MatchingWorkspace::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::MatchingWorkspace::cover() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_cover(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::MatchingWorkspace::phases() const {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_phases(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::MatchingWorkspace::searches() const {
    auto result = campion::graph::capi::campion_graph_MatchingWorkspace_searches(this->AsFFI());
    return result;
}

inline const campion::graph::capi::MatchingWorkspace* campion::graph::MatchingWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::MatchingWorkspace*>(this);
}

inline campion::graph::capi::MatchingWorkspace* campion::graph::MatchingWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::MatchingWorkspace*>(this);
}

inline const campion::graph::MatchingWorkspace* campion::graph::MatchingWorkspace::FromFFI(const campion::graph::capi::MatchingWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::MatchingWorkspace*>(ptr);
}

inline campion::graph::MatchingWorkspace* campion::graph::MatchingWorkspace::FromFFI(campion::graph::capi::MatchingWorkspace* ptr) {
    return reinterpret_cast<campion::graph::MatchingWorkspace*>(ptr);
}

inline void campion::graph::MatchingWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_MatchingWorkspace_destroy(reinterpret_cast<campion::graph::capi::MatchingWorkspace*>(ptr));
}


#endif // CAMPION_graph_MatchingWorkspace_HPP
