#pragma once

#include <campion/diplomat_runtime.hpp>

#include <cstdlib>
#include <iostream>
#include <source_location>
#include <utility>

/// The number of failed checks, which decides the test's exit code.
inline int failures = 0;

inline void expect(bool condition, std::source_location location = std::source_location::current()) {
    if (!condition) {
        std::cerr << location.file_name() << ':' << location.line() << ": check failed in " << location.function_name()
                  << '\n';
        ++failures;
    }
}

/// Returns the value of `result`, ending the test if it holds an error.
template <typename T, typename E>
T value_of(campion::diplomat::result<T, E> result, std::source_location location = std::source_location::current()) {
    auto value = std::move(result).ok();
    if (!value) {
        std::cerr << location.file_name() << ':' << location.line() << ": expected a value\n";
        std::exit(EXIT_FAILURE);
    }
    return std::move(*value);
}
