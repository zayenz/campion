#ifndef CAMPION_pbqp_Float64Result_HPP
#define CAMPION_pbqp_Float64Result_HPP

#include "Float64Result.d.hpp"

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

    campion::pbqp::capi::Status campion_pbqp_Float64Result_status(const campion::pbqp::capi::Float64Result* self);

    typedef struct campion_pbqp_Float64Result_assignment_result {union {campion::diplomat::capi::DiplomatUsizeView ok; }; bool is_ok;} campion_pbqp_Float64Result_assignment_result;
    campion_pbqp_Float64Result_assignment_result campion_pbqp_Float64Result_assignment(const campion::pbqp::capi::Float64Result* self);

    typedef struct campion_pbqp_Float64Result_cost_result {union {double ok; }; bool is_ok;} campion_pbqp_Float64Result_cost_result;
    campion_pbqp_Float64Result_cost_result campion_pbqp_Float64Result_cost(const campion::pbqp::capi::Float64Result* self);

    typedef struct campion_pbqp_Float64Result_bound_result {union {double ok; }; bool is_ok;} campion_pbqp_Float64Result_bound_result;
    campion_pbqp_Float64Result_bound_result campion_pbqp_Float64Result_bound(const campion::pbqp::capi::Float64Result* self);

    campion::pbqp::capi::Direction campion_pbqp_Float64Result_direction(const campion::pbqp::capi::Float64Result* self);

    campion::pbqp::capi::Statistics campion_pbqp_Float64Result_statistics(const campion::pbqp::capi::Float64Result* self);

    void campion_pbqp_Float64Result_destroy(Float64Result* self);

    } // extern "C"
} // namespace capi
} // namespace

inline campion::pbqp::Status campion::pbqp::Float64Result::status() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_status(this->AsFFI());
    return campion::pbqp::Status::FromFFI(result);
}

inline std::optional<campion::diplomat::span<const size_t>> campion::pbqp::Float64Result::assignment() const DIPLOMAT_LIFETIME_BOUND {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_assignment(this->AsFFI());
    return result.is_ok ? std::optional<campion::diplomat::span<const size_t>>(campion::diplomat::span<const size_t>(result.ok.data, result.ok.len)) : std::nullopt;
}

inline std::optional<double> campion::pbqp::Float64Result::cost() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_cost(this->AsFFI());
    return result.is_ok ? std::optional<double>(result.ok) : std::nullopt;
}

inline std::optional<double> campion::pbqp::Float64Result::bound() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_bound(this->AsFFI());
    return result.is_ok ? std::optional<double>(result.ok) : std::nullopt;
}

inline campion::pbqp::Direction campion::pbqp::Float64Result::direction() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_direction(this->AsFFI());
    return campion::pbqp::Direction::FromFFI(result);
}

inline campion::pbqp::Statistics campion::pbqp::Float64Result::statistics() const {
    auto result = campion::pbqp::capi::campion_pbqp_Float64Result_statistics(this->AsFFI());
    return campion::pbqp::Statistics::FromFFI(result);
}

inline const campion::pbqp::capi::Float64Result* campion::pbqp::Float64Result::AsFFI() const {
    return reinterpret_cast<const campion::pbqp::capi::Float64Result*>(this);
}

inline campion::pbqp::capi::Float64Result* campion::pbqp::Float64Result::AsFFI() {
    return reinterpret_cast<campion::pbqp::capi::Float64Result*>(this);
}

inline const campion::pbqp::Float64Result* campion::pbqp::Float64Result::FromFFI(const campion::pbqp::capi::Float64Result* ptr) {
    return reinterpret_cast<const campion::pbqp::Float64Result*>(ptr);
}

inline campion::pbqp::Float64Result* campion::pbqp::Float64Result::FromFFI(campion::pbqp::capi::Float64Result* ptr) {
    return reinterpret_cast<campion::pbqp::Float64Result*>(ptr);
}

inline void campion::pbqp::Float64Result::operator delete(void* ptr) {
    campion::pbqp::capi::campion_pbqp_Float64Result_destroy(reinterpret_cast<campion::pbqp::capi::Float64Result*>(ptr));
}


#endif // CAMPION_pbqp_Float64Result_HPP
