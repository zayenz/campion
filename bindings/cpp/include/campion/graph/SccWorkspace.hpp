#ifndef CAMPION_graph_SccWorkspace_HPP
#define CAMPION_graph_SccWorkspace_HPP

#include "SccWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Digraph.hpp"
#include "SccError.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::SccWorkspace* campion_graph_SccWorkspace_create(void);

    typedef struct campion_graph_SccWorkspace_solve_result {union { campion::graph::capi::SccError err;}; bool is_ok;} campion_graph_SccWorkspace_solve_result;
    campion_graph_SccWorkspace_solve_result campion_graph_SccWorkspace_solve(campion::graph::capi::SccWorkspace* self, const campion::graph::capi::Digraph* graph);

    uint32_t campion_graph_SccWorkspace_count(const campion::graph::capi::SccWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_SccWorkspace_labels(const campion::graph::capi::SccWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_SccWorkspace_grouped_nodes(const campion::graph::capi::SccWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_SccWorkspace_cycle(const campion::graph::capi::SccWorkspace* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_SccWorkspace_topological_order(const campion::graph::capi::SccWorkspace* self);

    void campion_graph_SccWorkspace_destroy(SccWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::graph::SccWorkspace> campion::graph::SccWorkspace::create() {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_create();
    return std::unique_ptr<campion::graph::SccWorkspace>(campion::graph::SccWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::graph::SccError> campion::graph::SccWorkspace::solve(const campion::graph::Digraph& graph) {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_solve(this->AsFFI(),
        graph.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::graph::SccError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::graph::SccError>(campion::diplomat::Err<campion::graph::SccError>(campion::graph::SccError::FromFFI(result.err)));
}

inline uint32_t campion::graph::SccWorkspace::count() const {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_count(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::SccWorkspace::labels() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_labels(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::SccWorkspace::grouped_nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_grouped_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::SccWorkspace::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_cycle(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::SccWorkspace::topological_order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_SccWorkspace_topological_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::SccWorkspace* campion::graph::SccWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::SccWorkspace*>(this);
}

inline campion::graph::capi::SccWorkspace* campion::graph::SccWorkspace::AsFFI() {
    return reinterpret_cast<campion::graph::capi::SccWorkspace*>(this);
}

inline const campion::graph::SccWorkspace* campion::graph::SccWorkspace::FromFFI(const campion::graph::capi::SccWorkspace* ptr) {
    return reinterpret_cast<const campion::graph::SccWorkspace*>(ptr);
}

inline campion::graph::SccWorkspace* campion::graph::SccWorkspace::FromFFI(campion::graph::capi::SccWorkspace* ptr) {
    return reinterpret_cast<campion::graph::SccWorkspace*>(ptr);
}

inline void campion::graph::SccWorkspace::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_SccWorkspace_destroy(reinterpret_cast<campion::graph::capi::SccWorkspace*>(ptr));
}


#endif // CAMPION_graph_SccWorkspace_HPP
