#ifndef CAMPION_graph_ForestError_HPP
#define CAMPION_graph_ForestError_HPP

#include "ForestError.d.hpp"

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

inline campion::graph::capi::ForestError campion::graph::ForestError::AsFFI() const {
    return static_cast<campion::graph::capi::ForestError>(value);
}

inline campion::graph::ForestError campion::graph::ForestError::FromFFI(campion::graph::capi::ForestError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::ForestError_WeightCount:
        case campion::graph::capi::ForestError_InvalidWeight:
        case campion::graph::capi::ForestError_Overflow:
        case campion::graph::capi::ForestError_Panic:
            return static_cast<campion::graph::ForestError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_ForestError_HPP
