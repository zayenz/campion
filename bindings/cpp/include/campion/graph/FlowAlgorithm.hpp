#ifndef CAMPION_graph_FlowAlgorithm_HPP
#define CAMPION_graph_FlowAlgorithm_HPP

#include "FlowAlgorithm.d.hpp"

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

inline campion::graph::capi::FlowAlgorithm campion::graph::FlowAlgorithm::AsFFI() const {
    return static_cast<campion::graph::capi::FlowAlgorithm>(value);
}

inline campion::graph::FlowAlgorithm campion::graph::FlowAlgorithm::FromFFI(campion::graph::capi::FlowAlgorithm c_enum) {
    switch (c_enum) {
        case campion::graph::capi::FlowAlgorithm_Dinic:
        case campion::graph::capi::FlowAlgorithm_PushRelabel:
        case campion::graph::capi::FlowAlgorithm_PushRelabelFifo:
            return static_cast<campion::graph::FlowAlgorithm::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_FlowAlgorithm_HPP
