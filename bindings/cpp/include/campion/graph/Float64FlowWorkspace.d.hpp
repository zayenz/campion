#ifndef CAMPION_graph_Float64FlowWorkspace_D_HPP
#define CAMPION_graph_Float64FlowWorkspace_D_HPP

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
namespace graph {
namespace capi { struct Digraph; }
class Digraph;
namespace capi { struct Float64FlowWorkspace; }
class Float64FlowWorkspace;
namespace capi { struct Graph; }
class Graph;
class FlowAlgorithm;
class FlowError;
class FlowStatus;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Float64FlowWorkspace;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The buffers of Dinic's algorithm and of push-relabel and the last
 * result, reused between solves. Once each algorithm it runs has warmed
 * it up, it allocates nothing for a network no larger than one it has
 * solved.
 *
 * After an optimal solve, `infinite_path` is empty. After an infeasible
 * one, only `infinite_path` has meaning. Before the first solve every
 * result is empty or zero.
 *
 * On `double` the search rounds as Rust's does, so the flow may break
 * a capacity or conservation by a little, and its value may differ
 * from its cuts'. The cuts prove the flow maximum only when the
 * capacities, the flows and their sums are integers below 2^53.
 */
class Float64FlowWorkspace {
public:

  inline static std::unique_ptr<campion::graph::Float64FlowWorkspace> create();

  /**
   * Finds a maximum flow from `source` to `sink` with Dinic's
   * algorithm, along each edge from its first end to its second.
   * `capacities` has one capacity per edge, indexed by edge id.
   */
  inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> maximum_flow(const campion::graph::Digraph& graph, campion::diplomat::span<const double> capacities, uint32_t source, uint32_t sink);

  /**
   * Finds a maximum flow as the directed overload does, but each
   * edge carries flow either way.
   */
  inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> maximum_flow(const campion::graph::Graph& graph, campion::diplomat::span<const double> capacities, uint32_t source, uint32_t sink);

  /**
   * Finds a maximum flow as the directed overload without an
   * algorithm does, with `algorithm`.
   */
  inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> maximum_flow(const campion::graph::Digraph& graph, campion::diplomat::span<const double> capacities, uint32_t source, uint32_t sink, campion::graph::FlowAlgorithm algorithm);

  /**
   * Finds a maximum flow as the undirected overload without an
   * algorithm does, with `algorithm`.
   */
  inline campion::diplomat::result<campion::graph::FlowStatus, campion::graph::FlowError> maximum_flow(const campion::graph::Graph& graph, campion::diplomat::span<const double> capacities, uint32_t source, uint32_t sink, campion::graph::FlowAlgorithm algorithm);

  /**
   * Per edge, the net flow from its first end to its second, which
   * on a `Graph` may be negative.
   */
  inline campion::diplomat::span<const double> flows() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The net flow out of the source, summed in ascending edge id order.
   */
  inline double value() const;

  /**
   * Per node, whether it is on the source side of the minimum cut
   * closest to the source.
   */
  inline campion::diplomat::span<const bool> closest_to_source() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Per node, whether it is on the source side of the minimum cut
   * closest to the sink.
   */
  inline campion::diplomat::span<const bool> closest_to_sink() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * Whether exactly one set of nodes gives a minimum cut.
   */
  inline bool is_cut_unique() const;

  /**
   * The arc ids of a shortest path of infinite arcs from the source
   * to the sink. Arc `2e` runs along edge `e` from its first end to
   * its second, and arc `2e + 1` runs back.
   */
  inline campion::diplomat::span<const uint32_t> infinite_path() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * How many blocking flows Dinic's algorithm pushed, or how many
   * global relabellings push-relabel ran, in the last solve.
   */
  inline uint32_t phases() const;

    inline const campion::graph::capi::Float64FlowWorkspace* AsFFI() const;
    inline campion::graph::capi::Float64FlowWorkspace* AsFFI();
    inline static const campion::graph::Float64FlowWorkspace* FromFFI(const campion::graph::capi::Float64FlowWorkspace* ptr);
    inline static campion::graph::Float64FlowWorkspace* FromFFI(campion::graph::capi::Float64FlowWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    Float64FlowWorkspace() = delete;
    Float64FlowWorkspace(const campion::graph::Float64FlowWorkspace&) = delete;
    Float64FlowWorkspace(campion::graph::Float64FlowWorkspace&&) noexcept = delete;
    Float64FlowWorkspace operator=(const campion::graph::Float64FlowWorkspace&) = delete;
    Float64FlowWorkspace operator=(campion::graph::Float64FlowWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Float64FlowWorkspace_D_HPP
