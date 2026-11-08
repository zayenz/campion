#ifndef CAMPION_path_search_ContractionHierarchy_D_HPP
#define CAMPION_path_search_ContractionHierarchy_D_HPP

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
} // namespace graph
} // namespace campion
namespace campion {
namespace path_search {
namespace capi { struct ContractionHierarchy; }
class ContractionHierarchy;
class PathError;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct ContractionHierarchy;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * A digraph preprocessed once for fast shortest-path queries between two nodes, which
 * never changes once it is built. Changing a weight means building it again.
 */
class ContractionHierarchy {
public:

  /**
   * Builds the hierarchy of `graph`. `weights` has one weight per edge, indexed by
   * edge id, none of them negative. `campion::graph::INF` makes its edge absent.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::path_search::ContractionHierarchy>, campion::path_search::PathError> create(const campion::graph::Digraph& graph, campion::diplomat::span<const int64_t> weights);

  inline uint32_t node_count() const;

  /**
   * How many arcs the preprocessing added to stand for paths of two arcs.
   */
  inline size_t shortcut_count() const;

    inline const campion::path_search::capi::ContractionHierarchy* AsFFI() const;
    inline campion::path_search::capi::ContractionHierarchy* AsFFI();
    inline static const campion::path_search::ContractionHierarchy* FromFFI(const campion::path_search::capi::ContractionHierarchy* ptr);
    inline static campion::path_search::ContractionHierarchy* FromFFI(campion::path_search::capi::ContractionHierarchy* ptr);
    inline static void operator delete(void* ptr);
private:
    ContractionHierarchy() = delete;
    ContractionHierarchy(const campion::path_search::ContractionHierarchy&) = delete;
    ContractionHierarchy(campion::path_search::ContractionHierarchy&&) noexcept = delete;
    ContractionHierarchy operator=(const campion::path_search::ContractionHierarchy&) = delete;
    ContractionHierarchy operator=(campion::path_search::ContractionHierarchy&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_ContractionHierarchy_D_HPP
