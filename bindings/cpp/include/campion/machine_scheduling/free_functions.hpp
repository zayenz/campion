#ifndef CAMPION_machine_scheduling_free_functions_HPP
#define CAMPION_machine_scheduling_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ActivitySelection.hpp"
#include "Approximation.hpp"
#include "CarlierSchedule.hpp"
#include "Instance.hpp"
#include "IntervalInstance.hpp"
#include "IntervalPartition.hpp"
#include "ParallelSchedule.hpp"
#include "PreemptiveSchedule.hpp"
#include "Sequence.hpp"
#include "SolveError.hpp"
#include "WeightedSelection.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_machine_scheduling_activity_selection_result {union {campion::machine_scheduling::capi::ActivitySelection* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_activity_selection_result;
    campion_machine_scheduling_activity_selection_result campion_machine_scheduling_activity_selection(const campion::machine_scheduling::capi::IntervalInstance* instance);

    typedef struct campion_machine_scheduling_assignment_result {union {campion::machine_scheduling::capi::ParallelSchedule* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_assignment_result;
    campion_machine_scheduling_assignment_result campion_machine_scheduling_assignment(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_carlier_result {union {campion::machine_scheduling::capi::CarlierSchedule* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_carlier_result;
    campion_machine_scheduling_carlier_result campion_machine_scheduling_carlier(const campion::machine_scheduling::capi::Instance* instance, campion::diplomat::capi::OptionF64 time_limit, campion::diplomat::capi::OptionU64 node_limit);

    typedef struct campion_machine_scheduling_edd_result {union {campion::machine_scheduling::capi::Sequence* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_edd_result;
    campion_machine_scheduling_edd_result campion_machine_scheduling_edd(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_interval_partitioning_result {union {campion::machine_scheduling::capi::IntervalPartition* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_interval_partitioning_result;
    campion_machine_scheduling_interval_partitioning_result campion_machine_scheduling_interval_partitioning(const campion::machine_scheduling::capi::IntervalInstance* instance);

    typedef struct campion_machine_scheduling_jps_result {union {campion::machine_scheduling::capi::PreemptiveSchedule* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_jps_result;
    campion_machine_scheduling_jps_result campion_machine_scheduling_jps(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_lawler_result {union {campion::machine_scheduling::capi::Sequence* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_lawler_result;
    campion_machine_scheduling_lawler_result campion_machine_scheduling_lawler(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_lawler_moore_result {union {campion::machine_scheduling::capi::Sequence* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_lawler_moore_result;
    campion_machine_scheduling_lawler_moore_result campion_machine_scheduling_lawler_moore(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_list_scheduling_result {union {campion::machine_scheduling::capi::Approximation* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_list_scheduling_result;
    campion_machine_scheduling_list_scheduling_result campion_machine_scheduling_list_scheduling(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_lpt_result {union {campion::machine_scheduling::capi::Approximation* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_lpt_result;
    campion_machine_scheduling_lpt_result campion_machine_scheduling_lpt(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_mcnaughton_result {union {campion::machine_scheduling::capi::ParallelSchedule* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_mcnaughton_result;
    campion_machine_scheduling_mcnaughton_result campion_machine_scheduling_mcnaughton(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_moore_hodgson_result {union {campion::machine_scheduling::capi::Sequence* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_moore_hodgson_result;
    campion_machine_scheduling_moore_hodgson_result campion_machine_scheduling_moore_hodgson(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_smith_result {union {campion::machine_scheduling::capi::Sequence* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_smith_result;
    campion_machine_scheduling_smith_result campion_machine_scheduling_smith(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_spt_result {union {campion::machine_scheduling::capi::ParallelSchedule* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_spt_result;
    campion_machine_scheduling_spt_result campion_machine_scheduling_spt(const campion::machine_scheduling::capi::Instance* instance);

    typedef struct campion_machine_scheduling_weighted_intervals_result {union {campion::machine_scheduling::capi::WeightedSelection* ok; campion::machine_scheduling::capi::SolveError err;}; bool is_ok;} campion_machine_scheduling_weighted_intervals_result;
    campion_machine_scheduling_weighted_intervals_result campion_machine_scheduling_weighted_intervals(const campion::machine_scheduling::capi::IntervalInstance* instance);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::machine_scheduling {

inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ActivitySelection>, campion::machine_scheduling::SolveError> activity_selection(const campion::machine_scheduling::IntervalInstance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_activity_selection(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ActivitySelection>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::ActivitySelection>>(std::unique_ptr<campion::machine_scheduling::ActivitySelection>(campion::machine_scheduling::ActivitySelection::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ActivitySelection>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError> assignment(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_assignment(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>>(std::unique_ptr<campion::machine_scheduling::ParallelSchedule>(campion::machine_scheduling::ParallelSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::CarlierSchedule>, campion::machine_scheduling::SolveError> carlier(const campion::machine_scheduling::Instance& instance, std::optional<double> time_limit, std::optional<uint64_t> node_limit) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_carlier(instance.AsFFI(),
        time_limit.has_value() ? (campion::diplomat::capi::OptionF64{ { time_limit.value() }, true }) : (campion::diplomat::capi::OptionF64{ {}, false }),
        node_limit.has_value() ? (campion::diplomat::capi::OptionU64{ { node_limit.value() }, true }) : (campion::diplomat::capi::OptionU64{ {}, false }));
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::CarlierSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::CarlierSchedule>>(std::unique_ptr<campion::machine_scheduling::CarlierSchedule>(campion::machine_scheduling::CarlierSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::CarlierSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError> edd(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_edd(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Sequence>>(std::unique_ptr<campion::machine_scheduling::Sequence>(campion::machine_scheduling::Sequence::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalPartition>, campion::machine_scheduling::SolveError> interval_partitioning(const campion::machine_scheduling::IntervalInstance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_interval_partitioning(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalPartition>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::IntervalPartition>>(std::unique_ptr<campion::machine_scheduling::IntervalPartition>(campion::machine_scheduling::IntervalPartition::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::IntervalPartition>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::PreemptiveSchedule>, campion::machine_scheduling::SolveError> jps(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_jps(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::PreemptiveSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::PreemptiveSchedule>>(std::unique_ptr<campion::machine_scheduling::PreemptiveSchedule>(campion::machine_scheduling::PreemptiveSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::PreemptiveSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError> lawler(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_lawler(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Sequence>>(std::unique_ptr<campion::machine_scheduling::Sequence>(campion::machine_scheduling::Sequence::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError> lawler_moore(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_lawler_moore(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Sequence>>(std::unique_ptr<campion::machine_scheduling::Sequence>(campion::machine_scheduling::Sequence::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError> list_scheduling(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_list_scheduling(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Approximation>>(std::unique_ptr<campion::machine_scheduling::Approximation>(campion::machine_scheduling::Approximation::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError> lpt(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_lpt(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Approximation>>(std::unique_ptr<campion::machine_scheduling::Approximation>(campion::machine_scheduling::Approximation::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Approximation>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError> mcnaughton(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_mcnaughton(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>>(std::unique_ptr<campion::machine_scheduling::ParallelSchedule>(campion::machine_scheduling::ParallelSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError> moore_hodgson(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_moore_hodgson(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Sequence>>(std::unique_ptr<campion::machine_scheduling::Sequence>(campion::machine_scheduling::Sequence::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError> smith(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_smith(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Sequence>>(std::unique_ptr<campion::machine_scheduling::Sequence>(campion::machine_scheduling::Sequence::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Sequence>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError> spt(const campion::machine_scheduling::Instance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_spt(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>>(std::unique_ptr<campion::machine_scheduling::ParallelSchedule>(campion::machine_scheduling::ParallelSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::ParallelSchedule>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::WeightedSelection>, campion::machine_scheduling::SolveError> weighted_intervals(const campion::machine_scheduling::IntervalInstance& instance) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_weighted_intervals(instance.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::WeightedSelection>, campion::machine_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::WeightedSelection>>(std::unique_ptr<campion::machine_scheduling::WeightedSelection>(campion::machine_scheduling::WeightedSelection::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::WeightedSelection>, campion::machine_scheduling::SolveError>(campion::diplomat::Err<campion::machine_scheduling::SolveError>(campion::machine_scheduling::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_machine_scheduling_free_functions_HPP
