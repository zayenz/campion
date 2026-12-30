#ifndef CAMPION_graph_PlanarityError_D_HPP
#define CAMPION_graph_PlanarityError_D_HPP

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
    enum PlanarityError {
      PlanarityError_Panic = 0,
    };

    typedef struct PlanarityError_option {union { PlanarityError ok; }; bool is_ok; } PlanarityError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `planarity` or `is_planar` returned no result. Every graph has one, so only a
 * bug can cause this.
 */
class PlanarityError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 0,
    };

    PlanarityError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr PlanarityError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::PlanarityError AsFFI() const;
    inline static campion::graph::PlanarityError FromFFI(campion::graph::capi::PlanarityError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_PlanarityError_D_HPP
