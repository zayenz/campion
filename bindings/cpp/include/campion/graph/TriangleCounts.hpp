#ifndef CAMPION_graph_TriangleCounts_HPP
#define CAMPION_graph_TriangleCounts_HPP

#include "TriangleCounts.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatU64View campion_graph_TriangleCounts_per_node(const campion::graph::capi::TriangleCounts* self);

    uint64_t campion_graph_TriangleCounts_total(const campion::graph::capi::TriangleCounts* self);

    void campion_graph_TriangleCounts_destroy(TriangleCounts* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint64_t> campion::graph::TriangleCounts::per_node() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TriangleCounts_per_node(this->AsFFI());
    return campion::diplomat::span<const uint64_t>(result.data, result.len);
}

inline uint64_t campion::graph::TriangleCounts::total() const {
    auto result = campion::graph::capi::campion_graph_TriangleCounts_total(this->AsFFI());
    return result;
}

inline const campion::graph::capi::TriangleCounts* campion::graph::TriangleCounts::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::TriangleCounts*>(this);
}

inline campion::graph::capi::TriangleCounts* campion::graph::TriangleCounts::AsFFI() {
    return reinterpret_cast<campion::graph::capi::TriangleCounts*>(this);
}

inline const campion::graph::TriangleCounts* campion::graph::TriangleCounts::FromFFI(const campion::graph::capi::TriangleCounts* ptr) {
    return reinterpret_cast<const campion::graph::TriangleCounts*>(ptr);
}

inline campion::graph::TriangleCounts* campion::graph::TriangleCounts::FromFFI(campion::graph::capi::TriangleCounts* ptr) {
    return reinterpret_cast<campion::graph::TriangleCounts*>(ptr);
}

inline void campion::graph::TriangleCounts::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_TriangleCounts_destroy(reinterpret_cast<campion::graph::capi::TriangleCounts*>(ptr));
}


#endif // CAMPION_graph_TriangleCounts_HPP
