#ifndef CAMPION_graph_CliqueError_D_HPP
#define CAMPION_graph_CliqueError_D_HPP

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
    enum CliqueError {
      CliqueError_Panic = 0,
    };

    typedef struct CliqueError_option {union { CliqueError ok; }; bool is_ok; } CliqueError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `maximal_cliques` returned no result. Every graph has one, so only a bug can
 * cause this.
 */
class CliqueError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 0,
    };

    CliqueError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr CliqueError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::CliqueError AsFFI() const;
    inline static campion::graph::CliqueError FromFFI(campion::graph::capi::CliqueError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_CliqueError_D_HPP
