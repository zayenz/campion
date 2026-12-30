#ifndef CAMPION_graph_EdgeColouring_HPP
#define CAMPION_graph_EdgeColouring_HPP

#include "EdgeColouring.d.hpp"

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

    campion::diplomat::capi::DiplomatI64View campion_graph_EdgeColouring_colours(const campion::graph::capi::EdgeColouring* self);

    uint32_t campion_graph_EdgeColouring_colour_count(const campion::graph::capi::EdgeColouring* self);

    uint32_t campion_graph_EdgeColouring_maximum_degree(const campion::graph::capi::EdgeColouring* self);

    void campion_graph_EdgeColouring_destroy(EdgeColouring* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::graph::EdgeColouring::colours() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_EdgeColouring_colours(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline uint32_t campion::graph::EdgeColouring::colour_count() const {
    auto result = campion::graph::capi::campion_graph_EdgeColouring_colour_count(this->AsFFI());
    return result;
}

inline uint32_t campion::graph::EdgeColouring::maximum_degree() const {
    auto result = campion::graph::capi::campion_graph_EdgeColouring_maximum_degree(this->AsFFI());
    return result;
}

inline const campion::graph::capi::EdgeColouring* campion::graph::EdgeColouring::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::EdgeColouring*>(this);
}

inline campion::graph::capi::EdgeColouring* campion::graph::EdgeColouring::AsFFI() {
    return reinterpret_cast<campion::graph::capi::EdgeColouring*>(this);
}

inline const campion::graph::EdgeColouring* campion::graph::EdgeColouring::FromFFI(const campion::graph::capi::EdgeColouring* ptr) {
    return reinterpret_cast<const campion::graph::EdgeColouring*>(ptr);
}

inline campion::graph::EdgeColouring* campion::graph::EdgeColouring::FromFFI(campion::graph::capi::EdgeColouring* ptr) {
    return reinterpret_cast<campion::graph::EdgeColouring*>(ptr);
}

inline void campion::graph::EdgeColouring::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_EdgeColouring_destroy(reinterpret_cast<campion::graph::capi::EdgeColouring*>(ptr));
}


#endif // CAMPION_graph_EdgeColouring_HPP
