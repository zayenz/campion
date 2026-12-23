#ifndef CAMPION_machine_scheduling_InstanceBuilder_HPP
#define CAMPION_machine_scheduling_InstanceBuilder_HPP

#include "InstanceBuilder.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "BuildError.hpp"
#include "Instance.hpp"
#include "Objective.hpp"


namespace campion::machine_scheduling {
namespace capi {
    extern "C" {

    campion::machine_scheduling::capi::InstanceBuilder* campion_machine_scheduling_InstanceBuilder_single(campion::machine_scheduling::capi::Objective objective);

    campion::machine_scheduling::capi::InstanceBuilder* campion_machine_scheduling_InstanceBuilder_identical(size_t count, campion::machine_scheduling::capi::Objective objective);

    campion::machine_scheduling::capi::InstanceBuilder* campion_machine_scheduling_InstanceBuilder_uniform(campion::diplomat::capi::DiplomatI64View speeds, campion::machine_scheduling::capi::Objective objective);

    campion::machine_scheduling::capi::InstanceBuilder* campion_machine_scheduling_InstanceBuilder_unrelated(size_t count, campion::machine_scheduling::capi::Objective objective);

    typedef struct campion_machine_scheduling_InstanceBuilder_add_job_result {union {size_t ok; campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_add_job_result;
    campion_machine_scheduling_InstanceBuilder_add_job_result campion_machine_scheduling_InstanceBuilder_add_job(campion::machine_scheduling::capi::InstanceBuilder* self, int64_t processing_time);

    typedef struct campion_machine_scheduling_InstanceBuilder_add_unrelated_job_result {union {size_t ok; campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_add_unrelated_job_result;
    campion_machine_scheduling_InstanceBuilder_add_unrelated_job_result campion_machine_scheduling_InstanceBuilder_add_unrelated_job(campion::machine_scheduling::capi::InstanceBuilder* self, campion::diplomat::capi::DiplomatI64View processing_times);

    typedef struct campion_machine_scheduling_InstanceBuilder_set_release_date_result {union { campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_set_release_date_result;
    campion_machine_scheduling_InstanceBuilder_set_release_date_result campion_machine_scheduling_InstanceBuilder_set_release_date(campion::machine_scheduling::capi::InstanceBuilder* self, size_t job, int64_t release_date);

    typedef struct campion_machine_scheduling_InstanceBuilder_set_due_date_result {union { campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_set_due_date_result;
    campion_machine_scheduling_InstanceBuilder_set_due_date_result campion_machine_scheduling_InstanceBuilder_set_due_date(campion::machine_scheduling::capi::InstanceBuilder* self, size_t job, int64_t due_date);

    typedef struct campion_machine_scheduling_InstanceBuilder_set_weight_result {union { campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_set_weight_result;
    campion_machine_scheduling_InstanceBuilder_set_weight_result campion_machine_scheduling_InstanceBuilder_set_weight(campion::machine_scheduling::capi::InstanceBuilder* self, size_t job, int64_t weight);

    typedef struct campion_machine_scheduling_InstanceBuilder_set_step_cost_result {union { campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_set_step_cost_result;
    campion_machine_scheduling_InstanceBuilder_set_step_cost_result campion_machine_scheduling_InstanceBuilder_set_step_cost(campion::machine_scheduling::capi::InstanceBuilder* self, size_t job, campion::diplomat::capi::DiplomatI64View times, campion::diplomat::capi::DiplomatI64View costs);

    typedef struct campion_machine_scheduling_InstanceBuilder_add_precedence_result {union { campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_add_precedence_result;
    campion_machine_scheduling_InstanceBuilder_add_precedence_result campion_machine_scheduling_InstanceBuilder_add_precedence(campion::machine_scheduling::capi::InstanceBuilder* self, size_t before, size_t after);

    void campion_machine_scheduling_InstanceBuilder_allow_preemption(campion::machine_scheduling::capi::InstanceBuilder* self);

    typedef struct campion_machine_scheduling_InstanceBuilder_build_result {union {campion::machine_scheduling::capi::Instance* ok; campion::machine_scheduling::capi::BuildError err;}; bool is_ok;} campion_machine_scheduling_InstanceBuilder_build_result;
    campion_machine_scheduling_InstanceBuilder_build_result campion_machine_scheduling_InstanceBuilder_build(campion::machine_scheduling::capi::InstanceBuilder* self);

    void campion_machine_scheduling_InstanceBuilder_destroy(InstanceBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::machine_scheduling::InstanceBuilder> campion::machine_scheduling::InstanceBuilder::single(campion::machine_scheduling::Objective objective) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_single(objective.AsFFI());
    return std::unique_ptr<campion::machine_scheduling::InstanceBuilder>(campion::machine_scheduling::InstanceBuilder::FromFFI(result));
}

inline std::unique_ptr<campion::machine_scheduling::InstanceBuilder> campion::machine_scheduling::InstanceBuilder::identical(size_t count, campion::machine_scheduling::Objective objective) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_identical(count,
        objective.AsFFI());
    return std::unique_ptr<campion::machine_scheduling::InstanceBuilder>(campion::machine_scheduling::InstanceBuilder::FromFFI(result));
}

inline std::unique_ptr<campion::machine_scheduling::InstanceBuilder> campion::machine_scheduling::InstanceBuilder::uniform(campion::diplomat::span<const int64_t> speeds, campion::machine_scheduling::Objective objective) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_uniform({speeds.data(), speeds.size()},
        objective.AsFFI());
    return std::unique_ptr<campion::machine_scheduling::InstanceBuilder>(campion::machine_scheduling::InstanceBuilder::FromFFI(result));
}

inline std::unique_ptr<campion::machine_scheduling::InstanceBuilder> campion::machine_scheduling::InstanceBuilder::unrelated(size_t count, campion::machine_scheduling::Objective objective) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_unrelated(count,
        objective.AsFFI());
    return std::unique_ptr<campion::machine_scheduling::InstanceBuilder>(campion::machine_scheduling::InstanceBuilder::FromFFI(result));
}

inline campion::diplomat::result<size_t, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::add_job(int64_t processing_time) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_add_job(this->AsFFI(),
        processing_time);
    return result.is_ok ? campion::diplomat::result<size_t, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<size_t, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::add_unrelated_job(campion::diplomat::span<const int64_t> processing_times) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_add_unrelated_job(this->AsFFI(),
        {processing_times.data(), processing_times.size()});
    return result.is_ok ? campion::diplomat::result<size_t, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::set_release_date(size_t job, int64_t release_date) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_set_release_date(this->AsFFI(),
        job,
        release_date);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::set_due_date(size_t job, int64_t due_date) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_set_due_date(this->AsFFI(),
        job,
        due_date);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::set_weight(size_t job, int64_t weight) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_set_weight(this->AsFFI(),
        job,
        weight);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::set_step_cost(size_t job, campion::diplomat::span<const int64_t> times, campion::diplomat::span<const int64_t> costs) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_set_step_cost(this->AsFFI(),
        job,
        {times.data(), times.size()},
        {costs.data(), costs.size()});
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::add_precedence(size_t before, size_t after) {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_add_precedence(this->AsFFI(),
        before,
        after);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline void campion::machine_scheduling::InstanceBuilder::allow_preemption() {
    campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_allow_preemption(this->AsFFI());
}

inline campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::BuildError> campion::machine_scheduling::InstanceBuilder::build() {
    auto result = campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::BuildError>(campion::diplomat::Ok<std::unique_ptr<campion::machine_scheduling::Instance>>(std::unique_ptr<campion::machine_scheduling::Instance>(campion::machine_scheduling::Instance::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::BuildError>(campion::diplomat::Err<campion::machine_scheduling::BuildError>(campion::machine_scheduling::BuildError::FromFFI(result.err)));
}

inline const campion::machine_scheduling::capi::InstanceBuilder* campion::machine_scheduling::InstanceBuilder::AsFFI() const {
    return reinterpret_cast<const campion::machine_scheduling::capi::InstanceBuilder*>(this);
}

inline campion::machine_scheduling::capi::InstanceBuilder* campion::machine_scheduling::InstanceBuilder::AsFFI() {
    return reinterpret_cast<campion::machine_scheduling::capi::InstanceBuilder*>(this);
}

inline const campion::machine_scheduling::InstanceBuilder* campion::machine_scheduling::InstanceBuilder::FromFFI(const campion::machine_scheduling::capi::InstanceBuilder* ptr) {
    return reinterpret_cast<const campion::machine_scheduling::InstanceBuilder*>(ptr);
}

inline campion::machine_scheduling::InstanceBuilder* campion::machine_scheduling::InstanceBuilder::FromFFI(campion::machine_scheduling::capi::InstanceBuilder* ptr) {
    return reinterpret_cast<campion::machine_scheduling::InstanceBuilder*>(ptr);
}

inline void campion::machine_scheduling::InstanceBuilder::operator delete(void* ptr) {
    campion::machine_scheduling::capi::campion_machine_scheduling_InstanceBuilder_destroy(reinterpret_cast<campion::machine_scheduling::capi::InstanceBuilder*>(ptr));
}


#endif // CAMPION_machine_scheduling_InstanceBuilder_HPP
