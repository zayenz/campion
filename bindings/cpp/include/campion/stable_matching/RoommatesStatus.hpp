#ifndef CAMPION_stable_matching_RoommatesStatus_HPP
#define CAMPION_stable_matching_RoommatesStatus_HPP

#include "RoommatesStatus.d.hpp"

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

inline campion::stable_matching::capi::RoommatesStatus campion::stable_matching::RoommatesStatus::AsFFI() const {
    return static_cast<campion::stable_matching::capi::RoommatesStatus>(value);
}

inline campion::stable_matching::RoommatesStatus campion::stable_matching::RoommatesStatus::FromFFI(campion::stable_matching::capi::RoommatesStatus c_enum) {
    switch (c_enum) {
        case campion::stable_matching::capi::RoommatesStatus_Stable:
        case campion::stable_matching::capi::RoommatesStatus_Infeasible:
            return static_cast<campion::stable_matching::RoommatesStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_stable_matching_RoommatesStatus_HPP
