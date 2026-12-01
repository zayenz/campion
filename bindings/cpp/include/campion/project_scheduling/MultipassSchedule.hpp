#ifndef CAMPION_project_scheduling_MultipassSchedule_HPP
#define CAMPION_project_scheduling_MultipassSchedule_HPP

#include "MultipassSchedule.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Rule.hpp"
#include "Scheme.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    campion::diplomat::capi::DiplomatI64View campion_project_scheduling_MultipassSchedule_starts(const campion::project_scheduling::capi::MultipassSchedule* self);

    int64_t campion_project_scheduling_MultipassSchedule_makespan(const campion::project_scheduling::capi::MultipassSchedule* self);

    int64_t campion_project_scheduling_MultipassSchedule_lower_bound(const campion::project_scheduling::capi::MultipassSchedule* self);

    campion::project_scheduling::capi::Scheme campion_project_scheduling_MultipassSchedule_scheme(const campion::project_scheduling::capi::MultipassSchedule* self);

    campion::project_scheduling::capi::Rule campion_project_scheduling_MultipassSchedule_rule(const campion::project_scheduling::capi::MultipassSchedule* self);

    void campion_project_scheduling_MultipassSchedule_destroy(MultipassSchedule* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::span<const int64_t> campion::project_scheduling::MultipassSchedule::starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline int64_t campion::project_scheduling::MultipassSchedule::makespan() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_makespan(this->AsFFI());
    return result;
}

inline int64_t campion::project_scheduling::MultipassSchedule::lower_bound() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_lower_bound(this->AsFFI());
    return result;
}

inline campion::project_scheduling::Scheme campion::project_scheduling::MultipassSchedule::scheme() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_scheme(this->AsFFI());
    return campion::project_scheduling::Scheme::FromFFI(result);
}

inline campion::project_scheduling::Rule campion::project_scheduling::MultipassSchedule::rule() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_rule(this->AsFFI());
    return campion::project_scheduling::Rule::FromFFI(result);
}

inline const campion::project_scheduling::capi::MultipassSchedule* campion::project_scheduling::MultipassSchedule::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::MultipassSchedule*>(this);
}

inline campion::project_scheduling::capi::MultipassSchedule* campion::project_scheduling::MultipassSchedule::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::MultipassSchedule*>(this);
}

inline const campion::project_scheduling::MultipassSchedule* campion::project_scheduling::MultipassSchedule::FromFFI(const campion::project_scheduling::capi::MultipassSchedule* ptr) {
    return reinterpret_cast<const campion::project_scheduling::MultipassSchedule*>(ptr);
}

inline campion::project_scheduling::MultipassSchedule* campion::project_scheduling::MultipassSchedule::FromFFI(campion::project_scheduling::capi::MultipassSchedule* ptr) {
    return reinterpret_cast<campion::project_scheduling::MultipassSchedule*>(ptr);
}

inline void campion::project_scheduling::MultipassSchedule::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_MultipassSchedule_destroy(reinterpret_cast<campion::project_scheduling::capi::MultipassSchedule*>(ptr));
}


#endif // CAMPION_project_scheduling_MultipassSchedule_HPP
