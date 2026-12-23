#ifndef CAMPION_machine_scheduling_JpsWorkspace_D_HPP
#define CAMPION_machine_scheduling_JpsWorkspace_D_HPP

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
namespace capi { struct JpsWorkspace; }
class JpsWorkspace;
namespace capi { struct Schedule; }
class Schedule;
class SolveError;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct JpsWorkspace;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The buffers and the last result of Jackson's preemptive schedule on one machine,
 * for 1|rj,pmtn|Lmax over plain spans. Once its buffers have grown to the number of
 * jobs, a solve with no more jobs allocates nothing. Before the first solve, and
 * after a refused one, it holds the result of no jobs.
 */
class JpsWorkspace {
public:

  inline static std::unique_ptr<campion::machine_scheduling::JpsWorkspace> create();

  /**
   * Computes Jackson's preemptive schedule of the jobs whose release dates,
   * processing times and due dates the spans give, one entry per job, in job
   * order. Times may be negative.
   */
  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError> solve(campion::diplomat::span<const int64_t> release_dates, campion::diplomat::span<const int64_t> processing_times, campion::diplomat::span<const int64_t> due_dates);

  /**
   * The pieces in time order, each on machine 0. A job of positive processing
   * time has only positive pieces, and a job of zero processing time one empty
   * piece.
   */
  inline const campion::machine_scheduling::Schedule& schedule() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The completion C_j of each job, in job order.
   */
  inline campion::diplomat::span<const int64_t> completions() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The maximum lateness max (C_j − d_j), or none without jobs.
   */
  inline std::optional<int64_t> max_lateness() const;

  /**
   * The witness Ω in increasing order of job id, whose bound
   * min r(Ω) + p(Ω) − max d(Ω) equals the maximum lateness.
   */
  inline campion::diplomat::span<const size_t> witness() const DIPLOMAT_LIFETIME_BOUND;

    inline const campion::machine_scheduling::capi::JpsWorkspace* AsFFI() const;
    inline campion::machine_scheduling::capi::JpsWorkspace* AsFFI();
    inline static const campion::machine_scheduling::JpsWorkspace* FromFFI(const campion::machine_scheduling::capi::JpsWorkspace* ptr);
    inline static campion::machine_scheduling::JpsWorkspace* FromFFI(campion::machine_scheduling::capi::JpsWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    JpsWorkspace() = delete;
    JpsWorkspace(const campion::machine_scheduling::JpsWorkspace&) = delete;
    JpsWorkspace(campion::machine_scheduling::JpsWorkspace&&) noexcept = delete;
    JpsWorkspace operator=(const campion::machine_scheduling::JpsWorkspace&) = delete;
    JpsWorkspace operator=(campion::machine_scheduling::JpsWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_JpsWorkspace_D_HPP
