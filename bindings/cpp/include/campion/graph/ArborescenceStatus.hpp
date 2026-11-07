#ifndef CAMPION_graph_ArborescenceStatus_HPP
#define CAMPION_graph_ArborescenceStatus_HPP

#include "ArborescenceStatus.d.hpp"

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

inline campion::graph::capi::ArborescenceStatus campion::graph::ArborescenceStatus::AsFFI() const {
    return static_cast<campion::graph::capi::ArborescenceStatus>(value);
}

inline campion::graph::ArborescenceStatus campion::graph::ArborescenceStatus::FromFFI(campion::graph::capi::ArborescenceStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::ArborescenceStatus_Optimal:
        case campion::graph::capi::ArborescenceStatus_Infeasible:
            return static_cast<campion::graph::ArborescenceStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_ArborescenceStatus_HPP
