#ifndef CAMPION_project_scheduling_MultipassSchedule_D_HPP
#define CAMPION_project_scheduling_MultipassSchedule_D_HPP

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
namespace project_scheduling {
class Rule;
class Scheme;
} // namespace project_scheduling
} // namespace campion



namespace campion::project_scheduling {
namespace capi {
    struct MultipassSchedule;
} // namespace capi
} // namespace

namespace campion::project_scheduling {
/**
 * The best schedule of multipass, as `SgsSchedule` has it, with the scheme and rule
 * of the pass that built it.
 */
class MultipassSchedule {
public:

  inline campion::diplomat::span<const int64_t> starts() const DIPLOMAT_LIFETIME_BOUND;

  inline int64_t makespan() const;

  inline int64_t lower_bound() const;

  inline campion::project_scheduling::Scheme scheme() const;

  inline campion::project_scheduling::Rule rule() const;

    inline const campion::project_scheduling::capi::MultipassSchedule* AsFFI() const;
    inline campion::project_scheduling::capi::MultipassSchedule* AsFFI();
    inline static const campion::project_scheduling::MultipassSchedule* FromFFI(const campion::project_scheduling::capi::MultipassSchedule* ptr);
    inline static campion::project_scheduling::MultipassSchedule* FromFFI(campion::project_scheduling::capi::MultipassSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    MultipassSchedule() = delete;
    MultipassSchedule(const campion::project_scheduling::MultipassSchedule&) = delete;
    MultipassSchedule(campion::project_scheduling::MultipassSchedule&&) noexcept = delete;
    MultipassSchedule operator=(const campion::project_scheduling::MultipassSchedule&) = delete;
    MultipassSchedule operator=(campion::project_scheduling::MultipassSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_project_scheduling_MultipassSchedule_D_HPP
