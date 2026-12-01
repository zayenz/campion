#ifndef CAMPION_graph_CirculationError_HPP
#define CAMPION_graph_CirculationError_HPP

#include "CirculationError.d.hpp"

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

inline campion::graph::capi::CirculationError campion::graph::CirculationError::AsFFI() const {
    return static_cast<campion::graph::capi::CirculationError>(value);
}

inline campion::graph::CirculationError campion::graph::CirculationError::FromFFI(campion::graph::capi::CirculationError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CirculationError_SupplyCount:
        case campion::graph::capi::CirculationError_BoundCount:
        case campion::graph::capi::CirculationError_TooLarge:
        case campion::graph::capi::CirculationError_InvalidBounds:
        case campion::graph::capi::CirculationError_Overflow:
        case campion::graph::capi::CirculationError_Unbalanced:
        case campion::graph::capi::CirculationError_Panic:
            return static_cast<campion::graph::CirculationError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CirculationError_HPP
