#ifndef CAMPION_graph_Float64Duals_HPP
#define CAMPION_graph_Float64Duals_HPP

#include "Float64Duals.d.hpp"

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

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64Duals_doubled_nodes(const campion::graph::capi::Float64Duals* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64Duals_blossom_nodes(const campion::graph::capi::Float64Duals* self);

    campion::diplomat::capi::DiplomatUsizeView campion_graph_Float64Duals_blossom_offsets(const campion::graph::capi::Float64Duals* self);

    campion::diplomat::capi::DiplomatF64View campion_graph_Float64Duals_blossom_duals(const campion::graph::capi::Float64Duals* self);

    void campion_graph_Float64Duals_destroy(Float64Duals* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const double> campion::graph::Float64Duals::doubled_nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64Duals_doubled_nodes(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64Duals::blossom_nodes() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64Duals_blossom_nodes(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::graph::Float64Duals::blossom_offsets() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64Duals_blossom_offsets(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const double> campion::graph::Float64Duals::blossom_duals() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64Duals_blossom_duals(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline const campion::graph::capi::Float64Duals* campion::graph::Float64Duals::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64Duals*>(this);
}

inline campion::graph::capi::Float64Duals* campion::graph::Float64Duals::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64Duals*>(this);
}

inline const campion::graph::Float64Duals* campion::graph::Float64Duals::FromFFI(const campion::graph::capi::Float64Duals* ptr) {
    return reinterpret_cast<const campion::graph::Float64Duals*>(ptr);
}

inline campion::graph::Float64Duals* campion::graph::Float64Duals::FromFFI(campion::graph::capi::Float64Duals* ptr) {
    return reinterpret_cast<campion::graph::Float64Duals*>(ptr);
}

inline void campion::graph::Float64Duals::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64Duals_destroy(reinterpret_cast<campion::graph::capi::Float64Duals*>(ptr));
}


#endif // CAMPION_graph_Float64Duals_HPP
