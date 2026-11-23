#ifndef CAMPION_graph_TrussDecomposition_HPP
#define CAMPION_graph_TrussDecomposition_HPP

#include "TrussDecomposition.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_graph_TrussDecomposition_truss_numbers(const campion::graph::capi::TrussDecomposition* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_TrussDecomposition_order(const campion::graph::capi::TrussDecomposition* self);

    uint32_t campion_graph_TrussDecomposition_max_truss(const campion::graph::capi::TrussDecomposition* self);

    void campion_graph_TrussDecomposition_destroy(TrussDecomposition* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::graph::TrussDecomposition::truss_numbers() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TrussDecomposition_truss_numbers(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::TrussDecomposition::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_TrussDecomposition_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline uint32_t campion::graph::TrussDecomposition::max_truss() const {
    auto result = campion::graph::capi::campion_graph_TrussDecomposition_max_truss(this->AsFFI());
    return result;
}

inline const campion::graph::capi::TrussDecomposition* campion::graph::TrussDecomposition::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::TrussDecomposition*>(this);
}

inline campion::graph::capi::TrussDecomposition* campion::graph::TrussDecomposition::AsFFI() {
    return reinterpret_cast<campion::graph::capi::TrussDecomposition*>(this);
}

inline const campion::graph::TrussDecomposition* campion::graph::TrussDecomposition::FromFFI(const campion::graph::capi::TrussDecomposition* ptr) {
    return reinterpret_cast<const campion::graph::TrussDecomposition*>(ptr);
}

inline campion::graph::TrussDecomposition* campion::graph::TrussDecomposition::FromFFI(campion::graph::capi::TrussDecomposition* ptr) {
    return reinterpret_cast<campion::graph::TrussDecomposition*>(ptr);
}

inline void campion::graph::TrussDecomposition::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_TrussDecomposition_destroy(reinterpret_cast<campion::graph::capi::TrussDecomposition*>(ptr));
}


#endif // CAMPION_graph_TrussDecomposition_HPP
