#ifndef CAMPION_pbqp_Float64Result_D_HPP
#define CAMPION_pbqp_Float64Result_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"
namespace campion {
namespace pbqp {
struct Statistics;
class Status;
} // namespace pbqp
} // namespace campion



namespace campion::pbqp {
namespace capi {
    struct Float64Result;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * What a solve found.
 */
class Float64Result {
public:

  inline campion::pbqp::Status status() const;

  inline std::optional<campion::diplomat::span<const size_t>> assignment() const DIPLOMAT_LIFETIME_BOUND;

  inline std::optional<double> cost() const;

  inline std::optional<double> lower_bound() const;

  inline campion::pbqp::Statistics statistics() const;

    inline const campion::pbqp::capi::Float64Result* AsFFI() const;
    inline campion::pbqp::capi::Float64Result* AsFFI();
    inline static const campion::pbqp::Float64Result* FromFFI(const campion::pbqp::capi::Float64Result* ptr);
    inline static campion::pbqp::Float64Result* FromFFI(campion::pbqp::capi::Float64Result* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64Result() = delete;
    Float64Result(const campion::pbqp::Float64Result&) = delete;
    Float64Result(campion::pbqp::Float64Result&&) noexcept = delete;
    Float64Result operator=(const campion::pbqp::Float64Result&) = delete;
    Float64Result operator=(campion::pbqp::Float64Result&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_pbqp_Float64Result_D_HPP
