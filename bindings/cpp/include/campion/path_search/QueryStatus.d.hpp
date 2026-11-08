#ifndef CAMPION_path_search_QueryStatus_D_HPP
#define CAMPION_path_search_QueryStatus_D_HPP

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
    enum QueryStatus {
      QueryStatus_Reached = 0,
      QueryStatus_Unreachable = 1,
    };

    typedef struct QueryStatus_option {union { QueryStatus ok; }; bool is_ok; } QueryStatus_option;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * How a query of a contraction hierarchy ended.
 */
class QueryStatus {
public:
    enum Value {
        /**
         * The source reaches the target, and the workspace holds a shortest path.
         */
        Reached = 0,
        /**
         * The source cannot reach the target.
         */
        Unreachable = 1,
    };

    QueryStatus(): value(Value::Reached) {}

    // Implicit conversions between enum and ::Value
    constexpr QueryStatus(Value v) : value(v) {}
    constexpr operator Value() const { return value; }
    // Prevent usage as boolean value
    explicit operator bool() const = delete;

    inline campion::path_search::capi::QueryStatus AsFFI() const;
    inline static campion::path_search::QueryStatus FromFFI(campion::path_search::capi::QueryStatus c_enum);
private:
    Value value;
};

} // namespace
#endif // CAMPION_path_search_QueryStatus_D_HPP
