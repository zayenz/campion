#ifndef CAMPION_flow_Float64SspWorkspace_D_HPP
#define CAMPION_flow_Float64SspWorkspace_D_HPP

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
namespace capi { struct Float64SspWorkspace; }
class Float64SspWorkspace;
class FlowError;
class FlowStatus;
} // namespace flow
} // namespace campion
namespace campion {
namespace graph {
namespace capi { struct Digraph; }
class Digraph;
} // namespace graph
} // namespace campion



namespace campion::flow {
namespace capi {
    struct Float64SspWorkspace;
} // namespace capi
} // namespace

namespace campion::flow {
/**
 * The buffers and potentials of successive shortest paths and its last
 * result, kept between solves. Its results are as the outcome of `ssp` has
 * them. Before the first solve they are empty and the cost zero.
 */
class Float64SspWorkspace {
public:

  inline static std::unique_ptr<campion::flow::Float64SspWorkspace> create();

  /**
   * Solves a network as `ssp` does, from zero potentials, and replaces the
   * previous result.
   */
  inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> solve(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds);

  /**
   * Solves a network as `solve` does, but from the held potentials: those
   * of the last solve, or those `set_potentials` copied in. Potentials it
   * cannot use are replaced by zeros, so the outcome and the optimal cost
   * are those of `solve`, though the flow can be another one of the same
   * cost.
   */
  inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> solve_warm(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds);

  /**
   * Solves a network again from the held flow and potentials, those of the
   * last call whatever it returned, after any change of costs, bounds or
   * supplies, and replaces the previous result. Each held flow is clamped
   * into its edge's new bounds, and only what the change left unbalanced is
   * sent, which after a small change is a few paths. Potentials it cannot
   * use are replaced by zeros, as in `solve_warm`. Another graph with as
   * many nodes and edges is solved correctly, with little gain, and one
   * with another number of edges starts its flows at their lower bounds.
   * The outcome and the optimal cost are those of `solve`, though the flow
   * can be another one of the same cost. Nothing checks that the graph is
   * the same, and no input span is kept.
   */
  inline campion::diplomat::result<campion::flow::FlowStatus, campion::flow::FlowError> reoptimise(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> supplies, campion::diplomat::span<const int64_t> capacities, campion::diplomat::span<const double> costs, campion::diplomat::span<const int64_t> lower_bounds);

  /**
   * Replaces the held potentials with a copy of `potentials`, one per node,
   * for the next `solve_warm` or `reoptimise`. The last result stays as it
   * was.
   */
  inline void set_potentials(campion::diplomat::span<const double> potentials);

  /**
   * Per edge, its flow in the last result.
   */
  inline campion::diplomat::span<const int64_t> flows() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, its potential in the last result.
   */
  inline campion::diplomat::span<const double> potentials() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The total cost of the last result's flow.
   */
  inline double cost() const;

  /**
   * Per node, whether it is in the cut of the last result.
   */
  inline campion::diplomat::span<const bool> inside() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The edge ids of the negative cycle of the last result.
   */
  inline campion::diplomat::span<const uint32_t> cycle() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::flow::capi::Float64SspWorkspace* AsFFI() const;
    inline campion::flow::capi::Float64SspWorkspace* AsFFI();
    inline static const campion::flow::Float64SspWorkspace* FromFFI(const campion::flow::capi::Float64SspWorkspace* ptr);
    inline static campion::flow::Float64SspWorkspace* FromFFI(campion::flow::capi::Float64SspWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64SspWorkspace() = delete;
    Float64SspWorkspace(const campion::flow::Float64SspWorkspace&) = delete;
    Float64SspWorkspace(campion::flow::Float64SspWorkspace&&) noexcept = delete;
    Float64SspWorkspace operator=(const campion::flow::Float64SspWorkspace&) = delete;
    Float64SspWorkspace operator=(campion::flow::Float64SspWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_flow_Float64SspWorkspace_D_HPP
