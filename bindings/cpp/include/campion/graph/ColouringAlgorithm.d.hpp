#ifndef CAMPION_graph_ColouringAlgorithm_D_HPP
#define CAMPION_graph_ColouringAlgorithm_D_HPP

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
    enum ColouringAlgorithm {
      ColouringAlgorithm_Dsatur = 0,
      ColouringAlgorithm_LargestFirst = 1,
      ColouringAlgorithm_SmallestLast = 2,
      ColouringAlgorithm_Rlf = 3,
    };

    typedef struct ColouringAlgorithm_option {union { ColouringAlgorithm ok; }; bool is_ok; } ColouringAlgorithm_option;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A greedy colouring heuristic.
 */
class ColouringAlgorithm {
public:
    enum Value {
        /**
         * Brélaz's DSATUR, which colours next the node whose neighbours have the most
         * distinct colours.
         */
        Dsatur = 0,
        /**
         * Welsh and Powell's order, by falling degree.
         */
        LargestFirst = 1,
        /**
         * Matula and Beck's order, the reverse of the degeneracy order.
         */
        SmallestLast = 2,
        /**
         * Leighton's recursive largest first, one colour at a time.
         */
        Rlf = 3,
    };

    ColouringAlgorithm(): value(Value::Dsatur) {}

    // Implicit conversions between enum and ::Value
    constexpr ColouringAlgorithm(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::graph::capi::ColouringAlgorithm AsFFI() const;
    inline static campion::graph::ColouringAlgorithm FromFFI(campion::graph::capi::ColouringAlgorithm c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_graph_ColouringAlgorithm_D_HPP
