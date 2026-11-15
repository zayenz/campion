#ifndef CAMPION_clique_SolveError_D_HPP
#define CAMPION_clique_SolveError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {
    enum SolveError {
      SolveError_InvalidTimeLimit = 0,
      SolveError_ComponentTooLarge = 1,
      SolveError_Panic = 2,
    };

    typedef struct SolveError_option {union { SolveError ok; }; bool is_ok; } SolveError_option;
} // namespace capi
} // namespace

namespace campion::clique {
/**
 * Why a solve returned no outcome. A reached limit is an outcome and not an error.
 */
class SolveError {
public:
    enum Value {
        /**
         * The time limit is negative, not a number, or too large.
         */
        InvalidTimeLimit = 0,
        /**
         * The kernel left a component with more nodes than the search takes. Only
         * maximum independent set and minimum vertex cover refuse so.
         */
        ComponentTooLarge = 1,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 2,
    };

    SolveError(): value(Value::InvalidTimeLimit) {}

    // Implicit conversions between enum and ::Value
    constexpr SolveError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clique::capi::SolveError AsFFI() const;
    inline static campion::clique::SolveError FromFFI(campion::clique::capi::SolveError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clique_SolveError_D_HPP
