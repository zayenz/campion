#ifndef CAMPION_path_search_QueryStatus_HPP
#define CAMPION_path_search_QueryStatus_HPP

#include "QueryStatus.d.hpp"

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

inline campion::path_search::capi::QueryStatus campion::path_search::QueryStatus::AsFFI() const {
    return static_cast<campion::path_search::capi::QueryStatus>(value);
}

inline campion::path_search::QueryStatus campion::path_search::QueryStatus::FromFFI(campion::path_search::capi::QueryStatus c_enum) {
    switch (c_enum) {
        case campion::path_search::capi::QueryStatus_Reached:
        case campion::path_search::capi::QueryStatus_Unreachable:
            return static_cast<campion::path_search::QueryStatus::Value>(c_enum);
        default:
            std::abort();
    }
}
#endif // CAMPION_path_search_QueryStatus_HPP
