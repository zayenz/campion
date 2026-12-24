#ifndef CAMPION_shop_scheduling_free_functions_HPP
#define CAMPION_shop_scheduling_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Instance.hpp"
#include "Schedule.hpp"
#include "SolveError.hpp"


namespace campion::shop_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_shop_scheduling_johnson_result {union {campion::shop_scheduling::capi::Schedule* ok; campion::shop_scheduling::capi::SolveError err;}; bool is_ok;} campion_shop_scheduling_johnson_result;
    campion_shop_scheduling_johnson_result campion_shop_scheduling_johnson(const campion::shop_scheduling::capi::Instance* instance);

    typedef struct campion_shop_scheduling_makespan_lower_bound_result {union {int64_t ok; campion::shop_scheduling::capi::SolveError err;}; bool is_ok;} campion_shop_scheduling_makespan_lower_bound_result;
    campion_shop_scheduling_makespan_lower_bound_result campion_shop_scheduling_makespan_lower_bound(const campion::shop_scheduling::capi::Instance* instance);

    typedef struct campion_shop_scheduling_neh_result {union {campion::shop_scheduling::capi::Schedule* ok; campion::shop_scheduling::capi::SolveError err;}; bool is_ok;} campion_shop_scheduling_neh_result;
    campion_shop_scheduling_neh_result campion_shop_scheduling_neh(const campion::shop_scheduling::capi::Instance* instance);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::shop_scheduling {

inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError> johnson(const campion::shop_scheduling::Instance& instance) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_johnson(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::shop_scheduling::Schedule>>(std::unique_ptr<campion::shop_scheduling::Schedule>(campion::shop_scheduling::Schedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError>(campion::diplomat::Err<campion::shop_scheduling::SolveError>(campion::shop_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<int64_t, campion::shop_scheduling::SolveError> makespan_lower_bound(const campion::shop_scheduling::Instance& instance) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_makespan_lower_bound(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<int64_t, campion::shop_scheduling::SolveError>(campion::diplomat::Ok<int64_t>(result.ok)) : campion::diplomat::result<int64_t, campion::shop_scheduling::SolveError>(campion::diplomat::Err<campion::shop_scheduling::SolveError>(campion::shop_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError> neh(const campion::shop_scheduling::Instance& instance) {
    auto result = campion::shop_scheduling::capi::campion_shop_scheduling_neh(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::shop_scheduling::Schedule>>(std::unique_ptr<campion::shop_scheduling::Schedule>(campion::shop_scheduling::Schedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Schedule>, campion::shop_scheduling::SolveError>(campion::diplomat::Err<campion::shop_scheduling::SolveError>(campion::shop_scheduling::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_shop_scheduling_free_functions_HPP
