#ifndef CAMPION_clustering_MiniBatchOptions_D_HPP
#define CAMPION_clustering_MiniBatchOptions_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "Seeding.d.hpp"
#include "../diplomat_runtime.hpp"
namespace campion {
namespace clustering {
class Seeding;
} // namespace clustering
} // namespace campion



namespace campion::clustering {
namespace capi {
    struct MiniBatchOptions {
      campion::clustering::capi::Seeding seeding;
      uint64_t seed;
      size_t batch_size;
      uint32_t max_iterations;
    };

    typedef struct MiniBatchOptions_option {union { MiniBatchOptions ok; }; bool is_ok; } MiniBatchOptions_option;
} // namespace capi
} // namespace


namespace campion::clustering {
/**
 * The configuration of mini-batch k-means: the seeding and its seed, which also
 * draws the batches, the number of points each batch draws, and the number of
 * training batches. Both numbers must be at least one.
 */
struct MiniBatchOptions {
    campion::clustering::Seeding seeding;
    uint64_t seed;
    size_t batch_size;
    uint32_t max_iterations;

    inline campion::clustering::capi::MiniBatchOptions AsFFI() const;
    inline static campion::clustering::MiniBatchOptions FromFFI(campion::clustering::capi::MiniBatchOptions c_struct);
};

} // namespace
#endif // CAMPION_clustering_MiniBatchOptions_D_HPP
