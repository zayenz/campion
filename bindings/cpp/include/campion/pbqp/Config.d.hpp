#ifndef CAMPION_pbqp_Config_D_HPP
#define CAMPION_pbqp_Config_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::pbqp {
namespace capi {
    enum Config {
      Config_BruteForce = 0,
    };

    typedef struct Config_option {union { Config ok; }; bool is_ok; } Config_option;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * The solver `solve` runs.
 *
 * `solve(graph, config, time_limit)` takes a limit in seconds, or
 * `std::nullopt` for none. Reaching the limit gives a result with the
 * status `Feasible` or `Unknown`.
 */
class Config {
public:
    enum Value {
        /**
         * The brute-force solver, a preview algorithm whose API may change.
         */
        BruteForce = 0,
    };

    Config(): value(Value::BruteForce) {}

    // Implicit conversions between enum and ::Value
    constexpr Config(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::pbqp::capi::Config AsFFI() const;
    inline static campion::pbqp::Config FromFFI(campion::pbqp::capi::Config c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_pbqp_Config_D_HPP
