#ifndef CAMPION_graph_FormulaError_HPP
#define CAMPION_graph_FormulaError_HPP

#include "FormulaError.d.hpp"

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

} // namespace capi
} // namespace

inline campion::graph::capi::FormulaError campion::graph::FormulaError::AsFFI() const {
    return static_cast<campion::graph::capi::FormulaError>(value);
}

inline campion::graph::FormulaError campion::graph::FormulaError::FromFFI(campion::graph::capi::FormulaError c_enum) {
    switch (c_enum) {
        case campion::graph::capi::FormulaError_UnknownVariable:
        case campion::graph::capi::FormulaError_LiteralCounts:
        case campion::graph::capi::FormulaError_TooManyVariables:
        case campion::graph::capi::FormulaError_TooManyClauses:
        case campion::graph::capi::FormulaError_Layout:
        case campion::graph::capi::FormulaError_ClauseLength:
        case campion::graph::capi::FormulaError_Panic:
            return static_cast<campion::graph::FormulaError::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_graph_FormulaError_HPP
