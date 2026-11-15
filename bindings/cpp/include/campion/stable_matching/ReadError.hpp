#ifndef CAMPION_stable_matching_ReadError_HPP
#define CAMPION_stable_matching_ReadError_HPP

#include "ReadError.d.hpp"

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

inline campion::stable_matching::capi::ReadError campion::stable_matching::ReadError::AsFFI() const {
    return static_cast<campion::stable_matching::capi::ReadError>(value);
}

inline campion::stable_matching::ReadError campion::stable_matching::ReadError::FromFFI(campion::stable_matching::capi::ReadError c_enum) {
    switch (c_enum) {
        case campion::stable_matching::capi::ReadError_Layout:
        case campion::stable_matching::capi::ReadError_Model:
        case campion::stable_matching::capi::ReadError_UnlistedWeight:
        case campion::stable_matching::capi::ReadError_RepeatedWeight:
        case campion::stable_matching::capi::ReadError_MissingWeight:
        case campion::stable_matching::capi::ReadError_OtherKind:
        case campion::stable_matching::capi::ReadError_Panic:
            return static_cast<campion::stable_matching::ReadError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_stable_matching_ReadError_HPP
