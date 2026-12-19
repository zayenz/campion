#ifndef CAMPION_network_Communities_D_HPP
#define CAMPION_network_Communities_D_HPP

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
struct Ratio;
} // namespace graph
} // namespace campion



namespace campion::network {
namespace capi {
    struct Communities;
} // namespace capi
} // namespace

namespace campion::network {
/**
 * Each node's community, numbered from 0 in order of each community's lowest node,
 * and the exact quality of the partition.
 */
class Communities {
public:

  inline campion::diplomat::span<const size_t> labels() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The modularity, or for Leiden's CPM the CPM quality, at the resolution, in
   * lowest terms. It is 0 for a graph without edges.
   */
  inline campion::graph::Ratio quality() const;

    inline const campion::network::capi::Communities* AsFFI() const;
    inline campion::network::capi::Communities* AsFFI();
    inline static const campion::network::Communities* FromFFI(const campion::network::capi::Communities* ptr);
    inline static campion::network::Communities* FromFFI(campion::network::capi::Communities* ptr);
    inline static void operator delete(void* ptr);
private:
    Communities() = delete;
    Communities(const campion::network::Communities&) = delete;
    Communities(campion::network::Communities&&) noexcept = delete;
    Communities operator=(const campion::network::Communities&) = delete;
    Communities operator=(campion::network::Communities&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_network_Communities_D_HPP
