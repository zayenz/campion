#ifndef CAMPION_graph_CutError_HPP
#define CAMPION_graph_CutError_HPP

#include "CutError.d.hpp"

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

inline campion::graph::capi::CutError campion::graph::CutError::AsFFI() const {
    return static_cast<campion::graph::capi::CutError>(value);
}

inline campion::graph::CutError campion::graph::CutError::FromFFI(campion::graph::capi::CutError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CutError_WeightCount:
        case campion::graph::capi::CutError_InvalidWeight:
        case campion::graph::capi::CutError_TooFewNodes:
        case campion::graph::capi::CutError_Overflow:
        case campion::graph::capi::CutError_Panic:
            return static_cast<campion::graph::CutError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CutError_HPP
