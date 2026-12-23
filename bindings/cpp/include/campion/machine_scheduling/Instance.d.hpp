#ifndef CAMPION_machine_scheduling_Instance_D_HPP
#define CAMPION_machine_scheduling_Instance_D_HPP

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
namespace machine_scheduling {
namespace capi { struct Instance; }
class Instance;
class Objective;
class ReadError;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct Instance;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * A checked machine-scheduling instance. It never changes once it is built.
 */
class Instance {
public:

  /**
   * Reads an instance in Campion's native machine-scheduling format from the
   * file's bytes.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::machine_scheduling::Instance>, campion::machine_scheduling::ReadError> read(campion::diplomat::span<const uint8_t> input);

  inline size_t job_count() const;

  inline size_t machine_count() const;

  inline campion::machine_scheduling::Objective objective() const;

  /**
   * Whether both instances have the same machines, objective, jobs and
   * precedences, with the same ids.
   */
  inline bool equals(const campion::machine_scheduling::Instance& other) const;

    inline const campion::machine_scheduling::capi::Instance* AsFFI() const;
    inline campion::machine_scheduling::capi::Instance* AsFFI();
    inline static const campion::machine_scheduling::Instance* FromFFI(const campion::machine_scheduling::capi::Instance* ptr);
    inline static campion::machine_scheduling::Instance* FromFFI(campion::machine_scheduling::capi::Instance* ptr);
    inline static void operator delete(void* ptr);
private:
    Instance() = delete;
    Instance(const campion::machine_scheduling::Instance&) = delete;
    Instance(campion::machine_scheduling::Instance&&) noexcept = delete;
    Instance operator=(const campion::machine_scheduling::Instance&) = delete;
    Instance operator=(campion::machine_scheduling::Instance&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_Instance_D_HPP
