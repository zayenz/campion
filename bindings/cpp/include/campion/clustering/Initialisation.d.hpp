#ifndef CAMPION_clustering_Initialisation_D_HPP
#define CAMPION_clustering_Initialisation_D_HPP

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
    enum Initialisation {
      Initialisation_Build = 0,
      Initialisation_Random = 1,
    };

    typedef struct Initialisation_option {union { Initialisation ok; }; bool is_ok; } Initialisation_option;
} // namespace capi
} // namespace

namespace campion::clustering {
/**
 * How FasterPAM chooses its initial medoids.
 */
class Initialisation {
public:
    enum Value {
        /**
         * BUILD, which ignores the seed.
         */
        Build = 0,
        /**
         * k objects uniformly at random, without replacement.
         */
        Random = 1,
    };

    Initialisation(): value(Value::Build) {}

    // Implicit conversions between enum and ::Value
    constexpr Initialisation(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clustering::capi::Initialisation AsFFI() const;
    inline static campion::clustering::Initialisation FromFFI(campion::clustering::capi::Initialisation c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clustering_Initialisation_D_HPP
