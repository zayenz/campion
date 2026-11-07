#ifndef CAMPION_graph_GraphError_HPP
#define CAMPION_graph_GraphError_HPP

#include "GraphError.d.hpp"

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

inline campion::graph::capi::GraphError campion::graph::GraphError::AsFFI() const {
    return static_cast<campion::graph::capi::GraphError>(value);
}

inline campion::graph::GraphError campion::graph::GraphError::FromFFI(campion::graph::capi::GraphError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::GraphError_UnknownNode:
        case campion::graph::capi::GraphError_EndpointCounts:
        case campion::graph::capi::GraphError_TooManyEdges:
        case campion::graph::capi::GraphError_Panic:
            return static_cast<campion::graph::GraphError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_GraphError_HPP
