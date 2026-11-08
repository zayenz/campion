#ifndef CAMPION_path_search_Float64LongestPathsOutcome_HPP
#define CAMPION_path_search_Float64LongestPathsOutcome_HPP

#include "Float64LongestPathsOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "PathStatus.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::path_search::capi::PathStatus campion_path_search_Float64LongestPathsOutcome_status(const campion::path_search::capi::Float64LongestPathsOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_path_search_Float64LongestPathsOutcome_lengths(const campion::path_search::capi::Float64LongestPathsOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_Float64LongestPathsOutcome_parents(const campion::path_search::capi::Float64LongestPathsOutcome* self);

    uint32_t campion_path_search_Float64LongestPathsOutcome_cycle_start(const campion::path_search::capi::Float64LongestPathsOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_Float64LongestPathsOutcome_cycle_edges(const campion::path_search::capi::Float64LongestPathsOutcome* self);

    void campion_path_search_Float64LongestPathsOutcome_destroy(Float64LongestPathsOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::path_search::PathStatus campion::path_search::Float64LongestPathsOutcome::status() const {
    auto result = campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_status(this->AsFFI());
    return campion::path_search::PathStatus::FromFFI(result);
}

inline campion::diplomat::span<const double> campion::path_search::Float64LongestPathsOutcome::lengths() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_lengths(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::Float64LongestPathsOutcome::parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_parents(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline uint32_t campion::path_search::Float64LongestPathsOutcome::cycle_start() const {
    auto result = campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_cycle_start(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::Float64LongestPathsOutcome::cycle_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_cycle_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::Float64LongestPathsOutcome* campion::path_search::Float64LongestPathsOutcome::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::Float64LongestPathsOutcome*>(this);
}

inline campion::path_search::capi::Float64LongestPathsOutcome* campion::path_search::Float64LongestPathsOutcome::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::Float64LongestPathsOutcome*>(this);
}

inline const campion::path_search::Float64LongestPathsOutcome* campion::path_search::Float64LongestPathsOutcome::FromFFI(const campion::path_search::capi::Float64LongestPathsOutcome* ptr) {
    return reinterpret_cast<const campion::path_search::Float64LongestPathsOutcome*>(ptr);
}

inline campion::path_search::Float64LongestPathsOutcome* campion::path_search::Float64LongestPathsOutcome::FromFFI(campion::path_search::capi::Float64LongestPathsOutcome* ptr) {
    return reinterpret_cast<campion::path_search::Float64LongestPathsOutcome*>(ptr);
}

inline void campion::path_search::Float64LongestPathsOutcome::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_Float64LongestPathsOutcome_destroy(reinterpret_cast<campion::path_search::capi::Float64LongestPathsOutcome*>(ptr));
}


#endif // CAMPION_path_search_Float64LongestPathsOutcome_HPP
