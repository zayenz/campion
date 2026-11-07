#ifndef CAMPION_graph_AssignmentStatus_D_HPP
#define CAMPION_graph_AssignmentStatus_D_HPP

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
    enum AssignmentStatus {
      AssignmentStatus_Optimal = 0,
      AssignmentStatus_Infeasible = 1,
    };

    typedef struct AssignmentStatus_option {union { AssignmentStatus ok; }; bool is_ok; } AssignmentStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * How a minimum assignment ended.
 */
class AssignmentStatus {
public:
    enum Value {
        /**
         * The outcome holds an assignment of least cost, up to rounding on `double`.
         */
        Optimal = 0,
        /**
         * No assignment covers the smaller side, and the outcome holds a Hall
         * violator.
         */
        Infeasible = 1,
    };

    AssignmentStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr AssignmentStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::AssignmentStatus AsFFI() const;
    inline static campion::graph::AssignmentStatus FromFFI(campion::graph::capi::AssignmentStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_AssignmentStatus_D_HPP
