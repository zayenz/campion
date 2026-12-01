#ifndef CAMPION_graph_CirculationStatus_HPP
#define CAMPION_graph_CirculationStatus_HPP

#include "CirculationStatus.d.hpp"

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

inline campion::graph::capi::CirculationStatus campion::graph::CirculationStatus::AsFFI() const {
    return static_cast<campion::graph::capi::CirculationStatus>(value);
}

inline campion::graph::CirculationStatus campion::graph::CirculationStatus::FromFFI(campion::graph::capi::CirculationStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CirculationStatus_Feasible:
        case campion::graph::capi::CirculationStatus_Infeasible:
            return static_cast<campion::graph::CirculationStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CirculationStatus_HPP
