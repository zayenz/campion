#ifndef CAMPION_clique_Outcome_D_HPP
#define CAMPION_clique_Outcome_D_HPP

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
namespace clique {
struct Statistics;
class Direction;
class Status;
} // namespace clique
} // namespace campion



namespace campion::clique {
namespace capi {
    struct Outcome;
} // namespace capi
} // namespace

namespace campion::clique {
/**
 * What a solve found: a set of nodes in ascending order, whether the solve proved it
 * best, the proven bound on the best size in the problem's direction, if any, and that
 * direction.
 */
class Outcome {
public:

  inline campion::clique::Status status() const;

  inline campion::diplomat::span<const uint32_t> nodes() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Returns the proven bound on the best size: an upper bound when the problem
   * maximises and a lower bound when it minimises. An optimal outcome's size is its
   * own bound. A stopped maximum clique solve has the bound of its DSATUR colouring,
   * and a stopped maximum independent set or minimum vertex cover solve has the
   * bound of the linear relaxation or a clique partition.
   */
  inline std::optional<int64_t> bound() const;

  inline campion::clique::Direction direction() const;

  inline campion::clique::Statistics statistics() const;

    inline const campion::clique::capi::Outcome* AsFFI() const;
    inline campion::clique::capi::Outcome* AsFFI();
    inline static const campion::clique::Outcome* FromFFI(const campion::clique::capi::Outcome* ptr);
    inline static campion::clique::Outcome* FromFFI(campion::clique::capi::Outcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Outcome() = delete;
    Outcome(const campion::clique::Outcome&) = delete;
    Outcome(campion::clique::Outcome&&) noexcept = delete;
    Outcome operator=(const campion::clique::Outcome&) = delete;
    Outcome operator=(campion::clique::Outcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_clique_Outcome_D_HPP
