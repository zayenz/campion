#ifndef CAMPION_graph_SccError_D_HPP
#define CAMPION_graph_SccError_D_HPP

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
    enum SccError {
      SccError_Panic = 0,
    };

    typedef struct SccError_option {union { SccError ok; }; bool is_ok; } SccError_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * Why an SCC solve or `condensation` returned no result. Every digraph has
 * strongly connected components, so only a bug can cause this.
 */
class SccError {
public:
    enum Value {
        /**
         * Campion panicked, which is a bug. A workspace's results have no meaning
         * until its next solve.
         */
        Panic = 0,
    };

    SccError(): value(Value::Panic) {}

    // Implicit conversions between enum and ::Value
    constexpr SccError(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::SccError AsFFI() const;
    inline static campion::graph::SccError FromFFI(campion::graph::capi::SccError c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_SccError_D_HPP
