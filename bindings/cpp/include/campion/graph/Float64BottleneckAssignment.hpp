#ifndef CAMPION_graph_Float64BottleneckAssignment_HPP
#define CAMPION_graph_Float64BottleneckAssignment_HPP

#include "Float64BottleneckAssignment.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "AssignmentStatus.hpp"


namespace campion::graph {
namespace capi {
    extern "C" {

    campion::graph::capi::AssignmentStatus campion_graph_Float64BottleneckAssignment_status(const campion::graph::capi::Float64BottleneckAssignment* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64BottleneckAssignment_edges(const campion::graph::capi::Float64BottleneckAssignment* self);

    double campion_graph_Float64BottleneckAssignment_bottleneck(const campion::graph::capi::Float64BottleneckAssignment* self);

    campion::diplomat::capi::DiplomatU32View campion_graph_Float64BottleneckAssignment_violator(const campion::graph::capi::Float64BottleneckAssignment* self);

    void campion_graph_Float64BottleneckAssignment_destroy(Float64BottleneckAssignment* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::graph::AssignmentStatus campion::graph::Float64BottleneckAssignment::status() const {
    auto result = campion::graph::capi::campion_graph_Float64BottleneckAssignment_status(this->AsFFI());
    return campion::graph::AssignmentStatus::FromFFI(result);
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64BottleneckAssignment::edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64BottleneckAssignment_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline double campion::graph::Float64BottleneckAssignment::bottleneck() const {
    auto result = campion::graph::capi::campion_graph_Float64BottleneckAssignment_bottleneck(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::graph::Float64BottleneckAssignment::violator() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::graph::capi::campion_graph_Float64BottleneckAssignment_violator(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::graph::capi::Float64BottleneckAssignment* campion::graph::Float64BottleneckAssignment::AsFFI() const {
    return reinterpret_cast<const campion::graph::capi::Float64BottleneckAssignment*>(this);
}

inline campion::graph::capi::Float64BottleneckAssignment* campion::graph::Float64BottleneckAssignment::AsFFI() {
    return reinterpret_cast<campion::graph::capi::Float64BottleneckAssignment*>(this);
}

inline const campion::graph::Float64BottleneckAssignment* campion::graph::Float64BottleneckAssignment::FromFFI(const campion::graph::capi::Float64BottleneckAssignment* ptr) {
    return reinterpret_cast<const campion::graph::Float64BottleneckAssignment*>(ptr);
}

inline campion::graph::Float64BottleneckAssignment* campion::graph::Float64BottleneckAssignment::FromFFI(campion::graph::capi::Float64BottleneckAssignment* ptr) {
    return reinterpret_cast<campion::graph::Float64BottleneckAssignment*>(ptr);
}

inline void campion::graph::Float64BottleneckAssignment::operator delete(void* ptr) {
    campion::graph::capi::campion_graph_Float64BottleneckAssignment_destroy(reinterpret_cast<campion::graph::capi::Float64BottleneckAssignment*>(ptr));
}


#endif // CAMPION_graph_Float64BottleneckAssignment_HPP
