#ifndef CAMPION_graph_WeightError_HPP
#define CAMPION_graph_WeightError_HPP

#include "WeightError.d.hpp"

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

inline campion::graph::capi::WeightError campion::graph::WeightError::AsFFI() const {
    return static_cast<campion::graph::capi::WeightError>(value);
}

inline campion::graph::WeightError campion::graph::WeightError::FromFFI(campion::graph::capi::WeightError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::WeightError_WeightCount:
        case campion::graph::capi::WeightError_InvalidWeight:
        case campion::graph::capi::WeightError_Overflow:
        case campion::graph::capi::WeightError_TooManyNodes:
        case campion::graph::capi::WeightError_Panic:
            return static_cast<campion::graph::WeightError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_WeightError_HPP
