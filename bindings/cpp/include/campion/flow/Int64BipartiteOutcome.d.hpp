#ifndef CAMPION_flow_Int64BipartiteOutcome_D_HPP
#define CAMPION_flow_Int64BipartiteOutcome_D_HPP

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
namespace flow {
class FlowStatus;
} // namespace flow
} // namespace campion



namespace campion::flow {
namespace capi {
    struct Int64BipartiteOutcome;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * A solution of a transportation, b-matching or semi-assignment problem, or
 * a cut of its network that proves there is none. After `Optimal`,
 * `solution`, `cost`, `flows` and `potentials` have meaning, and after
 * `Infeasible` only `inside`. For R rows, row r is node r of the network,
 * column c is node R + c, and edge i is link i, from its row to its column.
 */
class Int64BipartiteOutcome {
public:

  inline campion::flow::FlowStatus status() const;

  /**
   * The shipment per link of a transportation problem, the chosen links
   * of a b-matching in ascending order, or the column per row of a
   * semi-assignment.
   */
  inline campion::diplomat::span<const int64_t> solution() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost of the solution.
   */
  inline int64_t cost() const;

  /**
   * Per edge of the network, its flow in the optimal flow that proves the
   * solution.
   */
  inline campion::diplomat::span<const int64_t> flows() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node of the network, its potential, under which no residual arc
   * has a negative reduced cost.
   */
  inline campion::diplomat::span<const int64_t> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node of the network, whether it is in a set whose net demand
   * exceeds what can enter it.
   */
  inline campion::diplomat::span<const bool> inside() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::flow::capi::Int64BipartiteOutcome* AsFFI() const;
    inline campion::flow::capi::Int64BipartiteOutcome* AsFFI();
    inline static const campion::flow::Int64BipartiteOutcome* FromFFI(const campion::flow::capi::Int64BipartiteOutcome* ptr);
    inline static campion::flow::Int64BipartiteOutcome* FromFFI(campion::flow::capi::Int64BipartiteOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    Int64BipartiteOutcome() = delete;
    Int64BipartiteOutcome(const campion::flow::Int64BipartiteOutcome&) = delete;
    Int64BipartiteOutcome(campion::flow::Int64BipartiteOutcome&&) noexcept = delete;
    Int64BipartiteOutcome operator=(const campion::flow::Int64BipartiteOutcome&) = delete;
    Int64BipartiteOutcome operator=(campion::flow::Int64BipartiteOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_flow_Int64BipartiteOutcome_D_HPP
