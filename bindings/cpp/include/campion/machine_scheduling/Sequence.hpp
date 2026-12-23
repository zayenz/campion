#ifndef CAMPION_machine_scheduling_Sequence_HPP
#define CAMPION_machine_scheduling_Sequence_HPP

#include "Sequence.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Schedule.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_Sequence_order(const campion::machine_scheduling::capi::Sequence* self);

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_Sequence_schedule(const campion::machine_scheduling::capi::Sequence* self);

    int64_t campion_machine_scheduling_Sequence_value(const campion::machine_scheduling::capi::Sequence* self);

    void campion_machine_scheduling_Sequence_destroy(Sequence* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const size_t> campion::machine_scheduling::Sequence::order() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Sequence_order(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::Sequence::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Sequence_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline int64_t campion::machine_scheduling::Sequence::value() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_Sequence_value(this->AsFFI());
    return result;
}

inline const campion::machine_scheduling::capi::Sequence* campion::machine_scheduling::Sequence::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::Sequence*>(this);
}

inline campion::machine_scheduling::capi::Sequence* campion::machine_scheduling::Sequence::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::Sequence*>(this);
}

inline const campion::machine_scheduling::Sequence* campion::machine_scheduling::Sequence::FromFFI(const campion::machine_scheduling::capi::Sequence* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::Sequence*>(ptr);
}

inline campion::machine_scheduling::Sequence* campion::machine_scheduling::Sequence::FromFFI(campion::machine_scheduling::capi::Sequence* ptr) {
    return reinterpret_cast<campion::machine_scheduling::Sequence*>(ptr);
}

inline void campion::machine_scheduling::Sequence::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_Sequence_destroy(reinterpret_cast<campion::machine_scheduling::capi::Sequence*>(ptr));
}


#endif // CAMPION_machine_scheduling_Sequence_HPP
