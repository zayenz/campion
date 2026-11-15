#ifndef CAMPION_stable_matching_RoommatesStatus_D_HPP
#define CAMPION_stable_matching_RoommatesStatus_D_HPP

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
    enum RoommatesStatus {
      RoommatesStatus_Stable = 0,
      RoommatesStatus_Infeasible = 1,
    };

    typedef struct RoommatesStatus_option {union { RoommatesStatus ok; }; bool is_ok; } RoommatesStatus_option;
} // namespace capi
} // namespace

namespace campion::stable_matching {
/**
 * How Irving's algorithm ended.
 */
class RoommatesStatus {
public:
    enum Value {
        /**
         * The outcome holds a stable matching.
         */
        Stable = 0,
        /**
         * No stable matching exists, and the outcome holds a stable partition that
         * proves it.
         */
        Infeasible = 1,
    };

    RoommatesStatus(): value(Value::Stable) {}

    // Implicit conversions between enum and ::Value
    constexpr RoommatesStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::stable_matching::capi::RoommatesStatus AsFFI() const;
    inline static campion::stable_matching::RoommatesStatus FromFFI(campion::stable_matching::capi::RoommatesStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_stable_matching_RoommatesStatus_D_HPP
