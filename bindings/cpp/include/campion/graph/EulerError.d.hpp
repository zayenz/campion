#ifndef CAMPION_graph_EulerError_D_HPP
#define CAMPION_graph_EulerError_D_HPP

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
    enum EulerError {
      EulerError_Panic = 0,
    };

    typedef struct EulerError_option {union { EulerError ok; }; bool is_ok; } EulerError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `euler_trail` returned no result. Every graph has one, so only a bug can cause
 * this.
 */
class EulerError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 0,
    };

    EulerError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr EulerError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::EulerError AsFFI() const;
    inline static campion::graph::EulerError FromFFI(campion::graph::capi::EulerError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_EulerError_D_HPP
