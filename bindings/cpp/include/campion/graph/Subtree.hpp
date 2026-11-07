#ifndef CAMPION_graph_Subtree_HPP
#define CAMPION_graph_Subtree_HPP

#include "Subtree.d.hpp"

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

    campion::diplomat::capi::DiplomatBoolView campion_graph_Subtree_flags(const campion::graph::capi::Subtree* self);

    void campion_graph_Subtree_destroy(Subtree* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const bool> campion::graph::Subtree::flags() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Subtree_flags(this->AsFFI());
    return campion::diplomat::span<const bool>(result.data, result.len);
}

inline const campion::graph::capi::Subtree* campion::graph::Subtree::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Subtree*>(this);
}

inline campion::graph::capi::Subtree* campion::graph::Subtree::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Subtree*>(this);
}

inline const campion::graph::Subtree* campion::graph::Subtree::FromFFI(const campion::graph::capi::Subtree* ptr) {
    return reinterpret_cast<const campion::graph::Subtree*>(ptr);
}

inline campion::graph::Subtree* campion::graph::Subtree::FromFFI(campion::graph::capi::Subtree* ptr) {
    return reinterpret_cast<campion::graph::Subtree*>(ptr);
}

inline void campion::graph::Subtree::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Subtree_destroy(reinterpret_cast<campion::graph::capi::Subtree*>(ptr));
}


#endif // CAMPION_graph_Subtree_HPP
