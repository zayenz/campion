#ifndef CAMPION_graph_MatchingError_D_HPP
#define CAMPION_graph_MatchingError_D_HPP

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
    enum MatchingError {
      MatchingError_Panic = 0,
    };

    typedef struct MatchingError_option {union { MatchingError ok; }; bool is_ok; } MatchingError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why `GeneralMatchingWorkspace::maximum_matching` returned no matching. Every
 * graph has one, so only a bug can cause this.
 */
class MatchingError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug. The workspace's results have no
         * meaning until its next solve.
         */
        Panic = 0,
    };

    MatchingError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr MatchingError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::MatchingError AsFFI() const;
    inline static campion::graph::MatchingError FromFFI(campion::graph::capi::MatchingError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_MatchingError_D_HPP
