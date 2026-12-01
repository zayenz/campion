#ifndef CAMPION_project_scheduling_BuildError_D_HPP
#define CAMPION_project_scheduling_BuildError_D_HPP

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
    enum BuildError {
      BuildError_UnknownActivity = 0,
      BuildError_UnknownResource = 1,
      BuildError_NegativeDuration = 2,
      BuildError_NegativeCapacity = 3,
      BuildError_NegativeDemand = 4,
      BuildError_DemandAboveCapacity = 5,
      BuildError_SelfPrecedence = 6,
      BuildError_NegativeDeadline = 7,
      BuildError_TimeRange = 8,
      BuildError_DemandRange = 9,
      BuildError_Panic = 10,
    };

    typedef struct BuildError_option {union { BuildError ok; }; bool is_ok; } BuildError_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Why the builder refused a value, or `build` a project. Only `build` empties the
 * builder.
 */
class BuildError {
public:
    enum Value {
        /**
         * An activity id does not belong to this builder.
         */
        UnknownActivity = 0,
        /**
         * A resource id does not belong to this builder.
         */
        UnknownResource = 1,
        /**
         * An activity has a negative duration.
         */
        NegativeDuration = 2,
        /**
         * A resource has a negative capacity.
         */
        NegativeCapacity = 3,
        /**
         * An activity demands a negative amount of a resource.
         */
        NegativeDemand = 4,
        /**
         * An activity demands more of a resource than the resource has.
         */
        DemandAboveCapacity = 5,
        /**
         * A precedence has the same activity at both ends.
         */
        SelfPrecedence = 6,
        /**
         * The deadline is negative.
         */
        NegativeDeadline = 7,
        /**
         * The durations and lags are so large that a sum of times could reach
         * `INT64_MAX`.
         */
        TimeRange = 8,
        /**
         * The demands on a resource are so large that its load could reach `INT64_MAX`.
         */
        DemandRange = 9,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 10,
    };

    BuildError(): value(Value::UnknownActivity) {}

    // Implicit conversions between enum and ::Value
    constexpr BuildError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::BuildError AsFFI() const;
    inline static campion::project_scheduling::BuildError FromFFI(campion::project_scheduling::capi::BuildError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_BuildError_D_HPP
