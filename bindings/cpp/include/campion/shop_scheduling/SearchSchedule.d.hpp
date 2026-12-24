#ifndef CAMPION_shop_scheduling_SearchSchedule_D_HPP
#define CAMPION_shop_scheduling_SearchSchedule_D_HPP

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
namespace capi { struct Schedule; }
class Schedule;
struct Statistics;
class Status;
} // namespace shop_scheduling
} // namespace campion



namespace campion::shop_scheduling {
namespace capi {
    struct SearchSchedule;
} // namespace capi
} // namespace

namespace campion::shop_scheduling {
/**
 * The best schedule of tabu search or shifting bottleneck, whether the search proved
 * it optimal, a lower bound on the optimal makespan, and the search's effort.
 */
class SearchSchedule {
public:

  inline campion::shop_scheduling::Status status() const;

  inline const campion::shop_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * No schedule has a smaller makespan. It equals the makespan after `Optimal`
   * and is below it after `Feasible`.
   */
  inline int64_t lower_bound() const;

  /**
   * The nodes, which tabu search counts as iterations and shifting bottleneck as
   * Carlier nodes, and the seconds elapsed.
   */
  inline campion::shop_scheduling::Statistics statistics() const;

    inline const campion::shop_scheduling::capi::SearchSchedule* AsFFI() const;
    inline campion::shop_scheduling::capi::SearchSchedule* AsFFI();
    inline static const campion::shop_scheduling::SearchSchedule* FromFFI(const campion::shop_scheduling::capi::SearchSchedule* ptr);
    inline static campion::shop_scheduling::SearchSchedule* FromFFI(campion::shop_scheduling::capi::SearchSchedule* ptr);
    inline static void operator delete(void* ptr);
private:
    SearchSchedule() = delete;
    SearchSchedule(const campion::shop_scheduling::SearchSchedule&) = delete;
    SearchSchedule(campion::shop_scheduling::SearchSchedule&&) noexcept = delete;
    SearchSchedule operator=(const campion::shop_scheduling::SearchSchedule&) = delete;
    SearchSchedule operator=(campion::shop_scheduling::SearchSchedule&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_shop_scheduling_SearchSchedule_D_HPP
