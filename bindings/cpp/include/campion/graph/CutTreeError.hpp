#ifndef CAMPION_graph_CutTreeError_HPP
#define CAMPION_graph_CutTreeError_HPP

#include "CutTreeError.d.hpp"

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

inline campion::graph::capi::CutTreeError campion::graph::CutTreeError::AsFFI() const {
    return static_cast<campion::graph::capi::CutTreeError>(value);
}

inline campion::graph::CutTreeError campion::graph::CutTreeError::FromFFI(campion::graph::capi::CutTreeError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::CutTreeError_WeightCount:
        case campion::graph::capi::CutTreeError_InvalidWeight:
        case campion::graph::capi::CutTreeError_Overflow:
        case campion::graph::capi::CutTreeError_Panic:
            return static_cast<campion::graph::CutTreeError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_CutTreeError_HPP
