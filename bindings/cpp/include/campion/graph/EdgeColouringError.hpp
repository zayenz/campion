#ifndef CAMPION_graph_EdgeColouringError_HPP
#define CAMPION_graph_EdgeColouringError_HPP

#include "EdgeColouringError.d.hpp"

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

inline campion::graph::capi::EdgeColouringError campion::graph::EdgeColouringError::AsFFI() const {
    return static_cast<campion::graph::capi::EdgeColouringError>(value);
}

inline campion::graph::EdgeColouringError campion::graph::EdgeColouringError::FromFFI(campion::graph::capi::EdgeColouringError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::EdgeColouringError_ParallelEdges:
        case campion::graph::capi::EdgeColouringError_Panic:
            return static_cast<campion::graph::EdgeColouringError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_EdgeColouringError_HPP
