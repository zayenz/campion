#ifndef CAMPION_machine_scheduling_JpsWorkspace_HPP
#define CAMPION_machine_scheduling_JpsWorkspace_HPP

#include "JpsWorkspace.d.hpp"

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
#include "SolveError.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::machine_scheduling::capi::JpsWorkspace* campion_machine_scheduling_JpsWorkspace_create(void);

    typedef struct campion_machine_scheduling_JpsWorkspace_solve_result {union { campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_JpsWorkspace_solve_result;
    campion_machine_scheduling_JpsWorkspace_solve_result campion_machine_scheduling_JpsWorkspace_solve(campion::machine_scheduling::capi::JpsWorkspace* self, campion::diplomat::capi::DiplomatI64View release_dates, campion::diplomat::capi::DiplomatI64View processing_times, campion::diplomat::capi::DiplomatI64View due_dates);

    const campion::machine_scheduling::capi::Schedule* campion_machine_scheduling_JpsWorkspace_schedule(const campion::machine_scheduling::capi::JpsWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_JpsWorkspace_completions(const campion::machine_scheduling::capi::JpsWorkspace* self);

    typedef struct campion_machine_scheduling_JpsWorkspace_max_lateness_result {union {int64_t ok; }; bool is_ok;} campion_machine_scheduling_JpsWorkspace_max_lateness_result;
    campion_machine_scheduling_JpsWorkspace_max_lateness_result campion_machine_scheduling_JpsWorkspace_max_lateness(const campion::machine_scheduling::capi::JpsWorkspace* self);

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_JpsWorkspace_witness(const campion::machine_scheduling::capi::JpsWorkspace* self);

    void campion_machine_scheduling_JpsWorkspace_destroy(JpsWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::machine_scheduling::JpsWorkspace> campion::machine_scheduling::JpsWorkspace::create() {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_create();
    return std::unique_ptr<campion::machine_scheduling::JpsWorkspace>(campion::machine_scheduling::JpsWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError> campion::machine_scheduling::JpsWorkspace::solve(campion::diplomat::span<const int64_t> release_dates, campion::diplomat::span<const int64_t> processing_times, campion::diplomat::span<const int64_t> due_dates) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_solve(this->AsFFI(),
        {release_dates.data(), release_dates.size()},
        {processing_times.data(), processing_times.size()},
        {due_dates.data(), due_dates.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}

inline const campion::machine_scheduling::Schedule& campion::machine_scheduling::JpsWorkspace::schedule() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_schedule(this->AsFFI());
    return *campion::machine_scheduling::Schedule::FromFFI(result);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::JpsWorkspace::completions() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_completions(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline std::optional<int64_t> campion::machine_scheduling::JpsWorkspace::max_lateness() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_max_lateness(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline campion::diplomat::span<const size_t> campion::machine_scheduling::JpsWorkspace::witness() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_witness(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline const campion::machine_scheduling::capi::JpsWorkspace* campion::machine_scheduling::JpsWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::JpsWorkspace*>(this);
}

inline campion::machine_scheduling::capi::JpsWorkspace* campion::machine_scheduling::JpsWorkspace::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::JpsWorkspace*>(this);
}

inline const campion::machine_scheduling::JpsWorkspace* campion::machine_scheduling::JpsWorkspace::FromFFI(const campion::machine_scheduling::capi::JpsWorkspace* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::JpsWorkspace*>(ptr);
}

inline campion::machine_scheduling::JpsWorkspace* campion::machine_scheduling::JpsWorkspace::FromFFI(campion::machine_scheduling::capi::JpsWorkspace* ptr) {
    return reinterpret_cast<campion::machine_scheduling::JpsWorkspace*>(ptr);
}

inline void campion::machine_scheduling::JpsWorkspace::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_JpsWorkspace_destroy(reinterpret_cast<campion::machine_scheduling::capi::JpsWorkspace*>(ptr));
}


#endif // CAMPION_machine_scheduling_JpsWorkspace_HPP
