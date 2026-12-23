#ifndef CAMPION_machine_scheduling_SolveError_D_HPP
#define CAMPION_machine_scheduling_SolveError_D_HPP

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
    enum SolveError {
      SolveError_MachineEnvironment = 0,
      SolveError_NonIdenticalMachines = 1,
      SolveError_ReleaseDates = 2,
      SolveError_Precedences = 3,
      SolveError_NonPreemptive = 4,
      SolveError_Preemption = 5,
      SolveError_UnequalWeights = 6,
      SolveError_WrongObjective = 7,
      SolveError_TableTooLarge = 8,
      SolveError_MatrixTooLarge = 9,
      SolveError_CostRange = 10,
      SolveError_NonUnitWeight = 11,
      SolveError_LengthMismatch = 12,
      SolveError_NegativeProcessingTime = 13,
      SolveError_TimeRange = 14,
      SolveError_LatenessRange = 15,
      SolveError_InvalidTimeLimit = 16,
      SolveError_Panic = 17,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * Why a solve returned no result. The first eight name why an instance lies outside
 * the solver's α|β|γ class. A reached limit is a result and not an error.
 */
class SolveError {
public:
    enum Value {
        /**
         * The solver needs a single machine.
         */
        MachineEnvironment = 0,
        /**
         * The solver needs one or identical machines.
         */
        NonIdenticalMachines = 1,
        /**
         * The solver does not allow release dates.
         */
        ReleaseDates = 2,
        /**
         * The solver does not allow precedences.
         */
        Precedences = 3,
        /**
         * The solver needs preemption.
         */
        NonPreemptive = 4,
        /**
         * The solver does not allow preemption.
         */
        Preemption = 5,
        /**
         * The solver needs equal weights.
         */
        UnequalWeights = 6,
        /**
         * The solver minimises another objective than the instance's.
         */
        WrongObjective = 7,
        /**
         * Lawler and Moore's table would be too large.
         */
        TableTooLarge = 8,
        /**
         * The assignment's slot cost matrix would be too large.
         */
        MatrixTooLarge = 9,
        /**
         * A slot cost of the assignment is so large that the assignment could overflow.
         */
        CostRange = 10,
        /**
         * Activity selection needs every weight to be 1.
         */
        NonUnitWeight = 11,
        /**
         * A workspace's slices do not have one entry per job each.
         */
        LengthMismatch = 12,
        /**
         * A workspace's job has a negative processing time.
         */
        NegativeProcessingTime = 13,
        /**
         * The times are too large for Carlier's search, or Jackson's preemptive
         * schedule, to stay within `int64_t`.
         */
        TimeRange = 14,
        /**
         * A job's lateness in Jackson's preemptive schedule could leave the `int64_t`
         * range.
         */
        LatenessRange = 15,
        /**
         * The time limit is negative, not a number, or too large.
         */
        InvalidTimeLimit = 16,
        /**
         * Campion panicked, which is a bug. A workspace's answers have no meaning until
         * its next solve.
         */
        Panic = 17,
    };

    SolveError(): value(Value::MachineEnvironment) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::machine_scheduling::capi::SolveError AsFFI() const;
    inline static campion::machine_scheduling::SolveError FromFFI(campion::machine_scheduling::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_machine_scheduling_SolveError_D_HPP
