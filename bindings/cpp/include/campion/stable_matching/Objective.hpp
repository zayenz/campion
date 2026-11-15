#ifndef CAMPION_stable_matching_Objective_HPP
#define CAMPION_stable_matching_Objective_HPP

#include "Objective.d.hpp"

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

inline campion::stable_matching::capi::Objective campion::stable_matching::Objective::AsFFI() const {
    return static_cast<campion::stable_matching::capi::Objective>(value);
}

inline campion::stable_matching::Objective campion::stable_matching::Objective::FromFFI(campion::stable_matching::capi::Objective c_enum) {
    switch (c_enum) {
        case campion::stable_matching::capi::Objective_Egalitarian:
        case campion::stable_matching::capi::Objective_Weight:
            return static_cast<campion::stable_matching::Objective::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_stable_matching_Objective_HPP
