#ifndef CAMPION_path_search_RatioCycleOutcome_HPP
#define CAMPION_path_search_RatioCycleOutcome_HPP

#include "RatioCycleOutcome.d.hpp"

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

    campion::path_search::capi::CycleStatus campion_path_search_RatioCycleOutcome_status(const campion::path_search::capi::RatioCycleOutcome* self);

    int64_t campion_path_search_RatioCycleOutcome_weight(const campion::path_search::capi::RatioCycleOutcome* self);

    int64_t campion_path_search_RatioCycleOutcome_time(const campion::path_search::capi::RatioCycleOutcome* self);

    uint32_t campion_path_search_RatioCycleOutcome_cycle_start(const campion::path_search::capi::RatioCycleOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_RatioCycleOutcome_cycle_edges(const campion::path_search::capi::RatioCycleOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_path_search_RatioCycleOutcome_potentials(const campion::path_search::capi::RatioCycleOutcome* self);

    campion::diplomat::capi::DiplomatU32View campion_path_search_RatioCycleOutcome_order(const campion::path_search::capi::RatioCycleOutcome* self);

    void campion_path_search_RatioCycleOutcome_destroy(RatioCycleOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::path_search::CycleStatus campion::path_search::RatioCycleOutcome::status() const {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_status(this->AsFFI());
    return campion::path_search::CycleStatus::FromFFI(result);
}

inline int64_t campion::path_search::RatioCycleOutcome::weight() const {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_weight(this->AsFFI());
    return result;
}

inline int64_t campion::path_search::RatioCycleOutcome::time() const {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_time(this->AsFFI());
    return result;
}

inline uint32_t campion::path_search::RatioCycleOutcome::cycle_start() const {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_cycle_start(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const uint32_t> campion::path_search::RatioCycleOutcome::cycle_edges() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_cycle_edges(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::path_search::RatioCycleOutcome::potentials() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_potentials(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const uint32_t> campion::path_search::RatioCycleOutcome::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::path_search::capi::campion_path_search_RatioCycleOutcome_order(this->AsFFI());
    return campion::diplomat::span<const uint32_t>(result.data, result.len);
}

inline const campion::path_search::capi::RatioCycleOutcome* campion::path_search::RatioCycleOutcome::AsFFI() const {
    return reinterpret_cast<const campion::path_search::capi::RatioCycleOutcome*>(this);
}

inline campion::path_search::capi::RatioCycleOutcome* campion::path_search::RatioCycleOutcome::AsFFI() {
    return reinterpret_cast<campion::path_search::capi::RatioCycleOutcome*>(this);
}

inline const campion::path_search::RatioCycleOutcome* campion::path_search::RatioCycleOutcome::FromFFI(const campion::path_search::capi::RatioCycleOutcome* ptr) {
    return reinterpret_cast<const campion::path_search::RatioCycleOutcome*>(ptr);
}

inline campion::path_search::RatioCycleOutcome* campion::path_search::RatioCycleOutcome::FromFFI(campion::path_search::capi::RatioCycleOutcome* ptr) {
    return reinterpret_cast<campion::path_search::RatioCycleOutcome*>(ptr);
}

inline void campion::path_search::RatioCycleOutcome::operator delete(void* ptr) {
    campion::path_search::capi::campion_path_search_RatioCycleOutcome_destroy(reinterpret_cast<campion::path_search::capi::RatioCycleOutcome*>(ptr));
}


#endif // CAMPION_path_search_RatioCycleOutcome_HPP
