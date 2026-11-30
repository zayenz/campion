#ifndef CAMPION_clustering_Seeding_HPP
#define CAMPION_clustering_Seeding_HPP

#include "Seeding.d.hpp"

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

inline campion::clustering::capi::Seeding campion::clustering::Seeding::AsFFI() const {
    return static_cast<campion::clustering::capi::Seeding>(value);
}

inline campion::clustering::Seeding campion::clustering::Seeding::FromFFI(campion::clustering::capi::Seeding c_enum) {
    switch (c_enum) {
        case campion::clustering::capi::Seeding_Uniform:
        case campion::clustering::capi::Seeding_KMeansPlusPlus:
        case campion::clustering::capi::Seeding_GreedyKMeansPlusPlus:
            return static_cast<campion::clustering::Seeding::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_clustering_Seeding_HPP
