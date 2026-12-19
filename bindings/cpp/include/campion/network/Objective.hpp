#ifndef CAMPION_network_Objective_HPP
#define CAMPION_network_Objective_HPP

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


namespace campion::network {
namespace capi {

} // namespace capi
} // namespace

inline campion::network::capi::Objective campion::network::Objective::AsFFI() const {
    return static_cast<campion::network::capi::Objective>(value);
}

inline campion::network::Objective campion::network::Objective::FromFFI(campion::network::capi::Objective c_enum) {
    switch (c_enum) {
        case campion::network::capi::Objective_Modularity:
        case campion::network::capi::Objective_Cpm:
            return static_cast<campion::network::Objective::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_network_Objective_HPP
