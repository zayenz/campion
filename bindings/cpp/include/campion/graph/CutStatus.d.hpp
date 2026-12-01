#ifndef CAMPION_graph_CutStatus_D_HPP
#define CAMPION_graph_CutStatus_D_HPP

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
    enum CutStatus {
      CutStatus_Optimal = 0,
      CutStatus_Infeasible = 1,
    };

    typedef struct CutStatus_option {union { CutStatus ok; }; bool is_ok; } CutStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * How a global minimum cut ended.
 */
class CutStatus {
public:
    enum Value {
        /**
         * The outcome holds a global minimum cut, up to rounding on `double`.
         */
        Optimal = 0,
        /**
         * Every cut crosses an infinite edge, and the outcome holds infinite edges
         * along which every node reaches every other.
         */
        Infeasible = 1,
    };

    CutStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr CutStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CutStatus AsFFI() const;
    inline static campion::graph::CutStatus FromFFI(campion::graph::capi::CutStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CutStatus_D_HPP
