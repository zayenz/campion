#ifndef CAMPION_pbqp_Int64Result_D_HPP
#define CAMPION_pbqp_Int64Result_D_HPP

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
class Direction;
class Status;
} // namespace pbqp
} // namespace campion



namespace campion::pbqp {
namespace capi {
    struct Int64Result;
} // namespace capi
} // namespace

namespace campion::pbqp {
/**
 * What a solve found, with the proven bound on the optimum in the
 * problem's direction.
 */
class Int64Result {
public:

  inline campion::pbqp::Status status() const;

  inline std::optional<campion::diplomat::span<const size_t>> assignment() const DIPLOMAT_LIFETIME_BOUND;

  inline std::optional<int64_t> cost() const;

  /**
   * Returns the proven bound on the optimum, a lower bound because
   * PBQP minimises. An optimal result's cost is its own bound.
   */
  inline std::optional<int64_t> bound() const;

  inline campion::pbqp::Direction direction() const;

  inline campion::pbqp::Statistics statistics() const;

    inline const campion::pbqp::capi::Int64Result* AsFFI() const;
    inline campion::pbqp::capi::Int64Result* AsFFI();
    inline static const campion::pbqp::Int64Result* FromFFI(const campion::pbqp::capi::Int64Result* ptr);
    inline static campion::pbqp::Int64Result* FromFFI(campion::pbqp::capi::Int64Result* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64Result() = delete;
    Int64Result(const campion::pbqp::Int64Result&) = delete;
    Int64Result(campion::pbqp::Int64Result&&) noexcept = delete;
    Int64Result operator=(const campion::pbqp::Int64Result&) = delete;
    Int64Result operator=(campion::pbqp::Int64Result&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_pbqp_Int64Result_D_HPP
