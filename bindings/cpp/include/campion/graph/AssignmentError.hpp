#ifndef CAMPION_graph_AssignmentError_HPP
#define CAMPION_graph_AssignmentError_HPP

#include "AssignmentError.d.hpp"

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

inline campion::graph::capi::AssignmentError campion::graph::AssignmentError::AsFFI() const {
    return static_cast<campion::graph::capi::AssignmentError>(value);
}

inline campion::graph::AssignmentError campion::graph::AssignmentError::FromFFI(campion::graph::capi::AssignmentError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::AssignmentError_CostCount:
        case campion::graph::capi::AssignmentError_InvalidCost:
        case campion::graph::capi::AssignmentError_FlagCount:
        case campion::graph::capi::AssignmentError_EdgeInsideSide:
        case campion::graph::capi::AssignmentError_Overflow:
        case campion::graph::capi::AssignmentError_TooManyNodes:
        case campion::graph::capi::AssignmentError_UnknownNode:
        case campion::graph::capi::AssignmentError_Panic:
            return static_cast<campion::graph::AssignmentError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_AssignmentError_HPP
