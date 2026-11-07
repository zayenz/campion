#ifndef CAMPION_graph_FlowError_HPP
#define CAMPION_graph_FlowError_HPP

#include "FlowError.d.hpp"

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

} // namespace capi
} // namespace

inline campion::graph::capi::FlowError campion::graph::FlowError::AsFFI() const {
    return static_cast<campion::graph::capi::FlowError>(value);
}

inline campion::graph::FlowError campion::graph::FlowError::FromFFI(campion::graph::capi::FlowError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::FlowError_CapacityCount:
        case campion::graph::capi::FlowError_InvalidCapacity:
        case campion::graph::capi::FlowError_UnknownNode:
        case campion::graph::capi::FlowError_SameTerminals:
        case campion::graph::capi::FlowError_Overflow:
        case campion::graph::capi::FlowError_Panic:
            return static_cast<campion::graph::FlowError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_FlowError_HPP
