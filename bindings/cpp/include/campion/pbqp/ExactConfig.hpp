#ifndef CAMPION_pbqp_ExactConfig_HPP
#define CAMPION_pbqp_ExactConfig_HPP

#include "ExactConfig.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {

} // namespace capi
} // namespace

inline campion::pbqp::capi::ExactConfig campion::pbqp::ExactConfig::AsFFI() const {
    return static_cast<campion::pbqp::capi::ExactConfig>(value);
}

inline campion::pbqp::ExactConfig campion::pbqp::ExactConfig::FromFFI(campion::pbqp::capi::ExactConfig c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::ExactConfig_DfsBab:
        case campion::pbqp::capi::ExactConfig_DfsBabWdegEdac:
        case campion::pbqp::capi::ExactConfig_DfsBabWdegEdacAlt:
        case campion::pbqp::capi::ExactConfig_DfsBabWdegEdacLs:
        case campion::pbqp::capi::ExactConfig_DfsBabWdegEdacLap:
            return static_cast<campion::pbqp::ExactConfig::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_ExactConfig_HPP
