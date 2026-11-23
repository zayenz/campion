#ifndef CAMPION_graph_MeasureError_HPP
#define CAMPION_graph_MeasureError_HPP

#include "MeasureError.d.hpp"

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

inline campion::graph::capi::MeasureError campion::graph::MeasureError::AsFFI() const {
    return static_cast<campion::graph::capi::MeasureError>(value);
}

inline campion::graph::MeasureError campion::graph::MeasureError::FromFFI(campion::graph::capi::MeasureError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::MeasureError_Panic:
            return static_cast<campion::graph::MeasureError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_MeasureError_HPP
