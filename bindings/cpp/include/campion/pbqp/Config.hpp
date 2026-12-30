#ifndef CAMPION_pbqp_Config_HPP
#define CAMPION_pbqp_Config_HPP

#include "Config.d.hpp"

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

inline campion::pbqp::capi::Config campion::pbqp::Config::AsFFI() const {
    return static_cast<campion::pbqp::capi::Config>(value);
}

inline campion::pbqp::Config campion::pbqp::Config::FromFFI(campion::pbqp::capi::Config c_enum) {
    switch (c_enum) {
        case campion::pbqp::capi::Config_BruteForce:
        case campion::pbqp::capi::Config_RnLlvm:
        case campion::pbqp::capi::Config_RnEarlyLlvm:
        case campion::pbqp::capi::Config_RnEarlyRatio:
        case campion::pbqp::capi::Config_DfsBab:
        case campion::pbqp::capi::Config_DfsBabWdegEdac:
        case campion::pbqp::capi::Config_DfsBabWdegEdacAlt:
        case campion::pbqp::capi::Config_DfsBabWdegEdacLs:
        case campion::pbqp::capi::Config_DfsBabWdegEdacLap:
        case campion::pbqp::capi::Config_Fusion:
            return static_cast<campion::pbqp::Config::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_pbqp_Config_HPP
