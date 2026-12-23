#ifndef CAMPION_machine_scheduling_CarlierWorkspace_D_HPP
#define CAMPION_machine_scheduling_CarlierWorkspace_D_HPP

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
namespace capi { struct CarlierWorkspace; }
class CarlierWorkspace;
struct Statistics;
class SolveError;
} // namespace machine_scheduling
} // namespace campion



namespace campion::machine_scheduling {
namespace capi {
    struct CarlierWorkspace;
} // namespace capi
} // namespace

namespace campion::machine_scheduling {
/**
 * The buffers, the search state and the last result of Carlier's branch and bound
 * for 1|rj,qj|Cmax over spans of heads, processing times and tails. The tails
 * q_j = −d_j make the makespan the maximum lateness of 1|rj|Lmax. Once its buffers
 * have grown to the search's size, a solve of no larger search allocates nothing.
 * Before the first solve, and after a refused one, it holds the result of no jobs,
 * except that a refused time limit leaves the last result in place.
 */
class CarlierWorkspace {
public:

  inline static std::unique_ptr<campion::machine_scheduling::CarlierWorkspace> create();

  /**
   * Finds a schedule of least makespan max (S_j + p_j + q_j) for the jobs whose
   * heads r_j, processing times p_j and tails q_j the spans give, one entry per
   * job, in job order, within at most `time_limit` seconds and `node_limit`
   * search nodes, or `std::nullopt` for no limit. Each job starts at its head or
   * later. Times may be negative.
   */
  inline campion::diplomat::result<std::monostate, campion::machine_scheduling::SolveError> solve(campion::diplomat::span<const int64_t> heads, campion::diplomat::span<const int64_t> processing_times, campion::diplomat::span<const int64_t> tails, std::optional<double> time_limit, std::optional<uint64_t> node_limit);

  /**
   * The jobs of the best schedule found, in the order the machine runs them.
   */
  inline campion::diplomat::span<const size_t> sequence() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The start of each job in the best schedule found, in job order.
   */
  inline campion::diplomat::span<const int64_t> starts() const DIPLOMAT_LIFETIME_BOUND;

  /**
   * The makespan of the best schedule found, or none without jobs.
   */
  inline std::optional<int64_t> makespan() const;

  /**
   * The least bound of the nodes still open, or none without jobs. It equals the
   * makespan when the schedule is optimal and is below it otherwise.
   */
  inline std::optional<int64_t> lower_bound() const;

  /**
   * Whether the search closed every node, which proves the schedule optimal.
   */
  inline bool is_optimal() const;

  /**
   * The nodes the last solve evaluated, the root always among them, and the
   * seconds it took.
   */
  inline campion::machine_scheduling::Statistics statistics() const;

    inline const campion::machine_scheduling::capi::CarlierWorkspace* AsFFI() const;
    inline campion::machine_scheduling::capi::CarlierWorkspace* AsFFI();
    inline static const campion::machine_scheduling::CarlierWorkspace* FromFFI(const campion::machine_scheduling::capi::CarlierWorkspace* ptr);
    inline static campion::machine_scheduling::CarlierWorkspace* FromFFI(campion::machine_scheduling::capi::CarlierWorkspace* ptr);
    inline static void operator delete(void* ptr);
private:
    CarlierWorkspace() = delete;
    CarlierWorkspace(const campion::machine_scheduling::CarlierWorkspace&) = delete;
    CarlierWorkspace(campion::machine_scheduling::CarlierWorkspace&&) noexcept = delete;
    CarlierWorkspace operator=(const campion::machine_scheduling::CarlierWorkspace&) = delete;
    CarlierWorkspace operator=(campion::machine_scheduling::CarlierWorkspace&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_machine_scheduling_CarlierWorkspace_D_HPP
