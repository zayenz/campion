#ifndef CAMPION_graph_MaximalCliques_HPP
#define CAMPION_graph_MaximalCliques_HPP

#include "MaximalCliques.d.hpp"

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

    size_t campion_graph_MaximalCliques_count(const campion::graph::capi::MaximalCliques* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_MaximalCliques_nodes(const campion::graph::capi::MaximalCliques* self);

    campion::diplomat::capi::DiplomatUsizeView campion_graph_MaximalCliques_offsets(const campion::graph::capi::MaximalCliques* self);

    void campion_graph_MaximalCliques_destroy(MaximalCliques* self);

    } // extern "C"
} // namespace capi
} // namespace

inline size_t campion::graph::MaximalCliques::count() const {
    auto result = campion::graph::capi::campion_graph_MaximalCliques_count(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::MaximalCliques::nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_MaximalCliques_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::graph::MaximalCliques::offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_MaximalCliques_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::graph::capi::MaximalCliques* campion::graph::MaximalCliques::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::MaximalCliques*>(this);
}

inline campion::graph::capi::MaximalCliques* campion::graph::MaximalCliques::AsFFI() {
    return reinterpret_cast<campion::graph::capi::MaximalCliques*>(this);
}

inline const campion::graph::MaximalCliques* campion::graph::MaximalCliques::FromFFI(const campion::graph::capi::MaximalCliques* ptr) {
    return reinterpret_cast<const campion::graph::MaximalCliques*>(ptr);
}

inline campion::graph::MaximalCliques* campion::graph::MaximalCliques::FromFFI(campion::graph::capi::MaximalCliques* ptr) {
    return reinterpret_cast<campion::graph::MaximalCliques*>(ptr);
}

inline void campion::graph::MaximalCliques::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_MaximalCliques_destroy(reinterpret_cast<campion::graph::capi::MaximalCliques*>(ptr));
}


#endif // CAMPION_graph_MaximalCliques_HPP
