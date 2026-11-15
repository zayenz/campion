#ifndef CAMPION_stable_matching_ModelError_D_HPP
#define CAMPION_stable_matching_ModelError_D_HPP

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
    enum ModelError {
      ModelError_UnknownAgent = 0,
      ModelError_RepeatedAgent = 1,
      ModelError_SelfListed = 2,
      ModelError_Asymmetric = 3,
      ModelError_ZeroCapacity = 4,
      ModelError_WeightCount = 5,
      ModelError_AsymmetricWeight = 6,
      ModelError_Panic = 7,
    };

    typedef struct ModelError_option {union { ModelError ok; }; bool is_ok; } ModelError_option;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * Why `build` refused the lists. The builder is empty afterwards.
 */
class ModelError {
public:
    enum Value {
        /**
         * A list names an agent beyond those of the side it ranks.
         */
        UnknownAgent = 0,
        /**
         * A list names an agent more than once.
         */
        RepeatedAgent = 1,
        /**
         * A roommates agent lists itself.
         */
        SelfListed = 2,
        /**
         * An agent lists another that does not list it back.
         */
        Asymmetric = 3,
        /**
         * A receiver has capacity zero.
         */
        ZeroCapacity = 4,
        /**
         * Some list has weights, and the weights of a list do not pair up with it.
         */
        WeightCount = 5,
        /**
         * Two roommates give their pair different weights.
         */
        AsymmetricWeight = 6,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 7,
    };

    ModelError(): value(Value::UnknownAgent) {}

    // Implicit conversions between enum and ::Value
    constexpr ModelError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::stable_matching::capi::ModelError AsFFI() const;
    inline static campion::stable_matching::ModelError FromFFI(campion::stable_matching::capi::ModelError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_stable_matching_ModelError_D_HPP
