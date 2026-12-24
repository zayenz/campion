#ifndef CAMPION_shop_scheduling_Instance_D_HPP
#define CAMPION_shop_scheduling_Instance_D_HPP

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
class ReadError;
class Shop;
} // namespace shop_scheduling
} // namespace campion



namespace campion::shop_scheduling {
namespace capi {
    struct Instance;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * A checked shop-scheduling instance. It never changes once it is built.
 */
class Instance {
public:

  /**
   * Reads an instance in Campion's native shop format from the file's bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError> read(campion::diplomat::span<const uint8_t> input);

  /**
   * Reads a Taillard flow-shop or job-shop file that holds one instance from its
   * bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::shop_scheduling::Instance>, campion::shop_scheduling::ReadError> read_taillard(campion::diplomat::span<const uint8_t> input);

  inline campion::shop_scheduling::Shop shop() const;

  inline size_t machine_count() const;

  inline size_t job_count() const;

  inline size_t operation_count() const;

  /**
   * Whether both instances have the same shop type, machines and jobs, with the
   * same ids.
   */
  inline bool equals(const campion::shop_scheduling::Instance& other) const;

    inline const campion::shop_scheduling::capi::Instance* AsFFI() const;
    inline campion::shop_scheduling::capi::Instance* AsFFI();
    inline static const campion::shop_scheduling::Instance* FromFFI(const campion::shop_scheduling::capi::Instance* ptr);
    inline static campion::shop_scheduling::Instance* FromFFI(campion::shop_scheduling::capi::Instance* ptr);
    inline static void operator delete(void* ptr);
private:
    Instance() = delete;
    Instance(const campion::shop_scheduling::Instance&) = delete;
    Instance(campion::shop_scheduling::Instance&&) noexcept = delete;
    Instance operator=(const campion::shop_scheduling::Instance&) = delete;
    Instance operator=(campion::shop_scheduling::Instance&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_shop_scheduling_Instance_D_HPP
