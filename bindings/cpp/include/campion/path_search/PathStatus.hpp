#ifndef CAMPION_path_search_PathStatus_HPP
#define CAMPION_path_search_PathStatus_HPP

#include "PathStatus.d.hpp"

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

} // namespace capi
} // namespace

inline campion::path_search::capi::PathStatus campion::path_search::PathStatus::AsFFI() const {
    return static_cast<campion::path_search::capi::PathStatus>(value);
}

inline campion::path_search::PathStatus campion::path_search::PathStatus::FromFFI(campion::path_search::capi::PathStatus c_enum) {
    switch (c_enum) {
        case campion::path_search::capi::PathStatus_Optimal:
        case campion::path_search::capi::PathStatus_NegativeCycle:
        case campion::path_search::capi::PathStatus_Cycle:
            return static_cast<campion::path_search::PathStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_path_search_PathStatus_HPP
