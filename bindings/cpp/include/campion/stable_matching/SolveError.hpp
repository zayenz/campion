#ifndef CAMPION_stable_matching_SolveError_HPP
#define CAMPION_stable_matching_SolveError_HPP

#include "SolveError.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::stable_matching {
namespace capi {

} // namespace capi
} // namespace

inline campion::stable_matching::capi::SolveError campion::stable_matching::SolveError::AsFFI() const {
    return static_cast<campion::stable_matching::capi::SolveError>(value);
}

inline campion::stable_matching::SolveError campion::stable_matching::SolveError::FromFFI(campion::stable_matching::capi::SolveError c_enum) {
    switch (c_enum) {
        case campion::stable_matching::capi::SolveError_CapacityAboveOne:
        case campion::stable_matching::capi::SolveError_NoWeights:
        case campion::stable_matching::capi::SolveError_Overflow:
        case campion::stable_matching::capi::SolveError_Panic:
            return static_cast<campion::stable_matching::SolveError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_stable_matching_SolveError_HPP
