#ifndef CAMPION_path_search_SimplePaths_D_HPP
#define CAMPION_path_search_SimplePaths_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "../diplomat_runtime.hpp"


namespace campion::path_search {
namespace capi {
    struct SimplePaths;
} // namespace capi
} // namespace

namespace campion::path_search {
/**
 * The simple paths that Yen's algorithm found, by length, then by the fewest edges,
 * then by their edge ids in path order. Path `i` has the length `lengths()[i]` and the
 * edges `edges()[offsets()[i]]` up to, but not including, `edges()[offsets()[i + 1]]`,
 * from the source to the target.
 */
class SimplePaths {
public:

  /**
   * Per path, the sum of the weights of its edges.
   */
  inline campion::diplomat::span<const int64_t> lengths() const DIPLOMAT_LIFETIME_BOUND;

  inline campion::diplomat::span<const uint32_t> edges() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * One offset per path and one more, starting with 0.
   */
  inline campion::diplomat::span<const size_t> offsets() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::path_search::capi::SimplePaths* AsFFI() const;
    inline campion::path_search::capi::SimplePaths* AsFFI();
    inline static const campion::path_search::SimplePaths* FromFFI(const campion::path_search::capi::SimplePaths* ptr);
    inline static campion::path_search::SimplePaths* FromFFI(campion::path_search::capi::SimplePaths* ptr);
    inline static void operator delete(void* ptr);
private:
    SimplePaths() = delete;
    SimplePaths(const campion::path_search::SimplePaths&) = delete;
    SimplePaths(campion::path_search::SimplePaths&&) noexcept = delete;
    SimplePaths operator=(const campion::path_search::SimplePaths&) = delete;
    SimplePaths operator=(campion::path_search::SimplePaths&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_path_search_SimplePaths_D_HPP
