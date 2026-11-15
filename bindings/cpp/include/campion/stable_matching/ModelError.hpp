#ifndef CAMPION_stable_matching_ModelError_HPP
#define CAMPION_stable_matching_ModelError_HPP

#include "ModelError.d.hpp"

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

inline campion::stable_matching::capi::ModelError campion::stable_matching::ModelError::AsFFI() const {
    return static_cast<campion::stable_matching::capi::ModelError>(value);
}

inline campion::stable_matching::ModelError campion::stable_matching::ModelError::FromFFI(campion::stable_matching::capi::ModelError c_enum) {
    switch (c_enum) {
        case campion::stable_matching::capi::ModelError_UnknownAgent:
        case campion::stable_matching::capi::ModelError_RepeatedAgent:
        case campion::stable_matching::capi::ModelError_SelfListed:
        case campion::stable_matching::capi::ModelError_Asymmetric:
        case campion::stable_matching::capi::ModelError_ZeroCapacity:
        case campion::stable_matching::capi::ModelError_WeightCount:
        case campion::stable_matching::capi::ModelError_AsymmetricWeight:
        case campion::stable_matching::capi::ModelError_Panic:
            return static_cast<campion::stable_matching::ModelError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_stable_matching_ModelError_HPP
