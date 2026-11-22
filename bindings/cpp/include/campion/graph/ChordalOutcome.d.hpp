#ifndef CAMPION_graph_ChordalOutcome_D_HPP
#define CAMPION_graph_ChordalOutcome_D_HPP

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
namespace capi { struct Colouring; }
class Colouring;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct ChordalOutcome;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * The verdict of chordal recognition. On a chordal graph, `cycle` is empty, and
 * otherwise only `cycle` has meaning.
 */
class ChordalOutcome {
public:

  /**
   * Whether the graph is chordal, which is whether `cycle` is empty.
   */
  inline bool is_chordal() const;

  /**
   * A perfect elimination order: every node once, each with its neighbours after
   * it joined to each other.
   */
  inline campion::diplomat::span<const uint32_t> order() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The optimal colouring that the reverse of `order` gives, whose clique is a
   * largest clique, in ascending order.
   */
  inline const campion::graph::Colouring& colouring() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A largest independent set, in ascending order, by Gavril's algorithm.
   */
  inline campion::diplomat::span<const uint32_t> independent_set() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * A cycle of four or more nodes with no chord, in walking order, which proves
   * the graph is not chordal.
   */
  inline campion::diplomat::span<const uint32_t> cycle() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::graph::capi::ChordalOutcome* AsFFI() const;
    inline campion::graph::capi::ChordalOutcome* AsFFI();
    inline static const campion::graph::ChordalOutcome* FromFFI(const campion::graph::capi::ChordalOutcome* ptr);
    inline static campion::graph::ChordalOutcome* FromFFI(campion::graph::capi::ChordalOutcome* ptr);
    inline static void operator delete(void* ptr);
private:
    ChordalOutcome() = delete;
    ChordalOutcome(const campion::graph::ChordalOutcome&) = delete;
    ChordalOutcome(campion::graph::ChordalOutcome&&) noexcept = delete;
    ChordalOutcome operator=(const campion::graph::ChordalOutcome&) = delete;
    ChordalOutcome operator=(campion::graph::ChordalOutcome&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_ChordalOutcome_D_HPP
