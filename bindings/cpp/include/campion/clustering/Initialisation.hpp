#ifndef CAMPION_clustering_Initialisation_HPP
#define CAMPION_clustering_Initialisation_HPP

#include "Initialisation.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {

} // namespace capi
} // namespace

inline campion::clustering::capi::Initialisation campion::clustering::Initialisation::AsFFI() const {
    return static_cast<campion::clustering::capi::Initialisation>(value);
}

inline campion::clustering::Initialisation campion::clustering::Initialisation::FromFFI(campion::clustering::capi::Initialisation c_enum) {
    switch (c_enum) {
        case campion::clustering::capi::Initialisation_Build:
        case campion::clustering::capi::Initialisation_Random:
            return static_cast<campion::clustering::Initialisation::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clustering_Initialisation_HPP
