#ifndef CAMPION_graph_SidesError_D_HPP
#define CAMPION_graph_SidesError_D_HPP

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
    enum SidesError {
      SidesError_FlagCount = 0,
      SidesError_EdgeInsideSide = 1,
      SidesError_Panic = 2,
    };

    typedef struct SidesError_option {union { SidesError ok; }; bool is_ok; } SidesError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `MatchingWorkspace::maximum_bipartite_matching` refused its sides. The
 * workspace keeps its previous result, except after `Panic`.
 */
class SidesError {
public:
    enum Value {
        /**
         * `is_right` does not have one flag per node.
         */
        FlagCount = 0,
        /**
         * An edge other than a self-loop has both ends on one side.
         */
        EdgeInsideSide = 1,
        /**
         * Campion panicked, which is a bug. The workspace's results have no
         * meaning until its next solve.
         */
        Panic = 2,
    };

    SidesError(): value(Value::FlagCount) {}

    // Implicit conversions between enum and ::Value
    constexpr SidesError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::SidesError AsFFI() const;
    inline static campion::graph::SidesError FromFFI(campion::graph::capi::SidesError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_SidesError_D_HPP
