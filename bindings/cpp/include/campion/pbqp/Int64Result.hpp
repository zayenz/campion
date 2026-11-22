#ifndef CAMPION_pbqp_Int64Result_HPP
#define CAMPION_pbqp_Int64Result_HPP

#include "Int64Result.d.hpp"

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
#include "Direction.hpp"
#include "Statistics.hpp"
#include "Status.hpp"


namespace campion::pbqp {
namespace capi {
    extern "C" {

    campion::pbqp::capi::Status campion_pbqp_Int64Result_status(const campion::pbqp::capi::Int64Result* self);

    typedef struct campion_pbqp_Int64Result_assignment_result {union {campion::diplomat::capi::DiplomatUsizeView ok; }; bool is_ok;} campion_pbqp_Int64Result_assignment_result;
    campion_pbqp_Int64Result_assignment_result campion_pbqp_Int64Result_assignment(const campion::pbqp::capi::Int64Result* self);

    typedef struct campion_pbqp_Int64Result_cost_result {union {int64_t ok; }; bool is_ok;} campion_pbqp_Int64Result_cost_result;
    campion_pbqp_Int64Result_cost_result campion_pbqp_Int64Result_cost(const campion::pbqp::capi::Int64Result* self);

    typedef struct campion_pbqp_Int64Result_bound_result {union {int64_t ok; }; bool is_ok;} campion_pbqp_Int64Result_bound_result;
    campion_pbqp_Int64Result_bound_result campion_pbqp_Int64Result_bound(const campion::pbqp::capi::Int64Result* self);

    campion::pbqp::capi::Direction campion_pbqp_Int64Result_direction(const campion::pbqp::capi::Int64Result* self);

    campion::pbqp::capi::Statistics campion_pbqp_Int64Result_statistics(const campion::pbqp::capi::Int64Result* self);

    void campion_pbqp_Int64Result_destroy(Int64Result* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::pbqp::Status campion::pbqp::Int64Result::status() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_status(this->AsFFI());
    return campion::pbqp::Status::FromFFI(result);
}

inline std::optional<campion::diplomat::span<const size_t>> campion::pbqp::Int64Result::assignment() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_assignment(this->AsFFI());
    return result.is_ok ? std::optional<campion::diplomat::span<const size_t>>(campion::diplomat::span<const size_t>(result.ok.data, result.ok.len)) : std::nullopt;
}

inline std::optional<int64_t> campion::pbqp::Int64Result::cost() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_cost(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline std::optional<int64_t> campion::pbqp::Int64Result::bound() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_bound(this->AsFFI());
    return result.is_ok ? std::optional<int64_t>(result.ok) : std::nullopt;
}

inline campion::pbqp::Direction campion::pbqp::Int64Result::direction() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_direction(this->AsFFI());
    return campion::pbqp::Direction::FromFFI(result);
}

inline campion::pbqp::Statistics campion::pbqp::Int64Result::statistics() const {
    auto result = campion::pbqp::capi::campion_pbqp_Int64Result_statistics(this->AsFFI());
    return campion::pbqp::Statistics::FromFFI(result);
}

inline const campion::pbqp::capi::Int64Result* campion::pbqp::Int64Result::AsFFI() const {
    return reinterpret_cast<const campion::pbqp::capi::Int64Result*>(this);
}

inline campion::pbqp::capi::Int64Result* campion::pbqp::Int64Result::AsFFI() {
    return reinterpret_cast<campion::pbqp::capi::Int64Result*>(this);
}

inline const campion::pbqp::Int64Result* campion::pbqp::Int64Result::FromFFI(const campion::pbqp::capi::Int64Result* ptr) {
    return reinterpret_cast<const campion::pbqp::Int64Result*>(ptr);
}

inline campion::pbqp::Int64Result* campion::pbqp::Int64Result::FromFFI(campion::pbqp::capi::Int64Result* ptr) {
    return reinterpret_cast<campion::pbqp::Int64Result*>(ptr);
}

inline void campion::pbqp::Int64Result::operator delete(void* ptr) {
    campion::pbqp::capi::campion_pbqp_Int64Result_destroy(reinterpret_cast<campion::pbqp::capi::Int64Result*>(ptr));
}


#endif // CAMPION_pbqp_Int64Result_HPP
