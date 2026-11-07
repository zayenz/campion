#ifndef CAMPION_graph_Graph_D_HPP
#define CAMPION_graph_Graph_D_HPP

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
namespace capi { struct Graph; }
class Graph;
class GraphError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct Graph;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * An undirected multigraph, which never changes once it is built.
 *
 * Edge `i` joins `sources[i]` and `targets[i]`, so edge ids follow input
 * order. Parallel edges and self-loops are kept.
 */
class Graph {
public:

  inline static campion::diplomat::result<std::unique_ptr<campion::graph::Graph>, campion::graph::GraphError> create(uint32_t node_count, campion::diplomat::span<const uint32_t> sources, campion::diplomat::span<const uint32_t> targets);

  inline uint32_t node_count() const;

  inline uint32_t edge_count() const;

    inline const campion::graph::capi::Graph* AsFFI() const;
    inline campion::graph::capi::Graph* AsFFI();
    inline static const campion::graph::Graph* FromFFI(const campion::graph::capi::Graph* ptr);
    inline static campion::graph::Graph* FromFFI(campion::graph::capi::Graph* ptr);
    inline static void operator delete(void* ptr);
private:
    Graph() = delete;
    Graph(const campion::graph::Graph&) = delete;
    Graph(campion::graph::Graph&&) noexcept = delete;
    Graph operator=(const campion::graph::Graph&) = delete;
    Graph operator=(campion::graph::Graph&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_Graph_D_HPP
