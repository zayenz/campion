#ifndef CAMPION_graph_CoreDecomposition_HPP
#define CAMPION_graph_CoreDecomposition_HPP

#include "CoreDecomposition.d.hpp"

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

    campion::diplomat::capi::DiplomatU32View campion_graph_CoreDecomposition_core_numbers(const campion::graph::capi::CoreDecomposition* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_CoreDecomposition_order(const campion::graph::capi::CoreDecomposition* self);

    uint32_t campion_graph_CoreDecomposition_degeneracy(const campion::graph::capi::CoreDecomposition* self);

    void campion_graph_CoreDecomposition_destroy(CoreDecomposition* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::CoreDecomposition::core_numbers() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_CoreDecomposition_core_numbers(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::CoreDecomposition::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_CoreDecomposition_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::CoreDecomposition::degeneracy() const {
    auto result = campion::graph::capi::campion_graph_CoreDecomposition_degeneracy(this->AsFFI());
    return result;
}

inline const campion::graph::capi::CoreDecomposition* campion::graph::CoreDecomposition::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::CoreDecomposition*>(this);
}

inline campion::graph::capi::CoreDecomposition* campion::graph::CoreDecomposition::AsFFI() {
    return reinterpret_cast<campion::graph::capi::CoreDecomposition*>(this);
}

inline const campion::graph::CoreDecomposition* campion::graph::CoreDecomposition::FromFFI(const campion::graph::capi::CoreDecomposition* ptr) {
    return reinterpret_cast<const campion::graph::CoreDecomposition*>(ptr);
}

inline campion::graph::CoreDecomposition* campion::graph::CoreDecomposition::FromFFI(campion::graph::capi::CoreDecomposition* ptr) {
    return reinterpret_cast<campion::graph::CoreDecomposition*>(ptr);
}

inline void campion::graph::CoreDecomposition::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_CoreDecomposition_destroy(reinterpret_cast<campion::graph::capi::CoreDecomposition*>(ptr));
}


#endif // CAMPION_graph_CoreDecomposition_HPP
