#ifndef CAMPION_graph_PerfectMatchingStatus_D_HPP
#define CAMPION_graph_PerfectMatchingStatus_D_HPP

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
    enum PerfectMatchingStatus {
      PerfectMatchingStatus_Optimal = 0,
      PerfectMatchingStatus_Infeasible = 1,
    };

    typedef struct PerfectMatchingStatus_option {union { PerfectMatchingStatus ok; }; bool is_ok; } PerfectMatchingStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * How a minimum weight perfect matching ended.
 */
class PerfectMatchingStatus {
public:
    enum Value {
        /**
         * The outcome holds a perfect matching of least weight, up to rounding on
         * `double`.
         */
        Optimal = 0,
        /**
         * No matching of the finite edges covers every node, and the outcome holds a
         * Gallai-Edmonds set that proves it.
         */
        Infeasible = 1,
    };

    PerfectMatchingStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr PerfectMatchingStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::PerfectMatchingStatus AsFFI() const;
    inline static campion::graph::PerfectMatchingStatus FromFFI(campion::graph::capi::PerfectMatchingStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_PerfectMatchingStatus_D_HPP
