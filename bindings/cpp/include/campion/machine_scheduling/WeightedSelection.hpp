#ifndef CAMPION_machine_scheduling_WeightedSelection_HPP
#define CAMPION_machine_scheduling_WeightedSelection_HPP

#include "WeightedSelection.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_WeightedSelection_intervals(const campion::machine_scheduling::capi::WeightedSelection* self);

    int64_t campion_machine_scheduling_WeightedSelection_value(const campion::machine_scheduling::capi::WeightedSelection* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_WeightedSelection_point_times(const campion::machine_scheduling::capi::WeightedSelection* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_WeightedSelection_point_weights(const campion::machine_scheduling::capi::WeightedSelection* self);

    void campion_machine_scheduling_WeightedSelection_destroy(WeightedSelection* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::machine_scheduling::WeightedSelection::intervals() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_WeightedSelection_intervals(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline int64_t campion::machine_scheduling::WeightedSelection::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_WeightedSelection_value(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::WeightedSelection::point_times() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_WeightedSelection_point_times(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::WeightedSelection::point_weights() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_WeightedSelection_point_weights(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::machine_scheduling::capi::WeightedSelection* campion::machine_scheduling::WeightedSelection::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::WeightedSelection*>(this);
}

inline campion::machine_scheduling::capi::WeightedSelection* campion::machine_scheduling::WeightedSelection::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::WeightedSelection*>(this);
}

inline const campion::machine_scheduling::WeightedSelection* campion::machine_scheduling::WeightedSelection::FromFFI(const campion::machine_scheduling::capi::WeightedSelection* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::WeightedSelection*>(ptr);
}

inline campion::machine_scheduling::WeightedSelection* campion::machine_scheduling::WeightedSelection::FromFFI(campion::machine_scheduling::capi::WeightedSelection* ptr) {
    return reinterpret_cast<campion::machine_scheduling::WeightedSelection*>(ptr);
}

inline void campion::machine_scheduling::WeightedSelection::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_WeightedSelection_destroy(reinterpret_cast<campion::machine_scheduling::capi::WeightedSelection*>(ptr));
}


#endif // CAMPION_machine_scheduling_WeightedSelection_HPP
