#ifndef CAMPION_graph_MatchingError_HPP
#define CAMPION_graph_MatchingError_HPP

#include "MatchingError.d.hpp"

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

inline campion::graph::capi::MatchingError campion::graph::MatchingError::AsFFI() const {
    return static_cast<campion::graph::capi::MatchingError>(value);
}

inline campion::graph::MatchingError campion::graph::MatchingError::FromFFI(campion::graph::capi::MatchingError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::MatchingError_Panic:
            return static_cast<campion::graph::MatchingError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_MatchingError_HPP
