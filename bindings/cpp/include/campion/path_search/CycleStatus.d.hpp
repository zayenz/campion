#ifndef CAMPION_path_search_CycleStatus_D_HPP
#define CAMPION_path_search_CycleStatus_D_HPP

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
    enum CycleStatus {
      CycleStatus_Optimal = 0,
      CycleStatus_Infeasible = 1,
    };

    typedef struct CycleStatus_option {union { CycleStatus ok; }; bool is_ok; } CycleStatus_option;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * How a minimum mean or minimum ratio cycle solve ended.
 */
class CycleStatus {
public:
    enum Value {
        /**
         * The outcome holds a cycle of least value and the potentials that prove it.
         */
        Optimal = 0,
        /**
         * The digraph has no cycle of edges of finite weight, and the outcome holds a
         * topological order that shows it.
         */
        Infeasible = 1,
    };

    CycleStatus(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr CycleStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::path_search::capi::CycleStatus AsFFI() const;
    inline static campion::path_search::CycleStatus FromFFI(campion::path_search::capi::CycleStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_path_search_CycleStatus_D_HPP
