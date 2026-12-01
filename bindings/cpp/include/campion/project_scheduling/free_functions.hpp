#ifndef CAMPION_project_scheduling_free_functions_HPP
#define CAMPION_project_scheduling_free_functions_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "CpmAnalysis.hpp"
#include "MultipassSchedule.hpp"
#include "Project.hpp"
#include "Rule.hpp"
#include "SgsSchedule.hpp"
#include "SolveError.hpp"
#include "StnOutcome.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_project_scheduling_cpm_result {union {campion::project_scheduling::capi::CpmAnalysis* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_cpm_result;
    campion_project_scheduling_cpm_result campion_project_scheduling_cpm(const campion::project_scheduling::capi::Project* project);

    typedef struct campion_project_scheduling_forward_backward_result {union {campion::project_scheduling::capi::SgsSchedule* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_forward_backward_result;
    campion_project_scheduling_forward_backward_result campion_project_scheduling_forward_backward(const campion::project_scheduling::capi::Project* project);

    typedef struct campion_project_scheduling_multipass_result {union {campion::project_scheduling::capi::MultipassSchedule* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_multipass_result;
    campion_project_scheduling_multipass_result campion_project_scheduling_multipass(const campion::project_scheduling::capi::Project* project);

    typedef struct campion_project_scheduling_parallel_sgs_result {union {campion::project_scheduling::capi::SgsSchedule* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_parallel_sgs_result;
    campion_project_scheduling_parallel_sgs_result campion_project_scheduling_parallel_sgs(const campion::project_scheduling::capi::Project* project, campion::project_scheduling::capi::Rule rule);

    typedef struct campion_project_scheduling_serial_sgs_result {union {campion::project_scheduling::capi::SgsSchedule* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_serial_sgs_result;
    campion_project_scheduling_serial_sgs_result campion_project_scheduling_serial_sgs(const campion::project_scheduling::capi::Project* project, campion::project_scheduling::capi::Rule rule);

    typedef struct campion_project_scheduling_stn_result {union {campion::project_scheduling::capi::StnOutcome* ok; campion::project_scheduling::capi::SolveError err;}; bool is_ok;} campion_project_scheduling_stn_result;
    campion_project_scheduling_stn_result campion_project_scheduling_stn(const campion::project_scheduling::capi::Project* project, bool minimal_network);

    } // extern "C"
} // namespace capi
} // namespace

namespace campion::project_scheduling {

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::CpmAnalysis>, campion::project_scheduling::SolveError> cpm(const campion::project_scheduling::Project& project) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_cpm(project.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::CpmAnalysis>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::CpmAnalysis>>(std::unique_ptr<campion::project_scheduling::CpmAnalysis>(campion::project_scheduling::CpmAnalysis::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::CpmAnalysis>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError> forward_backward(const campion::project_scheduling::Project& project) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_forward_backward(project.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::SgsSchedule>>(std::unique_ptr<campion::project_scheduling::SgsSchedule>(campion::project_scheduling::SgsSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::MultipassSchedule>, campion::project_scheduling::SolveError> multipass(const campion::project_scheduling::Project& project) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_multipass(project.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::MultipassSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::MultipassSchedule>>(std::unique_ptr<campion::project_scheduling::MultipassSchedule>(campion::project_scheduling::MultipassSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::MultipassSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError> parallel_sgs(const campion::project_scheduling::Project& project, campion::project_scheduling::Rule rule) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_parallel_sgs(project.AsFFI(),
        rule.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::SgsSchedule>>(std::unique_ptr<campion::project_scheduling::SgsSchedule>(campion::project_scheduling::SgsSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError> serial_sgs(const campion::project_scheduling::Project& project, campion::project_scheduling::Rule rule) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_serial_sgs(project.AsFFI(),
        rule.AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::SgsSchedule>>(std::unique_ptr<campion::project_scheduling::SgsSchedule>(campion::project_scheduling::SgsSchedule::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::SgsSchedule>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}
inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::StnOutcome>, campion::project_scheduling::SolveError> stn(const campion::project_scheduling::Project& project, bool minimal_network) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_stn(project.AsFFI(),
        minimal_network);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::StnOutcome>, campion::project_scheduling::SolveError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::StnOutcome>>(std::unique_ptr<campion::project_scheduling::StnOutcome>(campion::project_scheduling::StnOutcome::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::StnOutcome>, campion::project_scheduling::SolveError>(campion::diplomat::Err<campion::project_scheduling::SolveError>(campion::project_scheduling::SolveError::FromFFI(result.err)));
}

} // namespace
#endif // CAMPION_project_scheduling_free_functions_HPP
