#ifndef CAMPION_project_scheduling_StnOutcome_HPP
#define CAMPION_project_scheduling_StnOutcome_HPP

#include "StnOutcome.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "StnStatus.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    campion::project_scheduling::capi::StnStatus campion_project_scheduling_StnOutcome_status(const campion::project_scheduling::capi::StnOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_StnOutcome_earliest_starts(const campion::project_scheduling::capi::StnOutcome* self);

    int64_t campion_project_scheduling_StnOutcome_start_sum(const campion::project_scheduling::capi::StnOutcome* self);

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_StnOutcome_minimal_network(const campion::project_scheduling::capi::StnOutcome* self);

    campion::diplomat::capi::DiplomatUsizeView campion_project_scheduling_StnOutcome_cycle(const campion::project_scheduling::capi::StnOutcome* self);

    void campion_project_scheduling_StnOutcome_destroy(StnOutcome* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::project_scheduling::StnStatus campion::project_scheduling::StnOutcome::status() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_status(this->AsFFI());
    return campion::project_scheduling::StnStatus::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::project_scheduling::StnOutcome::earliest_starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_earliest_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::project_scheduling::StnOutcome::start_sum() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_start_sum(this->AsFFI());
    return result;
}

inline campion::diplomat::span<const int64_t> campion::project_scheduling::StnOutcome::minimal_network() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_minimal_network(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline campion::diplomat::span<const size_t> campion::project_scheduling::StnOutcome::cycle() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_cycle(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::project_scheduling::capi::StnOutcome* campion::project_scheduling::StnOutcome::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::StnOutcome*>(this);
}

inline campion::project_scheduling::capi::StnOutcome* campion::project_scheduling::StnOutcome::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::StnOutcome*>(this);
}

inline const campion::project_scheduling::StnOutcome* campion::project_scheduling::StnOutcome::FromFFI(const campion::project_scheduling::capi::StnOutcome* ptr) {
    return reinterpret_cast<const campion::project_scheduling::StnOutcome*>(ptr);
}

inline campion::project_scheduling::StnOutcome* campion::project_scheduling::StnOutcome::FromFFI(campion::project_scheduling::capi::StnOutcome* ptr) {
    return reinterpret_cast<campion::project_scheduling::StnOutcome*>(ptr);
}

inline void campion::project_scheduling::StnOutcome::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_StnOutcome_destroy(reinterpret_cast<campion::project_scheduling::capi::StnOutcome*>(ptr));
}


#endif // CAMPION_project_scheduling_StnOutcome_HPP
