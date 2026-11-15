#ifndef CAMPION_clique_Status_D_HPP
#define CAMPION_clique_Status_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::clique {
namespace capi {
    enum Status {
      Status_Optimal = 0,
      Status_Feasible = 1,
    };

    typedef struct Status_option {union { Status ok; }; bool is_ok; } Status_option;
} // namespace capi
} // namespace

namespace campion::clique {
/**
 * How a solve ended. These solvers always keep a set of nodes, so a solve is never
 * infeasible or unknown.
 */
class Status {
public:
    enum Value {
        /**
         * The solver proved that no set of nodes is better.
         */
        Optimal = 0,
        /**
         * A time or node limit stopped the search, and the outcome holds the best set so
         * far.
         */
        Feasible = 1,
    };

    Status(): value(Value::Optimal) {}

    // Implicit conversions between enum and ::Value
    constexpr Status(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::clique::capi::Status AsFFI() const;
    inline static campion::clique::Status FromFFI(campion::clique::capi::Status c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_clique_Status_D_HPP
