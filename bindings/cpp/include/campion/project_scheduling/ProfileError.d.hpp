#ifndef CAMPION_project_scheduling_ProfileError_D_HPP
#define CAMPION_project_scheduling_ProfileError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::project_scheduling {
namespace capi {
    enum ProfileError {
      ProfileError_NegativeCapacity = 0,
      ProfileError_NegativeDuration = 1,
      ProfileError_NegativeDemand = 2,
      ProfileError_TimeRange = 3,
      ProfileError_DemandRange = 4,
      ProfileError_Panic = 5,
    };

    typedef struct ProfileError_option {union { ProfileError ok; }; bool is_ok; } ProfileError_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Why a `Profile` refused a capacity, a placement or a query.
 */
class ProfileError {
public:
    enum Value {
        /**
         * The capacity is negative.
         */
        NegativeCapacity = 0,
        /**
         * The duration is negative.
         */
        NegativeDuration = 1,
        /**
         * The demand is negative.
         */
        NegativeDemand = 2,
        /**
         * A start or duration has a magnitude above 2^61.
         */
        TimeRange = 3,
        /**
         * The demands placed and the one placed or asked about add up to more than
         * `INT64_MAX`.
         */
        DemandRange = 4,
        /**
         * Campion panicked, which is a bug. The profile's answers have no meaning until
         * its next `reset`.
         */
        Panic = 5,
    };

    ProfileError(): value(Value::NegativeCapacity) {}

    // Implicit conversions between enum and ::Value
    constexpr ProfileError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::ProfileError AsFFI() const;
    inline static campion::project_scheduling::ProfileError FromFFI(campion::project_scheduling::capi::ProfileError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_ProfileError_D_HPP
