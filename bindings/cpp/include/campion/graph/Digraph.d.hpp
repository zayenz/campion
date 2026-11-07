#ifndef CAMPION_graph_Digraph_D_HPP
#define CAMPION_graph_Digraph_D_HPP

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
class GraphError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Digraph;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A directed multigraph, which never changes once it is built.
 *
 * Edge `i` runs from `sources[i]` to `targets[i]`, so edge ids follow input
 * order. Parallel edges and self-loops are kept.
 */
class Digraph {
public:

  inline static campion::diplomat::result<std::unique_ptr<campion::graph::Digraph>, campion::graph::GraphError> create(uint32_t node_count, campion::diplomat::span<const uint32_t> sources, campion::diplomat::span<const uint32_t> targets);

  inline uint32_t node_count() const;

  inline uint32_t edge_count() const;

    inline const campion::graph::capi::Digraph* AsFFI() const;
    inline campion::graph::capi::Digraph* AsFFI();
    inline static const campion::graph::Digraph* FromFFI(const campion::graph::capi::Digraph* ptr);
    inline static campion::graph::Digraph* FromFFI(campion::graph::capi::Digraph* ptr);
    inline static void operator delete(void* ptr);
private:
    Digraph() = delete;
    Digraph(const campion::graph::Digraph&) = delete;
    Digraph(campion::graph::Digraph&&) noexcept = delete;
    Digraph operator=(const campion::graph::Digraph&) = delete;
    Digraph operator=(campion::graph::Digraph&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Digraph_D_HPP
