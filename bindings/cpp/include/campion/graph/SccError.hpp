#ifndef CAMPION_graph_SccError_HPP
#define CAMPION_graph_SccError_HPP

#include "SccError.d.hpp"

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

inline campion::graph::capi::SccError campion::graph::SccError::AsFFI() const {
    return static_cast<campion::graph::capi::SccError>(value);
}

inline campion::graph::SccError campion::graph::SccError::FromFFI(campion::graph::capi::SccError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::SccError_Panic:
            return static_cast<campion::graph::SccError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_SccError_HPP
