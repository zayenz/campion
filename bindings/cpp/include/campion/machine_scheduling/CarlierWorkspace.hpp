#ifndef CAMPION_machine_scheduling_CarlierWorkspace_HPP
#define CAMPION_machine_scheduling_CarlierWorkspace_HPP

#include "CarlierWorkspace.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "SolveError.hpp"
#include "Statistics.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::machine_scheduling::capi::CarlierWorkspace* campion_machine_scheduling_CarlierWorkspace_create(void);

    typedef struct campion_machine_scheduling_CarlierWorkspace_solve_result {union { campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_CarlierWorkspace_solve_result;
    campion_machine_scheduling_CarlierWorkspace_solve_result campion_machine_scheduling_CarlierWorkspace_solve(campion::machine_scheduling::capi::CarlierWorkspace* self, campion::diplomat::capi::DiplomatI64View heads, campion::diplomat::capi::DiplomatI64View processing_times, campion::diplomat::capi::DiplomatI64View tails, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    campion::diplomat::capi::DiplomatUsizeView campion_machine_scheduling_CarlierWorkspace_sequence(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    campion::diplomat::capi::DiplomatI64View campion_machine_scheduling_CarlierWorkspace_starts(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    typedef struct campion_machine_scheduling_CarlierWorkspace_makespan_result {union {int64_t ok; }; bool is_ok;} campion_machine_scheduling_CarlierWorkspace_makespan_result;
    campion_machine_scheduling_CarlierWorkspace_makespan_result campion_machine_scheduling_CarlierWorkspace_makespan(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    typedef struct campion_machine_scheduling_CarlierWorkspace_lower_bound_result {union {int64_t ok; }; bool is_ok;} campion_machine_scheduling_CarlierWorkspace_lower_bound_result;
    campion_machine_scheduling_CarlierWorkspace_lower_bound_result campion_machine_scheduling_CarlierWorkspace_lower_bound(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    bool campion_machine_scheduling_CarlierWorkspace_is_optimal(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    campion::machine_scheduling::capi::Statistics campion_machine_scheduling_CarlierWorkspace_statistics(const campion::machine_scheduling::capi::CarlierWorkspace* self);

    void campion_machine_scheduling_CarlierWorkspace_destroy(CarlierWorkspace* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::machine_scheduling::CarlierWorkspace> campion::machine_scheduling::CarlierWorkspace::create() {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_create();
    return std::unique_ptr<campion::machine_scheduling::CarlierWorkspace>(campion::machine_scheduling::CarlierWorkspace::FromFFI(result));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError> campion::machine_scheduling::CarlierWorkspace::solve(campion::diplomat::span<const int64_t> heads, campion::diplomat::span<const int64_t> processing_times, campion::diplomat::span<const int64_t> tails, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_solve(this->AsFFI(),
        {heads.data(), heads.size()},
        {processing_times.data(), processing_times.size()},
        {tails.data(), tails.size()},
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}

inline campion::diplomat::span<const size_t> campion::machine_scheduling::CarlierWorkspace::sequence() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_sequence(this->AsFFI());
    return campion::diplomat::span<const size_t>(result.data, result.len);
}

inline campion::diplomat::span<const int64_t> campion::machine_scheduling::CarlierWorkspace::starts() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_starts(this->AsFFI());
    return campion::diplomat::span<const int64_t>(result.data, result.len);
}

inline std::optional<int64_t> campion::machine_scheduling::CarlierWorkspace::makespan() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_makespan(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline std::optional<int64_t> campion::machine_scheduling::CarlierWorkspace::lower_bound() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_lower_bound(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline bool campion::machine_scheduling::CarlierWorkspace::is_optimal() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_is_optimal(this->AsFFI());
    return result;
}

inline campion::machine_scheduling::Statistics campion::machine_scheduling::CarlierWorkspace::statistics() const {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_statistics(this->AsFFI());
    return campion::machine_scheduling::Statistics::FromFFI(result);
}

inline const campion::machine_scheduling::capi::CarlierWorkspace* campion::machine_scheduling::CarlierWorkspace::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::CarlierWorkspace*>(this);
}

inline campion::machine_scheduling::capi::CarlierWorkspace* campion::machine_scheduling::CarlierWorkspace::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::CarlierWorkspace*>(this);
}

inline const campion::machine_scheduling::CarlierWorkspace* campion::machine_scheduling::CarlierWorkspace::FromFFI(const campion::machine_scheduling::capi::CarlierWorkspace* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::CarlierWorkspace*>(ptr);
}

inline campion::machine_scheduling::CarlierWorkspace* campion::machine_scheduling::CarlierWorkspace::FromFFI(campion::machine_scheduling::capi::CarlierWorkspace* ptr) {
    return reinterpret_cast<campion::machine_scheduling::CarlierWorkspace*>(ptr);
}

inline void campion::machine_scheduling::CarlierWorkspace::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_CarlierWorkspace_destroy(reinterpret_cast<campion::machine_scheduling::capi::CarlierWorkspace*>(ptr));
}


#endif // CAMPION_machine_scheduling_CarlierWorkspace_HPP
