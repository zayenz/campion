#ifndef CAMPION_graph_DominatorError_HPP
#define CAMPION_graph_DominatorError_HPP

#include "DominatorError.d.hpp"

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

inline campion::graph::capi::DominatorError campion::graph::DominatorError::AsFFI() const {
    return static_cast<campion::graph::capi::DominatorError>(value);
}

inline campion::graph::DominatorError campion::graph::DominatorError::FromFFI(campion::graph::capi::DominatorError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::DominatorError_UnknownRoot:
        case campion::graph::capi::DominatorError_Panic:
            return static_cast<campion::graph::DominatorError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_DominatorError_HPP
