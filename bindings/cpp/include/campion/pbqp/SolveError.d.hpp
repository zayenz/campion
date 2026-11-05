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
      SolveError_Panic = 2,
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
         * Campion panicked, which is a bug. Discard this graph.
         */
        Panic = 2,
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
