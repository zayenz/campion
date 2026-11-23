#ifndef CAMPION_graph_TwoSatOutcome_D_HPP
#define CAMPION_graph_TwoSatOutcome_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::graph {
namespace capi {
    struct TwoSatOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A satisfying assignment, or a closed walk of implications through a literal and
 * its negation, which proves the formula unsatisfiable.
 */
class TwoSatOutcome {
public:

  inline bool is_satisfiable() const;

  /**
   * Per variable, its value in an assignment that satisfies every clause, so entry
   * `i` is the value of variable `i + 1`. It is empty if the formula is
   * unsatisfiable.
   */
  inline campion::diplomat::span<const bool> assignment() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The literals of the implication cycle, signed, or empty if the formula is
   * satisfiable. Clause `cycle_clauses()[i]` holds the negation of literal `i` and
   * literal `i + 1`, wrapping round at the end.
   */
  inline campion::diplomat::span<const int32_t> cycle_literals() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The position of each step's clause in the formula, counted from zero.
   */
  inline campion::diplomat::span<const uint32_t> cycle_clauses() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::TwoSatOutcome* AsFFI() const;
    inline campion::graph::capi::TwoSatOutcome* AsFFI();
    inline static const campion::graph::TwoSatOutcome* FromFFI(const campion::graph::capi::TwoSatOutcome* ptr);
    inline static campion::graph::TwoSatOutcome* FromFFI(campion::graph::capi::TwoSatOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    TwoSatOutcome() = delete;
    TwoSatOutcome(const campion::graph::TwoSatOutcome&) = delete;
    TwoSatOutcome(campion::graph::TwoSatOutcome&&) noexcept = delete;
    TwoSatOutcome operator=(const campion::graph::TwoSatOutcome&) = delete;
    TwoSatOutcome operator=(campion::graph::TwoSatOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_TwoSatOutcome_D_HPP
