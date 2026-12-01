#ifndef CAMPION_project_scheduling_ProjectBuilder_HPP
#define CAMPION_project_scheduling_ProjectBuilder_HPP

#include "ProjectBuilder.d.hpp"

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
#include "Project.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    campion::project_scheduling::capi::ProjectBuilder* campion_project_scheduling_ProjectBuilder_create(void);

    typedef struct campion_project_scheduling_ProjectBuilder_add_resource_result {union {size_t ok; campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_add_resource_result;
    campion_project_scheduling_ProjectBuilder_add_resource_result campion_project_scheduling_ProjectBuilder_add_resource(campion::project_scheduling::capi::ProjectBuilder* self, int64_t capacity);

    typedef struct campion_project_scheduling_ProjectBuilder_add_activity_result {union {size_t ok; campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_add_activity_result;
    campion_project_scheduling_ProjectBuilder_add_activity_result campion_project_scheduling_ProjectBuilder_add_activity(campion::project_scheduling::capi::ProjectBuilder* self, int64_t duration);

    typedef struct campion_project_scheduling_ProjectBuilder_set_demand_result {union { campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_set_demand_result;
    campion_project_scheduling_ProjectBuilder_set_demand_result campion_project_scheduling_ProjectBuilder_set_demand(campion::project_scheduling::capi::ProjectBuilder* self, size_t activity, size_t resource, int64_t demand);

    typedef struct campion_project_scheduling_ProjectBuilder_add_precedence_result {union {size_t ok; campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_add_precedence_result;
    campion_project_scheduling_ProjectBuilder_add_precedence_result campion_project_scheduling_ProjectBuilder_add_precedence(campion::project_scheduling::capi::ProjectBuilder* self, size_t first, size_t second, int64_t lag);

    typedef struct campion_project_scheduling_ProjectBuilder_add_maximum_lag_result {union {size_t ok; campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_add_maximum_lag_result;
    campion_project_scheduling_ProjectBuilder_add_maximum_lag_result campion_project_scheduling_ProjectBuilder_add_maximum_lag(campion::project_scheduling::capi::ProjectBuilder* self, size_t first, size_t second, int64_t max_lag);

    typedef struct campion_project_scheduling_ProjectBuilder_set_deadline_result {union { campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_set_deadline_result;
    campion_project_scheduling_ProjectBuilder_set_deadline_result campion_project_scheduling_ProjectBuilder_set_deadline(campion::project_scheduling::capi::ProjectBuilder* self, int64_t deadline);

    typedef struct campion_project_scheduling_ProjectBuilder_build_result {union {campion::project_scheduling::capi::Project* ok; campion::project_scheduling::capi::BuildError err;}; bool is_ok;} campion_project_scheduling_ProjectBuilder_build_result;
    campion_project_scheduling_ProjectBuilder_build_result campion_project_scheduling_ProjectBuilder_build(campion::project_scheduling::capi::ProjectBuilder* self);

    void campion_project_scheduling_ProjectBuilder_destroy(ProjectBuilder* self);

    } // extern "C"
} // namespace capi
} // namespace

inline std::unique_ptr<campion::project_scheduling::ProjectBuilder> campion::project_scheduling::ProjectBuilder::create() {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_create();
    return std::unique_ptr<campion::project_scheduling::ProjectBuilder>(campion::project_scheduling::ProjectBuilder::FromFFI(result));
}

inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::add_resource(int64_t capacity) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_add_resource(this->AsFFI(),
        capacity);
    return result.is_ok ? campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::add_activity(int64_t duration) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_add_activity(this->AsFFI(),
        duration);
    return result.is_ok ? campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::set_demand(size_t activity, size_t resource, int64_t demand) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_set_demand(this->AsFFI(),
        activity,
        resource,
        demand);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::add_precedence(size_t first, size_t second, int64_t lag) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_add_precedence(this->AsFFI(),
        first,
        second,
        lag);
    return result.is_ok ? campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<size_t, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::add_maximum_lag(size_t first, size_t second, int64_t max_lag) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_add_maximum_lag(this->AsFFI(),
        first,
        second,
        max_lag);
    return result.is_ok ? campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Ok<size_t>(result.ok)) : campion::diplomat::result<size_t, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::set_deadline(int64_t deadline) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_set_deadline(this->AsFFI(),
        deadline);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::BuildError> campion::project_scheduling::ProjectBuilder::build() {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_build(this->AsFFI());
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::BuildError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::Project>>(std::unique_ptr<campion::project_scheduling::Project>(campion::project_scheduling::Project::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::BuildError>(campion::diplomat::Err<campion::project_scheduling::BuildError>(campion::project_scheduling::BuildError::FromFFI(result.err)));
}

inline const campion::project_scheduling::capi::ProjectBuilder* campion::project_scheduling::ProjectBuilder::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::ProjectBuilder*>(this);
}

inline campion::project_scheduling::capi::ProjectBuilder* campion::project_scheduling::ProjectBuilder::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::ProjectBuilder*>(this);
}

inline const campion::project_scheduling::ProjectBuilder* campion::project_scheduling::ProjectBuilder::FromFFI(const campion::project_scheduling::capi::ProjectBuilder* ptr) {
    return reinterpret_cast<const campion::project_scheduling::ProjectBuilder*>(ptr);
}

inline campion::project_scheduling::ProjectBuilder* campion::project_scheduling::ProjectBuilder::FromFFI(campion::project_scheduling::capi::ProjectBuilder* ptr) {
    return reinterpret_cast<campion::project_scheduling::ProjectBuilder*>(ptr);
}

inline void campion::project_scheduling::ProjectBuilder::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_ProjectBuilder_destroy(reinterpret_cast<campion::project_scheduling::capi::ProjectBuilder*>(ptr));
}


#endif // CAMPION_project_scheduling_ProjectBuilder_HPP
