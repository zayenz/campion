#ifndef CAMPION_machine_scheduling_BuildError_D_HPP
#define CAMPION_machine_scheduling_BuildError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    enum BuildError {
      BuildError_UnknownJob = 0,
      BuildError_WrongProcessingTimes = 1,
      BuildError_NegativeProcessingTime = 2,
      BuildError_NegativeReleaseDate = 3,
      BuildError_NegativeDueDate = 4,
      BuildError_NegativeWeight = 5,
      BuildError_EmptySteps = 6,
      BuildError_StepLengthMismatch = 7,
      BuildError_NegativeStepTime = 8,
      BuildError_StepTimesNotIncreasing = 9,
      BuildError_StepCostsDecrease = 10,
      BuildError_StepCostWithoutMaxCost = 11,
      BuildError_NoMachines = 12,
      BuildError_SpeedBelowOne = 13,
      BuildError_PreemptionOnUnequalMachines = 14,
      BuildError_MissingDueDate = 15,
      BuildError_PrecedenceCycle = 16,
      BuildError_TimeRange = 17,
      BuildError_ObjectiveRange = 18,
      BuildError_Panic = 19,
    };

    typedef struct BuildError_option {union { BuildError ok; }; bool is_ok; } BuildError_option;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Why the builder refused a value, or `build` an instance. Only `build` empties the
 * builder.
 */
class BuildError {
public:
    enum Value {
        /**
         * A job id does not belong to this builder.
         */
        UnknownJob = 0,
        /**
         * A job has the wrong number of processing times: one per machine on unrelated
         * machines, else one.
         */
        WrongProcessingTimes = 1,
        /**
         * A job has a negative processing time.
         */
        NegativeProcessingTime = 2,
        /**
         * A job has a negative release date.
         */
        NegativeReleaseDate = 3,
        /**
         * A job has a negative due date.
         */
        NegativeDueDate = 4,
        /**
         * A job has a negative weight.
         */
        NegativeWeight = 5,
        /**
         * A step table has no breakpoint.
         */
        EmptySteps = 6,
        /**
         * The times and costs of a step table differ in length.
         */
        StepLengthMismatch = 7,
        /**
         * A step table's first breakpoint has a negative time.
         */
        NegativeStepTime = 8,
        /**
         * A step table's breakpoint does not come after the one before.
         */
        StepTimesNotIncreasing = 9,
        /**
         * A step table's breakpoint costs less than the one before.
         */
        StepCostsDecrease = 10,
        /**
         * A step table was given for an objective other than `MaxCost`.
         */
        StepCostWithoutMaxCost = 11,
        /**
         * The machine environment has no machine.
         */
        NoMachines = 12,
        /**
         * A uniform machine has a speed below 1.
         */
        SpeedBelowOne = 13,
        /**
         * Preemption was allowed on uniform or unrelated machines.
         */
        PreemptionOnUnequalMachines = 14,
        /**
         * The objective needs a due date that a job does not have.
         */
        MissingDueDate = 15,
        /**
         * The precedences form a cycle.
         */
        PrecedenceCycle = 16,
        /**
         * The release dates and durations are so large that the horizon could reach
         * `INT64_MAX`.
         */
        TimeRange = 17,
        /**
         * The weights, due dates or step costs are so large that an objective value
         * could reach `INT64_MAX`.
         */
        ObjectiveRange = 18,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 19,
    };

    BuildError(): value(Value::UnknownJob) {}

    // Implicit conversions between enum and ::Value
    constexpr BuildError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::machine_scheduling::capi::BuildError AsFFI() const;
    inline static campion::machine_scheduling::BuildError FromFFI(campion::machine_scheduling::capi::BuildError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_machine_scheduling_BuildError_D_HPP
