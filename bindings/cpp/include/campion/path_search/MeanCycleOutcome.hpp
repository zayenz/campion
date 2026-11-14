#ifndef CAMPION_path_search_MeanCycleOutcome_HPP
#define CAMPION_path_search_MeanCycleOutcome_HPP

#include "MeanCycleOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CycleStatus.hpp"


namespace campion::path_search {
namespace capi {
    extern "C" {

    campion::path_search::capi::CycleStatus campion_path_search_MeanCycleOutcome_status(const campion::path_search::capi::MeanCycleOutcome* self);

    int64_t campion_path_search_MeanCycleOutcome_weight(const campion::path_search::capi::MeanCycleOutcome* self);

    uint32_t campion_path_search_MeanCycleOutcome_arcs(const campion::path_search::capi::MeanCycleOutcome* self);

    uint32_t campion_path_search_MeanCycleOutcome_cycle_start(const campion::path_search::capi::MeanCycleOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_MeanCycleOutcome_cycle_edges(const campion::path_search::capi::MeanCycleOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_MeanCycleOutcome_potentials(const campion::path_search::capi::MeanCycleOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_MeanCycleOutcome_order(const campion::path_search::capi::MeanCycleOutcome* self);

    void campion_path_search_MeanCycleOutcome_destroy(MeanCycleOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::path_search::CycleStatus campion::path_search::MeanCycleOutcome::status() const {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_status(this->AsFFI());
    return campion::path_search::CycleStatus::FromFFI(result);
}

inline int64_t campion::path_search::MeanCycleOutcome::weight() const {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_weight(this->AsFFI());
    return result;
}

inline uint32_t campion::path_search::MeanCycleOutcome::arcs() const {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_arcs(this->AsFFI());
    return result;
}

inline uint32_t campion::path_search::MeanCycleOutcome::cycle_start() const {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_cycle_start(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::MeanCycleOutcome::cycle_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_cycle_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::MeanCycleOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::path_search::MeanCycleOutcome::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_MeanCycleOutcome_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::MeanCycleOutcome* campion::path_search::MeanCycleOutcome::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::MeanCycleOutcome*>(this);
}

inline campion::path_search::capi::MeanCycleOutcome* campion::path_search::MeanCycleOutcome::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::MeanCycleOutcome*>(this);
}

inline const campion::path_search::MeanCycleOutcome* campion::path_search::MeanCycleOutcome::FromFFI(const campion::path_search::capi::MeanCycleOutcome* ptr) {
    return reinterpret_cast<const campion::path_search::MeanCycleOutcome*>(ptr);
}

inline campion::path_search::MeanCycleOutcome* campion::path_search::MeanCycleOutcome::FromFFI(campion::path_search::capi::MeanCycleOutcome* ptr) {
    return reinterpret_cast<campion::path_search::MeanCycleOutcome*>(ptr);
}

inline void campion::path_search::MeanCycleOutcome::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_MeanCycleOutcome_destroy(reinterpret_cast<campion::path_search::capi::MeanCycleOutcome*>(ptr));
}


#endif // CAMPION_path_search_MeanCycleOutcome_HPP
