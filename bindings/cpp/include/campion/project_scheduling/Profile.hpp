#ifndef CAMPION_project_scheduling_Profile_HPP
#define CAMPION_project_scheduling_Profile_HPP

#include "Profile.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "ProfileError.hpp"


namespace campion::project_scheduling {
namespace capi {
    extern "C" {

    typedef struct campion_project_scheduling_Profile_create_result {union {campion::project_scheduling::capi::Profile* ok; campion::project_scheduling::capi::ProfileError err;}; bool is_ok;} campion_project_scheduling_Profile_create_result;
    campion_project_scheduling_Profile_create_result campion_project_scheduling_Profile_create(int64_t capacity);

    typedef struct campion_project_scheduling_Profile_reset_result {union { campion::project_scheduling::capi::ProfileError err;}; bool is_ok;} campion_project_scheduling_Profile_reset_result;
    campion_project_scheduling_Profile_reset_result campion_project_scheduling_Profile_reset(campion::project_scheduling::capi::Profile* self, int64_t capacity);

    int64_t campion_project_scheduling_Profile_capacity(const campion::project_scheduling::capi::Profile* self);

    int64_t campion_project_scheduling_Profile_load_at(const campion::project_scheduling::capi::Profile* self, int64_t time);

    typedef struct campion_project_scheduling_Profile_add_result {union { campion::project_scheduling::capi::ProfileError err;}; bool is_ok;} campion_project_scheduling_Profile_add_result;
    campion_project_scheduling_Profile_add_result campion_project_scheduling_Profile_add(campion::project_scheduling::capi::Profile* self, int64_t start, int64_t duration, int64_t demand);

    typedef struct campion_project_scheduling_Profile_earliest_fit_result {union {campion::diplomat::capi::OptionI64 ok; campion::project_scheduling::capi::ProfileError err;}; bool is_ok;} campion_project_scheduling_Profile_earliest_fit_result;
    campion_project_scheduling_Profile_earliest_fit_result campion_project_scheduling_Profile_earliest_fit(const campion::project_scheduling::capi::Profile* self, int64_t from, int64_t duration, int64_t demand);

    typedef struct campion_project_scheduling_Profile_fits_result {union {bool ok; campion::project_scheduling::capi::ProfileError err;}; bool is_ok;} campion_project_scheduling_Profile_fits_result;
    campion_project_scheduling_Profile_fits_result campion_project_scheduling_Profile_fits(const campion::project_scheduling::capi::Profile* self, int64_t start, int64_t duration, int64_t demand);

    void campion_project_scheduling_Profile_destroy(Profile* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Profile>, campion::project_scheduling::ProfileError> campion::project_scheduling::Profile::create(int64_t capacity) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_create(capacity);
    return result.is_ok ? campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Profile>, campion::project_scheduling::ProfileError>(campion::diplomat::Ok<std::unique_ptr<campion::project_scheduling::Profile>>(std::unique_ptr<campion::project_scheduling::Profile>(campion::project_scheduling::Profile::FromFFI(result.ok)))) : campion::diplomat::result<std::unique_ptr<campion::project_scheduling::Profile>, campion::project_scheduling::ProfileError>(campion::diplomat::Err<campion::project_scheduling::ProfileError>(campion::project_scheduling::ProfileError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError> campion::project_scheduling::Profile::reset(int64_t capacity) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_reset(this->AsFFI(),
        capacity);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError>(campion::diplomat::Err<campion::project_scheduling::ProfileError>(campion::project_scheduling::ProfileError::FromFFI(result.err)));
}

inline int64_t campion::project_scheduling::Profile::capacity() const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_capacity(this->AsFFI());
    return result;
}

inline int64_t campion::project_scheduling::Profile::load_at(int64_t time) const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_load_at(this->AsFFI(),
        time);
    return result;
}

inline campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError> campion::project_scheduling::Profile::add(int64_t start, int64_t duration, int64_t demand) {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_add(this->AsFFI(),
        start,
        duration,
        demand);
    return result.is_ok ? campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError>(campion::diplomat::Ok<std::monostate>()) : campion::diplomat::result<std::monostate, campion::project_scheduling::ProfileError>(campion::diplomat::Err<campion::project_scheduling::ProfileError>(campion::project_scheduling::ProfileError::FromFFI(result.err)));
}

inline campion::diplomat::result<std::optional<int64_t>, campion::project_scheduling::ProfileError> campion::project_scheduling::Profile::earliest_fit(int64_t from, int64_t duration, int64_t demand) const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_earliest_fit(this->AsFFI(),
        from,
        duration,
        demand);
    return result.is_ok ? campion::diplomat::result<std::optional<int64_t>, campion::project_scheduling::ProfileError>(campion::diplomat::Ok<std::optional<int64_t>>(result.ok.is_ok ? std::optional(result.ok.ok) : std::nullopt)) : campion::diplomat::result<std::optional<int64_t>, campion::project_scheduling::ProfileError>(campion::diplomat::Err<campion::project_scheduling::ProfileError>(campion::project_scheduling::ProfileError::FromFFI(result.err)));
}

inline campion::diplomat::result<bool, campion::project_scheduling::ProfileError> campion::project_scheduling::Profile::fits(int64_t start, int64_t duration, int64_t demand) const {
    auto result = campion::project_scheduling::capi::campion_project_scheduling_Profile_fits(this->AsFFI(),
        start,
        duration,
        demand);
    return result.is_ok ? campion::diplomat::result<bool, campion::project_scheduling::ProfileError>(campion::diplomat::Ok<bool>(result.ok)) : campion::diplomat::result<bool, campion::project_scheduling::ProfileError>(campion::diplomat::Err<campion::project_scheduling::ProfileError>(campion::project_scheduling::ProfileError::FromFFI(result.err)));
}

inline const campion::project_scheduling::capi::Profile* campion::project_scheduling::Profile::AsFFI() const {
    return reinterpret_cast<const campion::project_scheduling::capi::Profile*>(this);
}

inline campion::project_scheduling::capi::Profile* campion::project_scheduling::Profile::AsFFI() {
    return reinterpret_cast<campion::project_scheduling::capi::Profile*>(this);
}

inline const campion::project_scheduling::Profile* campion::project_scheduling::Profile::FromFFI(const campion::project_scheduling::capi::Profile* ptr) {
    return reinterpret_cast<const campion::project_scheduling::Profile*>(ptr);
}

inline campion::project_scheduling::Profile* campion::project_scheduling::Profile::FromFFI(campion::project_scheduling::capi::Profile* ptr) {
    return reinterpret_cast<campion::project_scheduling::Profile*>(ptr);
}

inline void campion::project_scheduling::Profile::operator delete(void* ptr) {
    campion::project_scheduling::capi::campion_project_scheduling_Profile_destroy(reinterpret_cast<campion::project_scheduling::capi::Profile*>(ptr));
}


#endif // CAMPION_project_scheduling_Profile_HPP
