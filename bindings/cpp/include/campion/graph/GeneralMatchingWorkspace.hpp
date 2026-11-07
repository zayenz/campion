#ifndef CAMPION_graph_GeneralMatchingWorkspace_HPP
#define CAMPION_graph_GeneralMatchingWorkspace_HPP

#include "GeneralMatchingWorkspace.d.hpp"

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
#include "MatchingError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::GeneralMatchingWorkspace* campion_graph_GeneralMatchingWorkspace_create(void);

    typedef struct campion_graph_GeneralMatchingWorkspace_maximum_matching_result {union { campion::graph::capi::MatchingError err;}; bool is_ok;} campion_graph_GeneralMatchingWorkspace_maximum_matching_result;
    campion_graph_GeneralMatchingWorkspace_maximum_matching_result campion_graph_GeneralMatchingWorkspace_maximum_matching(campion::graph::capi::GeneralMatchingWorkspace* self, const campion::graph::capi::Graph* graph);

    campion::diplomat::capi::DiplomatI64View campion_graph_GeneralMatchingWorkspace_mates(const campion::graph::capi::GeneralMatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_GeneralMatchingWorkspace_edges(const campion::graph::capi::GeneralMatchingWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_GeneralMatchingWorkspace_barrier(const campion::graph::capi::GeneralMatchingWorkspace* self);

    uint64_t campion_graph_GeneralMatchingWorkspace_searches(const campion::graph::capi::GeneralMatchingWorkspace* self);

    uint64_t campion_graph_GeneralMatchingWorkspace_blossoms(const campion::graph::capi::GeneralMatchingWorkspace* self);

    void campion_graph_GeneralMatchingWorkspace_destroy(GeneralMatchingWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::GeneralMatchingWorkspace> campion::graph::GeneralMatchingWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_create();
    return std::unique_ptr<campion::graph::GeneralMatchingWorkspace>(campion::graph::GeneralMatchingWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::graph::MatchingError> campion::graph::GeneralMatchingWorkspace::maximum_matching(const campion::graph::Graph& graph) {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_maximum_matching(this->AsFFI(),
        graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::MatchingError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::MatchingError>(campion::diplomat::Err<campion::graph::MatchingError>(campion::graph::MatchingError::FromFFI(result.err)));
}

inline campion::diplomat::span<const int64_t> campion::graph::GeneralMatchingWorkspace::mates() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_mates(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::GeneralMatchingWorkspace::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::GeneralMatchingWorkspace::barrier() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_barrier(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint64_t campion::graph::GeneralMatchingWorkspace::searches() const {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_searches(this->AsFFI());
    return result;
}

inline uint64_t campion::graph::GeneralMatchingWorkspace::blossoms() const {
    auto result = campion::graph::capi::campion_graph_GeneralMatchingWorkspace_blossoms(this->AsFFI());
    return result;
}

inline const campion::graph::capi::GeneralMatchingWorkspace* campion::graph::GeneralMatchingWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::GeneralMatchingWorkspace*>(this);
}

inline campion::graph::capi::GeneralMatchingWorkspace* campion::graph::GeneralMatchingWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::GeneralMatchingWorkspace*>(this);
}

inline const campion::graph::GeneralMatchingWorkspace* campion::graph::GeneralMatchingWorkspace::FromFFI(const campion::graph::capi::GeneralMatchingWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::GeneralMatchingWorkspace*>(ptr);
}

inline campion::graph::GeneralMatchingWorkspace* campion::graph::GeneralMatchingWorkspace::FromFFI(campion::graph::capi::GeneralMatchingWorkspace* ptr) {
    return reinterpret_cast<campion::graph::GeneralMatchingWorkspace*>(ptr);
}

inline void campion::graph::GeneralMatchingWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_GeneralMatchingWorkspace_destroy(reinterpret_cast<campion::graph::capi::GeneralMatchingWorkspace*>(ptr));
}


#endif // CAMPION_graph_GeneralMatchingWorkspace_HPP
