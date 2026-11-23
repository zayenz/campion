#ifndef CAMPION_graph_DominatorTree_HPP
#define CAMPION_graph_DominatorTree_HPP

#include "DominatorTree.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_graph_DominatorTree_immediate_dominators(const campion::graph::capi::DominatorTree* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_DominatorTree_low_high_order(const campion::graph::capi::DominatorTree* self);

    uint64_t campion_graph_DominatorTree_depth_sum(const campion::graph::capi::DominatorTree* self);

    void campion_graph_DominatorTree_destroy(DominatorTree* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::graph::DominatorTree::immediate_dominators() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_DominatorTree_immediate_dominators(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::DominatorTree::low_high_order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_DominatorTree_low_high_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint64_t campion::graph::DominatorTree::depth_sum() const {
    auto result = campion::graph::capi::campion_graph_DominatorTree_depth_sum(this->AsFFI());
    return result;
}

inline const campion::graph::capi::DominatorTree* campion::graph::DominatorTree::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::DominatorTree*>(this);
}

inline campion::graph::capi::DominatorTree* campion::graph::DominatorTree::AsFFI() {
    return reinterpret_cast<campion::graph::capi::DominatorTree*>(this);
}

inline const campion::graph::DominatorTree* campion::graph::DominatorTree::FromFFI(const campion::graph::capi::DominatorTree* ptr) {
    return reinterpret_cast<const campion::graph::DominatorTree*>(ptr);
}

inline campion::graph::DominatorTree* campion::graph::DominatorTree::FromFFI(campion::graph::capi::DominatorTree* ptr) {
    return reinterpret_cast<campion::graph::DominatorTree*>(ptr);
}

inline void campion::graph::DominatorTree::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_DominatorTree_destroy(reinterpret_cast<campion::graph::capi::DominatorTree*>(ptr));
}


#endif // CAMPION_graph_DominatorTree_HPP
