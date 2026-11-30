#ifndef CAMPION_clustering_MiniBatchOptions_HPP
#define CAMPION_clustering_MiniBatchOptions_HPP

#include "MiniBatchOptions.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "Seeding.hpp"
#include "../diplomat_runtime.hpp"


namespace campion::clustering {
namespace capi {

} // namespace capi
} // namespace


inline campion::clustering::capi::MiniBatchOptions campion::clustering::MiniBatchOptions::AsFFI() const {
    return campion::clustering::capi::MiniBatchOptions {
        /* .seeding = */ seeding.AsFFI(),
        /* .seed = */ seed,
        /* .batch_size = */ batch_size,
        /* .max_iterations = */ max_iterations,
    };
}

inline campion::clustering::MiniBatchOptions campion::clustering::MiniBatchOptions::FromFFI(campion::clustering::capi::MiniBatchOptions c_struct) {
    return campion::clustering::MiniBatchOptions {
        /* .seeding = */ campion::clustering::Seeding::FromFFI(c_struct.seeding),
        /* .seed = */ c_struct.seed,
        /* .batch_size = */ c_struct.batch_size,
        /* .max_iterations = */ c_struct.max_iterations,
    };
}


#endif // CAMPION_clustering_MiniBatchOptions_HPP
