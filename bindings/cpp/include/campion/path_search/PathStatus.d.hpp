#ifndef CAMPION_path_search_PathStatus_D_HPP
#define CAMPION_path_search_PathStatus_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {
    enum PathStatus {
      PathStatus_Optimal = 0,
      PathStatus_NegativeCycle = 1,
      PathStatus_Cycle = 2,
    };

    typedef struct PathStatus_option {union { PathStatus ok; }; bool is_ok; } PathStatus_option;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * How a solve that gives paths or a cycle ended.
 */
class PathStatus {
public:
    enum Value {
        /**
         * The outcome holds the paths, which are shortest, or longest, up to rounding
         * on `double`.
         */
        Optimal = 0,
        /**
         * The source reaches a cycle of negative total weight, or, for an all-pairs
         * solve, the graph has one, and the outcome holds it. Only Bellman-Ford and the
         * all-pairs solves end so.
         */
        NegativeCycle = 1,
        /**
         * The edges of finite weight close a cycle, so the graph has no topological
         * order, and the outcome holds that cycle. Only the DAG solves end so.
         */
        Cycle = 2,
    };

    PathStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr PathStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::path_search::capi::PathStatus AsFFI() const;
    inline static campion::path_search::PathStatus FromFFI(campion::path_search::capi::PathStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_path_search_PathStatus_D_HPP
