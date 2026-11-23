#ifndef CAMPION_graph_FormulaError_D_HPP
#define CAMPION_graph_FormulaError_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    enum FormulaError {
      FormulaError_UnknownVariable = 0,
      FormulaError_LiteralCounts = 1,
      FormulaError_TooManyVariables = 2,
      FormulaError_TooManyClauses = 3,
      FormulaError_Layout = 4,
      FormulaError_ClauseLength = 5,
      FormulaError_Panic = 6,
    };

    typedef struct FormulaError_option {union { FormulaError ok; }; bool is_ok; } FormulaError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `TwoSatFormula::create`, `TwoSatFormula::read` or `two_sat` returned no result.
 */
class FormulaError {
public:
    enum Value {
        /**
         * A literal is 0 or names a variable beyond the variable count.
         */
        UnknownVariable = 0,
        /**
         * `firsts` and `seconds` have different lengths.
         */
        LiteralCounts = 1,
        /**
         * There are more than 2^31 - 1 variables.
         */
        TooManyVariables = 2,
        /**
         * There are more than 2^30 - 1 clauses.
         */
        TooManyClauses = 3,
        /**
         * The file does not have the layout of a DIMACS `p cnf` file.
         */
        Layout = 4,
        /**
         * A clause of the file has no literal or more than two.
         */
        ClauseLength = 5,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 6,
    };

    FormulaError(): value(Value::UnknownVariable) {}

    // Implicit conversions between enum and ::Value
    constexpr FormulaError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::FormulaError AsFFI() const;
    inline static campion::graph::FormulaError FromFFI(campion::graph::capi::FormulaError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_FormulaError_D_HPP
