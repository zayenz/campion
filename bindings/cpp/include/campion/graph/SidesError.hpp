#ifndef CAMPION_graph_SidesError_HPP
#define CAMPION_graph_SidesError_HPP

#include "SidesError.d.hpp"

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

inline campion::graph::capi::SidesError campion::graph::SidesError::AsFFI() const {
    return static_cast<campion::graph::capi::SidesError>(value);
}

inline campion::graph::SidesError campion::graph::SidesError::FromFFI(campion::graph::capi::SidesError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::SidesError_FlagCount:
        case campion::graph::capi::SidesError_EdgeInsideSide:
        case campion::graph::capi::SidesError_Panic:
            return static_cast<campion::graph::SidesError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_SidesError_HPP
