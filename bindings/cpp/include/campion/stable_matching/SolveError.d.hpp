#ifndef CAMPION_stable_matching_SolveError_D_HPP
#define CAMPION_stable_matching_SolveError_D_HPP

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
    enum SolveError {
      SolveError_CapacityAboveOne = 0,
      SolveError_NoWeights = 1,
      SolveError_Overflow = 2,
      SolveError_Panic = 3,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * Why a solve returned no result. Only `optimal` refuses an instance; every
 * two-sided instance has a stable matching, and a roommates instance without one
 * gives an `Infeasible` outcome rather than an error.
 */
class SolveError {
public:
    enum Value {
        /**
         * A receiver has a capacity above one, so the instance is not stable marriage.
         */
        CapacityAboveOne = 0,
        /**
         * `Objective::Weight` needs an instance with weights.
         */
        NoWeights = 1,
        /**
         * The pair costs are past the range on the page of `optimal`.
         */
        Overflow = 2,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 3,
    };

    SolveError(): value(Value::CapacityAboveOne) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::stable_matching::capi::SolveError AsFFI() const;
    inline static campion::stable_matching::SolveError FromFFI(campion::stable_matching::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_stable_matching_SolveError_D_HPP
