#ifndef CAMPION_path_search_QueryWorkspace_D_HPP
#define CAMPION_path_search_QueryWorkspace_D_HPP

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
namespace path_search {
namespace capi { struct ContractionHierarchy; }
class ContractionHierarchy;
namespace capi { struct QueryWorkspace; }
class QueryWorkspace;
class PathError;
class QueryStatus;
} // namespace path_search
} // namespace campion



namespace campion::path_search {
namespace capi {
    struct QueryWorkspace;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The buffers of a hierarchy query and its last answer, reused between queries. Once
 * it has answered a query on a hierarchy, a query on that hierarchy, or on one with no
 * more nodes and no more arcs, allocates nothing. Before the first query, `distance`
 * is `campion::graph::INF` and `path` is empty.
 *
 * A hierarchy never changes, so several workspaces may query one hierarchy at once.
 */
class QueryWorkspace {
public:

  inline static std::unique_ptr<campion::path_search::QueryWorkspace> create();

  /**
   * Finds a shortest path from `source` to `target` in `hierarchy` by a
   * bidirectional search, and replaces the previous answer with it.
   */
  inline campion::diplomat::result<campion::path_search::QueryStatus, campion::path_search::PathError> query(const campion::path_search::ContractionHierarchy& hierarchy, uint32_t source, uint32_t target);

  /**
   * The distance of the last answer, or `campion::graph::INF` if its target is
   * unreachable.
   */
  inline int64_t distance() const;

  /**
   * The edges of the last answer's path, from the source to the target: a simple
   * path whose weights add up to `distance`. It is empty if the target is
   * unreachable or is the source.
   */
  inline campion::diplomat::span<const uint32_t> path() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::QueryWorkspace* AsFFI() const;
    inline campion::path_search::capi::QueryWorkspace* AsFFI();
    inline static const campion::path_search::QueryWorkspace* FromFFI(const campion::path_search::capi::QueryWorkspace* ptr);
    inline static campion::path_search::QueryWorkspace* FromFFI(campion::path_search::capi::QueryWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    QueryWorkspace() = delete;
    QueryWorkspace(const campion::path_search::QueryWorkspace&) = delete;
    QueryWorkspace(campion::path_search::QueryWorkspace&&) noexcept = delete;
    QueryWorkspace operator=(const campion::path_search::QueryWorkspace&) = delete;
    QueryWorkspace operator=(campion::path_search::QueryWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_QueryWorkspace_D_HPP
