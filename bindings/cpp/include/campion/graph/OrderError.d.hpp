#ifndef CAMPION_graph_OrderError_D_HPP
#define CAMPION_graph_OrderError_D_HPP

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
    enum OrderError {
      OrderError_Panic = 0,
    };

    typedef struct OrderError_option {union { OrderError ok; }; bool is_ok; } OrderError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `core_decomposition`, `greedy_colouring`, `recognise_chordal` or
 * `tree_decomposition` returned no result. Every graph has one, so only a bug can
 * cause this.
 */
class OrderError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 0,
    };

    OrderError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr OrderError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::OrderError AsFFI() const;
    inline static campion::graph::OrderError FromFFI(campion::graph::capi::OrderError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_OrderError_D_HPP
