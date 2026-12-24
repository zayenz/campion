#ifndef CAMPION_shop_scheduling_InstanceBuilder_D_HPP
#define CAMPION_shop_scheduling_InstanceBuilder_D_HPP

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
namespace shop_scheduling {
namespace capi { struct Instance; }
class Instance;
namespace capi { struct InstanceBuilder; }
class InstanceBuilder;
class BuildError;
class Shop;
} // namespace shop_scheduling
} // namespace campion



namespace campion::shop_scheduling {
namespace capi {
    struct InstanceBuilder;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * Collects the jobs of an instance of a fixed shop type on a fixed number of
 * machines, checking each job as it arrives. Job ids count up from zero in the order
 * of addition, and so do operation ids, a job's operations in the order of its
 * visits.
 */
class InstanceBuilder {
public:

  /**
   * Starts a `shop` without jobs on `machine_count` machines.
   */
  inline static std::unique_ptr<campion::shop_scheduling::InstanceBuilder> create(campion::shop_scheduling::Shop shop, size_t machine_count);

  /**
   * Adds a job that visits `machines[k]` for `processing_times[k]`, one operation
   * per visit, and returns its id. In a flow shop the job visits machines 0 to
   * m − 1 in that order, in a job shop the visits are its route, and in an open
   * shop their order means nothing. A refused job is not added.
   */
  inline campion::diplomat::result<size_t, campion::shop_scheduling::BuildError> add_job(campion::diplomat::span<const size_t> machines, campion::diplomat::span<const int64_t> processing_times);

  /**
   * Returns the instance and leaves this builder without jobs on the same shop type
   * and machines, even on failure.
   */
  inline campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::BuildError> build();

    inline const campion::shop_scheduling::capi::InstanceBuilder* AsFFI() const;
    inline campion::shop_scheduling::capi::InstanceBuilder* AsFFI();
    inline static const campion::shop_scheduling::InstanceBuilder* FromFFI(const campion::shop_scheduling::capi::InstanceBuilder* ptr);
    inline static campion::shop_scheduling::InstanceBuilder* FromFFI(campion::shop_scheduling::capi::InstanceBuilder* ptr);
    inline static void operator delete(void* ptr);
private:
    InstanceBuilder() = delete;
    InstanceBuilder(const campion::shop_scheduling::InstanceBuilder&) = delete;
    InstanceBuilder(campion::shop_scheduling::InstanceBuilder&&) noexcept = delete;
    InstanceBuilder operator=(const campion::shop_scheduling::InstanceBuilder&) = delete;
    InstanceBuilder operator=(campion::shop_scheduling::InstanceBuilder&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_shop_scheduling_InstanceBuilder_D_HPP
