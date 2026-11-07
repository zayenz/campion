#ifndef CAMPION_graph_FlowStatus_HPP
#define CAMPION_graph_FlowStatus_HPP

#include "FlowStatus.d.hpp"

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

inline campion::graph::capi::FlowStatus campion::graph::FlowStatus::AsFFI() const {
    return static_cast<campion::graph::capi::FlowStatus>(value);
}

inline campion::graph::FlowStatus campion::graph::FlowStatus::FromFFI(campion::graph::capi::FlowStatus c_enum) {
    switch (c_enum) {
        case campion::graph::capi::FlowStatus_Optimal:
        case campion::graph::capi::FlowStatus_Infeasible:
            return static_cast<campion::graph::FlowStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_FlowStatus_HPP
