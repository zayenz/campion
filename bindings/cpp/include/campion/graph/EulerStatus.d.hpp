#ifndef CAMPION_graph_EulerStatus_D_HPP
#define CAMPION_graph_EulerStatus_D_HPP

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
    enum EulerStatus {
      EulerStatus_Circuit = 0,
      EulerStatus_Trail = 1,
      EulerStatus_Unbalanced = 2,
      EulerStatus_Disconnected = 3,
    };

    typedef struct EulerStatus_option {union { EulerStatus ok; }; bool is_ok; } EulerStatus_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * What `euler_trail` found.
 */
class EulerStatus {
public:
    enum Value {
        /**
         * A trail that uses every edge once and ends where it starts.
         */
        Circuit = 0,
        /**
         * A trail that uses every edge once and ends elsewhere, because no circuit
         * exists.
         */
        Trail = 1,
        /**
         * The unbalanced nodes, whose imbalance adds up to more than two, so no trail
         * exists.
         */
        Unbalanced = 2,
        /**
         * Two nodes that both have an edge but lie in different weakly connected
         * components, so no trail exists.
         */
        Disconnected = 3,
    };

    EulerStatus(): value(Value::Circuit) {}

    // Implicit conversions between enum and ::Value
    constexpr EulerStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::EulerStatus AsFFI() const;
    inline static campion::graph::EulerStatus FromFFI(campion::graph::capi::EulerStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_EulerStatus_D_HPP
