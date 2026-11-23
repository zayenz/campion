#ifndef CAMPION_graph_MeasureError_D_HPP
#define CAMPION_graph_MeasureError_D_HPP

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
    enum MeasureError {
      MeasureError_Panic = 0,
    };

    typedef struct MeasureError_option {union { MeasureError ok; }; bool is_ok; } MeasureError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `triangle_counts`, `clustering` or `truss_decomposition` returned no result.
 * Every graph has one, so only a bug can cause this.
 */
class MeasureError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 0,
    };

    MeasureError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr MeasureError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::MeasureError AsFFI() const;
    inline static campion::graph::MeasureError FromFFI(campion::graph::capi::MeasureError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_MeasureError_D_HPP
