#ifndef CAMPION_path_search_Float64ShortestPathsOutcome_HPP
#define CAMPION_path_search_Float64ShortestPathsOutcome_HPP

#include "Float64ShortestPathsOutcome.d.hpp"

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

    campion::path_search::capi::PathStatus campion_path_search_Float64ShortestPathsOutcome_status(const campion::path_search::capi::Float64ShortestPathsOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_path_search_Float64ShortestPathsOutcome_distances(const campion::path_search::capi::Float64ShortestPathsOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_Float64ShortestPathsOutcome_parents(const campion::path_search::capi::Float64ShortestPathsOutcome* self);

    uint32_t campion_path_search_Float64ShortestPathsOutcome_cycle_start(const campion::path_search::capi::Float64ShortestPathsOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_Float64ShortestPathsOutcome_cycle_edges(const campion::path_search::capi::Float64ShortestPathsOutcome* self);

    void campion_path_search_Float64ShortestPathsOutcome_destroy(Float64ShortestPathsOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::path_search::PathStatus campion::path_search::Float64ShortestPathsOutcome::status() const {
    auto result = campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_status(this->AsFFI());
    return campion::path_search::PathStatus::FromFFI(result);
}

inline campion::diplomat::span<const double> campion::path_search::Float64ShortestPathsOutcome::distances() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_distances(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::Float64ShortestPathsOutcome::parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_parents(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline uint32_t campion::path_search::Float64ShortestPathsOutcome::cycle_start() const {
    auto result = campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_cycle_start(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::Float64ShortestPathsOutcome::cycle_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_cycle_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::Float64ShortestPathsOutcome* campion::path_search::Float64ShortestPathsOutcome::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::Float64ShortestPathsOutcome*>(this);
}

inline campion::path_search::capi::Float64ShortestPathsOutcome* campion::path_search::Float64ShortestPathsOutcome::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::Float64ShortestPathsOutcome*>(this);
}

inline const campion::path_search::Float64ShortestPathsOutcome* campion::path_search::Float64ShortestPathsOutcome::FromFFI(const campion::path_search::capi::Float64ShortestPathsOutcome* ptr) {
    return reinterpret_cast<const campion::path_search::Float64ShortestPathsOutcome*>(ptr);
}

inline campion::path_search::Float64ShortestPathsOutcome* campion::path_search::Float64ShortestPathsOutcome::FromFFI(campion::path_search::capi::Float64ShortestPathsOutcome* ptr) {
    return reinterpret_cast<campion::path_search::Float64ShortestPathsOutcome*>(ptr);
}

inline void campion::path_search::Float64ShortestPathsOutcome::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_Float64ShortestPathsOutcome_destroy(reinterpret_cast<campion::path_search::capi::Float64ShortestPathsOutcome*>(ptr));
}


#endif // CAMPION_path_search_Float64ShortestPathsOutcome_HPP
