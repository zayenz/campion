#ifndef CAMPION_graph_Float64Forest_HPP
#define CAMPION_graph_Float64Forest_HPP

#include "Float64Forest.d.hpp"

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

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64Forest_edges(const campion::graph::capi::Float64Forest* self);

    double campion_graph_Float64Forest_weight(const campion::graph::capi::Float64Forest* self);

    void campion_graph_Float64Forest_destroy(Float64Forest* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::Float64Forest::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64Forest_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline double campion::graph::Float64Forest::weight() const {
    auto result = campion::graph::capi::campion_graph_Float64Forest_weight(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Float64Forest* campion::graph::Float64Forest::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64Forest*>(this);
}

inline campion::graph::capi::Float64Forest* campion::graph::Float64Forest::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64Forest*>(this);
}

inline const campion::graph::Float64Forest* campion::graph::Float64Forest::FromFFI(const campion::graph::capi::Float64Forest* ptr) {
    return reinterpret_cast<const campion::graph::Float64Forest*>(ptr);
}

inline campion::graph::Float64Forest* campion::graph::Float64Forest::FromFFI(campion::graph::capi::Float64Forest* ptr) {
    return reinterpret_cast<campion::graph::Float64Forest*>(ptr);
}

inline void campion::graph::Float64Forest::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64Forest_destroy(reinterpret_cast<campion::graph::capi::Float64Forest*>(ptr));
}


#endif // CAMPION_graph_Float64Forest_HPP
