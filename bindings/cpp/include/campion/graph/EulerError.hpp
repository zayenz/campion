#ifndef CAMPION_graph_EulerError_HPP
#define CAMPION_graph_EulerError_HPP

#include "EulerError.d.hpp"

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

inline campion::graph::capi::EulerError campion::graph::EulerError::AsFFI() const {
    return static_cast<campion::graph::capi::EulerError>(value);
}

inline campion::graph::EulerError campion::graph::EulerError::FromFFI(campion::graph::capi::EulerError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::EulerError_Panic:
            return static_cast<campion::graph::EulerError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_EulerError_HPP
