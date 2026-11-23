#ifndef CAMPION_graph_DominatorError_D_HPP
#define CAMPION_graph_DominatorError_D_HPP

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
    enum DominatorError {
      DominatorError_UnknownRoot = 0,
      DominatorError_Panic = 1,
    };

    typedef struct DominatorError_option {union { DominatorError ok; }; bool is_ok; } DominatorError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `dominator_tree` returned no tree.
 */
class DominatorError {
public:
    enum Value {
        /**
         * The root is not below the node count.
         */
        UnknownRoot = 0,
        /**
         * Campion panicked, which is a bug.
         */
        Panic = 1,
    };

    DominatorError(): value(Value::UnknownRoot) {}

    // Implicit conversions between enum and ::Value
    constexpr DominatorError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::DominatorError AsFFI() const;
    inline static campion::graph::DominatorError FromFFI(campion::graph::capi::DominatorError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_DominatorError_D_HPP
