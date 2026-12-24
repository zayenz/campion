#ifndef CAMPION_shop_scheduling_BuildError_D_HPP
#define CAMPION_shop_scheduling_BuildError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::shop_scheduling {
namespace capi {
    enum BuildError {
      BuildError_LengthMismatch = 0,
      BuildError_UnknownMachine = 1,
      BuildError_NegativeProcessingTime = 2,
      BuildError_EmptyJob = 3,
      BuildError_RepeatedMachine = 4,
      BuildError_NotFlowRoute = 5,
      BuildError_NoMachines = 6,
      BuildError_TimeRange = 7,
      BuildError_Panic = 8,
    };

    typedef struct BuildError_option {union { BuildError ok; }; bool is_ok; } BuildError_option;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * Why the builder refused a job, or `build` an instance. Only `build` empties the
 * builder.
 */
class BuildError {
public:
    enum Value {
        /**
         * The machines and processing times of a job differ in length.
         */
        LengthMismatch = 0,
        /**
         * A visit names a machine that the instance does not have.
         */
        UnknownMachine = 1,
        /**
         * A visit has a negative processing time.
         */
        NegativeProcessingTime = 2,
        /**
         * A job-shop or open-shop job has no visit.
         */
        EmptyJob = 3,
        /**
         * A job visits a machine twice.
         */
        RepeatedMachine = 4,
        /**
         * A flow-shop job does not visit machines 0 to m − 1 once each, in that order.
         */
        NotFlowRoute = 5,
        /**
         * The instance has no machine.
         */
        NoMachines = 6,
        /**
         * The processing times are so large that a completion could reach `INT64_MAX`.
         */
        TimeRange = 7,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 8,
    };

    BuildError(): value(Value::LengthMismatch) {}

    // Implicit conversions between enum and ::Value
    constexpr BuildError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::shop_scheduling::capi::BuildError AsFFI() const;
    inline static campion::shop_scheduling::BuildError FromFFI(campion::shop_scheduling::capi::BuildError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_shop_scheduling_BuildError_D_HPP
