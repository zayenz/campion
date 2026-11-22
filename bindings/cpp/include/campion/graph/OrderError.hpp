#ifndef CAMPION_graph_OrderError_HPP
#define CAMPION_graph_OrderError_HPP

#include "OrderError.d.hpp"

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

inline campion::graph::capi::OrderError campion::graph::OrderError::AsFFI() const {
    return static_cast<campion::graph::capi::OrderError>(value);
}

inline campion::graph::OrderError campion::graph::OrderError::FromFFI(campion::graph::capi::OrderError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::OrderError_Panic:
            return static_cast<campion::graph::OrderError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_OrderError_HPP
