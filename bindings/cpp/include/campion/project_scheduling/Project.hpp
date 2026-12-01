#ifndef CAMPION_project_scheduling_Project_HPP
#define CAMPION_project_scheduling_Project_HPP

#include "Project.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ReadError.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_project_scheduling_Project_read_result {union {campion::project_scheduling::capi::Project* ok; campion::project_scheduling::capi::ReadError err;}; bool is_ok;} campion_project_scheduling_Project_read_result;
    campion_project_scheduling_Project_read_result campion_project_scheduling_Project_read(campion::diplomat::capi::DiplomatU8View input);

    typedef struct campion_project_scheduling_Project_read_psplib_result {union {campion::project_scheduling::capi::Project* ok; campion::project_scheduling::capi::ReadError err;}; bool is_ok;} campion_project_scheduling_Project_read_psplib_result;
    campion_project_scheduling_Project_read_psplib_result campion_project_scheduling_Project_read_psplib(campion::diplomat::capi::DiplomatU8View input);

    typedef struct campion_project_scheduling_Project_read_rcpsp_max_result {union {campion::project_scheduling::capi::Project* ok; campion::project_scheduling::capi::ReadError err;}; bool is_ok;} campion_project_scheduling_Project_read_rcpsp_max_result;
    campion_project_scheduling_Project_read_rcpsp_max_result campion_project_scheduling_Project_read_rcpsp_max(campion::diplomat::capi::DiplomatU8View input);

    size_t campion_project_scheduling_Project_activity_count(const campion::project_scheduling::capi::Project* self);

    size_t campion_project_scheduling_Project_precedence_count(const campion::project_scheduling::capi::Project* self);

    size_t campion_project_scheduling_Project_resource_count(const campion::project_scheduling::capi::Project* self);

    typedef struct campion_project_scheduling_Project_deadline_result {union {int64_t ok; }; bool is_ok;} campion_project_scheduling_Project_deadline_result;
    campion_project_scheduling_Project_deadline_result campion_project_scheduling_Project_deadline(const campion::project_scheduling::capi::Project* self);

    bool campion_project_scheduling_Project_equals(const campion::project_scheduling::capi::Project* self, const campion::project_scheduling::capi::Project* other);

    void campion_project_scheduling_Project_destroy(Project* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> campion::project_scheduling::Project::read(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_read({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::Project>>(std::unique_ptr<campion::project_scheduling::Project>(campion::project_scheduling::Project::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Err<campion::project_scheduling::ReadError>(campion::project_scheduling::ReadError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> campion::project_scheduling::Project::read_psplib(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_read_psplib({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::Project>>(std::unique_ptr<campion::project_scheduling::Project>(campion::project_scheduling::Project::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Err<campion::project_scheduling::ReadError>(campion::project_scheduling::ReadError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError> campion::project_scheduling::Project::read_rcpsp_max(campion::diplomat::span<const uint8_t> input) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_read_rcpsp_max({input.data(), input.size()});
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::Project>>(std::unique_ptr<campion::project_scheduling::Project>(campion::project_scheduling::Project::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Project>, campion::project_scheduling::ReadError>(campion::diplomat::Err<campion::project_scheduling::ReadError>(campion::project_scheduling::ReadError::FromFFI(result.err)));
}

inline size_t campion::project_scheduling::Project::activity_count() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_activity_count(this->AsFFI());
    return result;
}

inline size_t campion::project_scheduling::Project::precedence_count() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_precedence_count(this->AsFFI());
    return result;
}

inline size_t campion::project_scheduling::Project::resource_count() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_resource_count(this->AsFFI());
    return result;
}

inline std::optional<int64_t> campion::project_scheduling::Project::deadline() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_deadline(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline bool campion::project_scheduling::Project::equals(const campion::project_scheduling::Project& other) const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Project_equals(this->AsFFI(),
        other.AsFFI());
    return result;
}

inline const campion::project_scheduling::capi::Project* campion::project_scheduling::Project::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::Project*>(this);
}

inline campion::project_scheduling::capi::Project* campion::project_scheduling::Project::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::Project*>(this);
}

inline const campion::project_scheduling::Project* campion::project_scheduling::Project::FromFFI(const campion::project_scheduling::capi::Project* ptr) {
    return reinterpret_cast<const campion::project_scheduling::Project*>(ptr);
}

inline campion::project_scheduling::Project* campion::project_scheduling::Project::FromFFI(campion::project_scheduling::capi::Project* ptr) {
    return reinterpret_cast<campion::project_scheduling::Project*>(ptr);
}

inline void campion::project_scheduling::Project::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_Project_destroy(reinterpret_cast<campion::project_scheduling::capi::Project*>(ptr));
}


#endif // CAMPION_project_scheduling_Project_HPP
