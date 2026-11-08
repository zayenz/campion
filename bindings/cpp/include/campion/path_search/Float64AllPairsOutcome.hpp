#ifndef CAMPION_path_search_Float64AllPairsOutcome_HPP
#define CAMPION_path_search_Float64AllPairsOutcome_HPP

#include "Float64AllPairsOutcome.d.hpp"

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

    campion::path_search::capi::PathStatus campion_path_search_Float64AllPairsOutcome_status(const campion::path_search::capi::Float64AllPairsOutcome* self);

    campion::diplomat::capi::DiplomatF64View campion_path_search_Float64AllPairsOutcome_distances(const campion::path_search::capi::Float64AllPairsOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_Float64AllPairsOutcome_parents(const campion::path_search::capi::Float64AllPairsOutcome* self);

    uint32_t campion_path_search_Float64AllPairsOutcome_cycle_start(const campion::path_search::capi::Float64AllPairsOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_Float64AllPairsOutcome_cycle_edges(const campion::path_search::capi::Float64AllPairsOutcome* self);

    void campion_path_search_Float64AllPairsOutcome_destroy(Float64AllPairsOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::path_search::PathStatus campion::path_search::Float64AllPairsOutcome::status() const {
    auto result = campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_status(this->AsFFI());
    return campion::path_search::PathStatus::FromFFI(result);
}

inline campion::diplomat::span<const double> campion::path_search::Float64AllPairsOutcome::distances() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_distances(this->AsFFI());
    return campion::diplomat::span<const double>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::Float64AllPairsOutcome::parents() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_parents(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline uint32_t campion::path_search::Float64AllPairsOutcome::cycle_start() const {
    auto result = campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_cycle_start(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::Float64AllPairsOutcome::cycle_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_cycle_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::Float64AllPairsOutcome* campion::path_search::Float64AllPairsOutcome::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::Float64AllPairsOutcome*>(this);
}

inline campion::path_search::capi::Float64AllPairsOutcome* campion::path_search::Float64AllPairsOutcome::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::Float64AllPairsOutcome*>(this);
}

inline const campion::path_search::Float64AllPairsOutcome* campion::path_search::Float64AllPairsOutcome::FromFFI(const campion::path_search::capi::Float64AllPairsOutcome* ptr) {
    return reinterpret_cast<const campion::path_search::Float64AllPairsOutcome*>(ptr);
}

inline campion::path_search::Float64AllPairsOutcome* campion::path_search::Float64AllPairsOutcome::FromFFI(campion::path_search::capi::Float64AllPairsOutcome* ptr) {
    return reinterpret_cast<campion::path_search::Float64AllPairsOutcome*>(ptr);
}

inline void campion::path_search::Float64AllPairsOutcome::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_Float64AllPairsOutcome_destroy(reinterpret_cast<campion::path_search::capi::Float64AllPairsOutcome*>(ptr));
}


#endif // CAMPION_path_search_Float64AllPairsOutcome_HPP
