#ifndef CAMPION_project_scheduling_SolveError_D_HPP
#define CAMPION_project_scheduling_SolveError_D_HPP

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
    enum SolveError {
      SolveError_Cyclic = 0,
      SolveError_DeadlineBelowDuration = 1,
      SolveError_TimeRange = 2,
      SolveError_StartSumOverflow = 3,
      SolveError_TooLarge = 4,
      SolveError_NotClassical = 5,
      SolveError_Panic = 6,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * Why a solve returned no result.
 */
class SolveError {
public:
    enum Value {
        /**
         * The precedences form a cycle. `cpm` refuses every cycle, and `stn` handles
         * them. The heuristics refuse a cycle, which classical lags allow only through
         * activities of duration zero.
         */
        Cyclic = 0,
        /**
         * The project's deadline is below its earliest duration.
         */
        DeadlineBelowDuration = 1,
        /**
         * The durations and lags are too large for a path search's range rule.
         */
        TimeRange = 2,
        /**
         * The earliest starts that `stn` finds add up to `INT64_MAX` or more.
         */
        StartSumOverflow = 3,
        /**
         * The project has too many activities or precedences, or its minimal network
         * does not fit in memory.
         */
        TooLarge = 4,
        /**
         * A precedence's lag is below the duration of its first activity, so the
         * project is not classical RCPSP, which the heuristics need. Every negative and
         * maximum lag is one of these.
         */
        NotClassical = 5,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 6,
    };

    SolveError(): value(Value::Cyclic) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::project_scheduling::capi::SolveError AsFFI() const;
    inline static campion::project_scheduling::SolveError FromFFI(campion::project_scheduling::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_project_scheduling_SolveError_D_HPP
