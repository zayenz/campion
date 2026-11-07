#ifndef CAMPION_graph_ArborescenceError_HPP
#define CAMPION_graph_ArborescenceError_HPP

#include "ArborescenceError.d.hpp"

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

inline campion::graph::capi::ArborescenceError campion::graph::ArborescenceError::AsFFI() const {
    return static_cast<campion::graph::capi::ArborescenceError>(value);
}

inline campion::graph::ArborescenceError campion::graph::ArborescenceError::FromFFI(campion::graph::capi::ArborescenceError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::ArborescenceError_WeightCount:
        case campion::graph::capi::ArborescenceError_InvalidWeight:
        case campion::graph::capi::ArborescenceError_UnknownRoot:
        case campion::graph::capi::ArborescenceError_Overflow:
        case campion::graph::capi::ArborescenceError_Panic:
            return static_cast<campion::graph::ArborescenceError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_ArborescenceError_HPP
