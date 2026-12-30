#ifndef CAMPION_graph_PlanarityError_HPP
#define CAMPION_graph_PlanarityError_HPP

#include "PlanarityError.d.hpp"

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

inline campion::graph::capi::PlanarityError campion::graph::PlanarityError::AsFFI() const {
    return static_cast<campion::graph::capi::PlanarityError>(value);
}

inline campion::graph::PlanarityError campion::graph::PlanarityError::FromFFI(campion::graph::capi::PlanarityError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::PlanarityError_Panic:
            return static_cast<campion::graph::PlanarityError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_PlanarityError_HPP
