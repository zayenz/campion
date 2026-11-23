#ifndef CAMPION_graph_TwoSatFormula_D_HPP
#define CAMPION_graph_TwoSatFormula_D_HPP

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
namespace capi { struct TwoSatFormula; }
class TwoSatFormula;
class FormulaError;
} // namespace graph
} // namespace campion



namespace campion::graph {
namespace capi {
    struct TwoSatFormula;
} // namespace capi
} // namespace

namespace campion::graph {
/**
 * A 2-SAT formula, a conjunction of clauses that each hold one or two literals,
 * which never changes once it is built.
 */
class TwoSatFormula {
public:

  /**
   * Builds the formula whose clause `i` is `firsts[i] ∨ seconds[i]`, over variables
   * 1 to `variable_count`. Literal `v` is variable `v` and `-v` its negation, and a
   * clause of one literal `l` repeats it, as `l ∨ l`.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError> create(uint32_t variable_count, campion::diplomat::span<const int32_t> firsts, campion::diplomat::span<const int32_t> seconds);

  /**
   * Reads a DIMACS `p cnf` file whose clauses each hold one or two literals.
   * `input` holds the file's bytes, already decompressed.
   */
  inline static campion::diplomat::result<std::unique_ptr<campion::graph::TwoSatFormula>, campion::graph::FormulaError> read(campion::diplomat::span<const uint8_t> input);

  inline uint32_t variable_count() const;

  inline uint32_t clause_count() const;

    inline const campion::graph::capi::TwoSatFormula* AsFFI() const;
    inline campion::graph::capi::TwoSatFormula* AsFFI();
    inline static const campion::graph::TwoSatFormula* FromFFI(const campion::graph::capi::TwoSatFormula* ptr);
    inline static campion::graph::TwoSatFormula* FromFFI(campion::graph::capi::TwoSatFormula* ptr);
    inline static void operator delete(void* ptr);
private:
    TwoSatFormula() = delete;
    TwoSatFormula(const campion::graph::TwoSatFormula&) = delete;
    TwoSatFormula(campion::graph::TwoSatFormula&&) noexcept = delete;
    TwoSatFormula operator=(const campion::graph::TwoSatFormula&) = delete;
    TwoSatFormula operator=(campion::graph::TwoSatFormula&&) noexcept = delete;
    static void operator delete[](void*, size_t) = delete;
};

} // namespace
#endif // CAMPION_graph_TwoSatFormula_D_HPP
