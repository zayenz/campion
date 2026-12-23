#ifndef CAMPION_machine_scheduling_IntervalPartition_HPP
#define CAMPION_machine_scheduling_IntervalPartition_HPP

#include "IntervalPartition.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_IntervalPartition_machines(const campion::machine_scheduling::capi::IntervalPartition* self);

    size_t campion_machine_scheduling_IntervalPartition_machine_count(const campion::machine_scheduling::capi::IntervalPartition* self);

    typedef struct campion_machine_scheduling_IntervalPartition_point_result {union {int64_t ok; }; bool is_ok;} campion_machine_scheduling_IntervalPartition_point_result;
    campion_machine_scheduling_IntervalPartition_point_result campion_machine_scheduling_IntervalPartition_point(const campion::machine_scheduling::capi::IntervalPartition* self);

    void campion_machine_scheduling_IntervalPartition_destroy(IntervalPartition* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::machine_scheduling::IntervalPartition::machines() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalPartition_machines(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline size_t campion::machine_scheduling::IntervalPartition::machine_count() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalPartition_machine_count(this->AsFFI());
    return result;
}

inline std::optional<int64_t> campion::machine_scheduling::IntervalPartition::point() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_IntervalPartition_point(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline const campion::machine_scheduling::capi::IntervalPartition* campion::machine_scheduling::IntervalPartition::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::IntervalPartition*>(this);
}

inline campion::machine_scheduling::capi::IntervalPartition* campion::machine_scheduling::IntervalPartition::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::IntervalPartition*>(this);
}

inline const campion::machine_scheduling::IntervalPartition* campion::machine_scheduling::IntervalPartition::FromFFI(const campion::machine_scheduling::capi::IntervalPartition* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::IntervalPartition*>(ptr);
}

inline campion::machine_scheduling::IntervalPartition* campion::machine_scheduling::IntervalPartition::FromFFI(campion::machine_scheduling::capi::IntervalPartition* ptr) {
    return reinterpret_cast<campion::machine_scheduling::IntervalPartition*>(ptr);
}

inline void campion::machine_scheduling::IntervalPartition::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_IntervalPartition_destroy(reinterpret_cast<campion::machine_scheduling::capi::IntervalPartition*>(ptr));
}


#endif // CAMPION_machine_scheduling_IntervalPartition_HPP
