#ifndef CAMPION_Cancellation_D_HPP
#define CAMPION_Cancellation_D_HPP

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include <memory>
#include <functional>
#include <optional>
#include <cstdlib>
#include "diplomat_runtime.hpp"
namespace campion {
namespace capi { struct Cancellation; }
class Cancellation;
} // namespace campion



namespace campion {
namespace capi {
    struct Cancellation;
} // namespace capi
} // namespace

namespace campion {
/**
 * A handle that stops a running solve from another thread.
 *
 * Any thread may call `cancel` while a solve that holds the handle
 * runs, and the solve then stops as it would at its time limit. A solve
 * borrows the handle only for its call. Keep the handle alive until
 * every thread that may call `cancel` is done with it. Once cancelled,
 * it stays cancelled.
 */
class Cancellation {
public:

  /**
   * Returns a handle that nothing has cancelled.
   */
  inline static std::unique_ptr<campion::Cancellation> create();

  /**
   * Asks every solve that holds this handle to stop.
   */
  inline void cancel() const;

  /**
   * Returns whether the handle has been cancelled.
   */
  inline bool is_cancelled() const;

    inline const campion::capi::Cancellation* AsFFI() const;
    inline campion::capi::Cancellation* AsFFI();
    inline static const campion::Cancellation* FromFFI(const campion::capi::Cancellation* ptr);
    inline static campion::Cancellation* FromFFI(campion::capi::Cancellation* ptr);
    inline static void operator delete(void* ptr);
private:
    Cancellation() = delete;
    Cancellation(const campion::Cancellation&) = delete;
    Cancellation(campion::Cancellation&&) noexcept = delete;
    Cancellation operator=(const campion::Cancellation&) = delete;
    Cancellation operator=(campion::Cancellation&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_Cancellation_D_HPP
