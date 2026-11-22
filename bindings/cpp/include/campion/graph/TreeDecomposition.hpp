#ifndef CAMPION_graph_TreeDecomposition_HPP
#define CAMPION_graph_TreeDecomposition_HPP

#include "TreeDecomposition.d.hpp"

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

    campion::diplomat::capi::DiplomatU32View campion_graph_TreeDecomposition_order(const campion::graph::capi::TreeDecomposition* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_TreeDecomposition_bag_nodes(const campion::graph::capi::TreeDecomposition* self);

    campion::diplomat::capi::DiplomatUsizeView campion_graph_TreeDecomposition_bag_offsets(const campion::graph::capi::TreeDecomposition* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_TreeDecomposition_edge_sources(const campion::graph::capi::TreeDecomposition* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_TreeDecomposition_edge_targets(const campion::graph::capi::TreeDecomposition* self);

    uint32_t campion_graph_TreeDecomposition_width(const campion::graph::capi::TreeDecomposition* self);

    void campion_graph_TreeDecomposition_destroy(TreeDecomposition* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::TreeDecomposition::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::TreeDecomposition::bag_nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_bag_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::graph::TreeDecomposition::bag_offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_bag_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::TreeDecomposition::edge_sources() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_edge_sources(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::TreeDecomposition::edge_targets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_edge_targets(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::TreeDecomposition::width() const {
    auto result = campion::graph::capi::campion_graph_TreeDecomposition_width(this->AsFFI());
    return result;
}

inline const campion::graph::capi::TreeDecomposition* campion::graph::TreeDecomposition::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::TreeDecomposition*>(this);
}

inline campion::graph::capi::TreeDecomposition* campion::graph::TreeDecomposition::AsFFI() {
    return reinterpret_cast<campion::graph::capi::TreeDecomposition*>(this);
}

inline const campion::graph::TreeDecomposition* campion::graph::TreeDecomposition::FromFFI(const campion::graph::capi::TreeDecomposition* ptr) {
    return reinterpret_cast<const campion::graph::TreeDecomposition*>(ptr);
}

inline campion::graph::TreeDecomposition* campion::graph::TreeDecomposition::FromFFI(campion::graph::capi::TreeDecomposition* ptr) {
    return reinterpret_cast<campion::graph::TreeDecomposition*>(ptr);
}

inline void campion::graph::TreeDecomposition::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_TreeDecomposition_destroy(reinterpret_cast<campion::graph::capi::TreeDecomposition*>(ptr));
}


#endif // CAMPION_graph_TreeDecomposition_HPP
