#ifndef CAMPION_machine_scheduling_ActivitySelection_HPP
#define CAMPION_machine_scheduling_ActivitySelection_HPP

#include "ActivitySelection.d.hpp"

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

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_ActivitySelection_intervals(const campion::machine_scheduling::capi::ActivitySelection* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_ActivitySelection_points(const campion::machine_scheduling::capi::ActivitySelection* self);

    void campion_machine_scheduling_ActivitySelection_destroy(ActivitySelection* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::machine_scheduling::ActivitySelection::intervals() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_ActivitySelection_intervals(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::ActivitySelection::points() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_ActivitySelection_points(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline const campion::machine_scheduling::capi::ActivitySelection* campion::machine_scheduling::ActivitySelection::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::ActivitySelection*>(this);
}

inline campion::machine_scheduling::capi::ActivitySelection* campion::machine_scheduling::ActivitySelection::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::ActivitySelection*>(this);
}

inline const campion::machine_scheduling::ActivitySelection* campion::machine_scheduling::ActivitySelection::FromFFI(const campion::machine_scheduling::capi::ActivitySelection* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::ActivitySelection*>(ptr);
}

inline campion::machine_scheduling::ActivitySelection* campion::machine_scheduling::ActivitySelection::FromFFI(campion::machine_scheduling::capi::ActivitySelection* ptr) {
    return reinterpret_cast<campion::machine_scheduling::ActivitySelection*>(ptr);
}

inline void campion::machine_scheduling::ActivitySelection::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_ActivitySelection_destroy(reinterpret_cast<campion::machine_scheduling::capi::ActivitySelection*>(ptr));
}


#endif // CAMPION_machine_scheduling_ActivitySelection_HPP
