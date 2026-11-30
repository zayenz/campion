#ifndef CAMPION_clustering_Seeding_D_HPP
#define CAMPION_clustering_Seeding_D_HPP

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
    enum Seeding {
      Seeding_Uniform = 0,
      Seeding_KMeansPlusPlus = 1,
      Seeding_GreedyKMeansPlusPlus = 2,
    };

    typedef struct Seeding_option {union { Seeding ok; }; bool is_ok; } Seeding_option;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * How the k-means solves choose their initial centres.
 */
class Seeding {
public:
    enum Value {
        /**
         * k points uniformly at random, without replacement.
         */
        Uniform = 0,
        /**
         * k-means++: the first centre uniformly at random, and each further one with a
         * chance proportional to its squared distance to the nearest centre so far.
         */
        KMeansPlusPlus = 1,
        /**
         * Greedy k-means++, as in scikit-learn: at each step after the first, 2 + ⌊ln k⌋
         * candidates drawn as by k-means++, keeping the one that leaves the least total
         * squared distance.
         */
        GreedyKMeansPlusPlus = 2,
    };

    Seeding(): value(Value::Uniform) {}

    // Implicit conversions between enum and ::Value
    constexpr Seeding(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clustering::capi::Seeding AsFFI() const;
    inline static campion::clustering::Seeding FromFFI(campion::clustering::capi::Seeding c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clustering_Seeding_D_HPP
