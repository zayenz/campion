#ifndef CAMPION_graph_Int64Forest_HPP
#define CAMPION_graph_Int64Forest_HPP

#include "Int64Forest.d.hpp"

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

    campion::diplomat::capi::DiplomatU32View campion_graph_Int64Forest_edges(const campion::graph::capi::Int64Forest* self);

    int64_t campion_graph_Int64Forest_weight(const campion::graph::capi::Int64Forest* self);

    void campion_graph_Int64Forest_destroy(Int64Forest* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const uint32_t> campion::graph::Int64Forest::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Int64Forest_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline int64_t campion::graph::Int64Forest::weight() const {
    auto result = campion::graph::capi::campion_graph_Int64Forest_weight(this->AsFFI());
    return result;
}

inline const campion::graph::capi::Int64Forest* campion::graph::Int64Forest::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Int64Forest*>(this);
}

inline campion::graph::capi::Int64Forest* campion::graph::Int64Forest::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Int64Forest*>(this);
}

inline const campion::graph::Int64Forest* campion::graph::Int64Forest::FromFFI(const campion::graph::capi::Int64Forest* ptr) {
    return reinterpret_cast<const campion::graph::Int64Forest*>(ptr);
}

inline campion::graph::Int64Forest* campion::graph::Int64Forest::FromFFI(campion::graph::capi::Int64Forest* ptr) {
    return reinterpret_cast<campion::graph::Int64Forest*>(ptr);
}

inline void campion::graph::Int64Forest::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Int64Forest_destroy(reinterpret_cast<campion::graph::capi::Int64Forest*>(ptr));
}


#endif // CAMPION_graph_Int64Forest_HPP
