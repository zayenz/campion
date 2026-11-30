#ifndef CAMPION_pbqp_SolveError_D_HPP
#define CAMPION_pbqp_SolveError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {
    enum SolveError {
      SolveError_TooManyAssignments = 0,
      SolveError_InvalidTimeLimit = 1,
      SolveError_InvalidAssumption = 2,
      SolveError_InvalidWarmStart = 3,
      SolveError_WarmStartOutsideAssumption = 4,
      SolveError_InexactCosts = 5,
      SolveError_Io = 6,
      SolveError_SameProofFile = 7,
      SolveError_InvalidMoves = 8,
      SolveError_InvalidThreads = 9,
      SolveError_Panic = 10,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * Why `solve` returned no result.
 *
 * An infeasible graph or a reached time limit is a result and not an error.
 */
class SolveError {
public:
    enum Value {
        /**
         * The graph has too many assignments for the brute-force solver to
         * enumerate, so it did not search.
         */
        TooManyAssignments = 0,
        /**
         * The time limit is negative, not a number, or too large.
         */
        InvalidTimeLimit = 1,
        /**
         * An assumption names a node or option that the graph lacks.
         */
        InvalidAssumption = 2,
        /**
         * The warm start does not give every node one of its options, or
         * has an infinite cost.
         */
        InvalidWarmStart = 3,
        /**
         * The warm start breaks an assumption.
         */
        WarmStartOutsideAssumption = 4,
        /**
         * A proof was requested for `double` costs, which are not exact.
         */
        InexactCosts = 5,
        /**
         * A proof file could not be written, or its path is not valid UTF-8.
         */
        Io = 6,
        /**
         * The model and the proof were given the same file.
         */
        SameProofFile = 7,
        /**
         * A local-search seed has a budget of zero moves.
         */
        InvalidMoves = 8,
        /**
         * A parallel search was given zero threads.
         */
        InvalidThreads = 9,
        /**
         * Campion panicked, which is a bug. Discard this graph.
         */
        Panic = 10,
    };

    SolveError(): value(Value::TooManyAssignments) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::SolveError AsFFI() const;
    inline static campion::pbqp::SolveError FromFFI(campion::pbqp::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_SolveError_D_HPP
