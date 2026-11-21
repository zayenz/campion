#ifndef CAMPION_path_search_PathError_HPP
#define CAMPION_path_search_PathError_HPP

#include "PathError.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {

} // namespace capi
} // namespace

inline campion::path_search::capi::PathError campion::path_search::PathError::AsFFI() const {
    return static_cast<campion::path_search::capi::PathError>(value);
}

inline campion::path_search::PathError campion::path_search::PathError::FromFFI(campion::path_search::capi::PathError c_enum) {
    switch (c_enum) {
        case campion::path_search::capi::PathError_WeightCount:
        case campion::path_search::capi::PathError_InvalidWeight:
        case campion::path_search::capi::PathError_UnknownSource:
        case campion::path_search::capi::PathError_NegativeWeight:
        case campion::path_search::capi::PathError_Overflow:
        case campion::path_search::capi::PathError_TooLarge:
        case campion::path_search::capi::PathError_Rounding:
        case campion::path_search::capi::PathError_TooManyArcs:
        case campion::path_search::capi::PathError_UnknownNode:
        case campion::path_search::capi::PathError_UnknownTarget:
        case campion::path_search::capi::PathError_HeuristicCount:
        case campion::path_search::capi::PathError_HeuristicOutOfRange:
        case campion::path_search::capi::PathError_InconsistentHeuristic:
        case campion::path_search::capi::PathError_TimeCount:
        case campion::path_search::capi::PathError_NegativeTime:
        case campion::path_search::capi::PathError_ZeroTimeCycle:
        case campion::path_search::capi::PathError_Panic:
            return static_cast<campion::path_search::PathError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_path_search_PathError_HPP
