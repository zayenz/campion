# Builds driver.cc against an ESPPRC checkout, out of that checkout's tree.
#
# `just espprc-reference` configures it with -DESPPRC_SOURCE_DIR=<checkout>. ESPPRC's own
# cmake/Dependencies.cmake supplies LEMON, fmt and spdlog. The recipe disables
# find_package for fmt and spdlog, so that the build fetches the versions that file pins
# (fmt 10.2.1, spdlog 1.14.1, LEMON 1.3.1) into the build directory instead of using
# whatever the machine has installed. The driver links no Python and no OpenMP, so the
# solver runs serially.
cmake_minimum_required(VERSION 3.22)
project(espprc_driver LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT ESPPRC_SOURCE_DIR)
  message(FATAL_ERROR "Set ESPPRC_SOURCE_DIR to an ESPPRC checkout")
endif()

include("${ESPPRC_SOURCE_DIR}/cmake/Dependencies.cmake")
# LEMON 1.3.1 declares `register` variables, which Clang refuses in C++17 unless told not to.
if(TARGET lemon)
  target_compile_options(lemon PUBLIC -Wno-register)
endif()

add_executable(
  espprc-driver
  driver.cc
  "${ESPPRC_SOURCE_DIR}/src/cc/bidirectional.cc"
  "${ESPPRC_SOURCE_DIR}/src/cc/digraph.cc"
  "${ESPPRC_SOURCE_DIR}/src/cc/labelling.cc"
  "${ESPPRC_SOURCE_DIR}/src/cc/preprocessing.cc"
  "${ESPPRC_SOURCE_DIR}/src/cc/ref_callback.cc"
  "${ESPPRC_SOURCE_DIR}/src/cc/search.cc"
)
target_include_directories(espprc-driver PRIVATE "${ESPPRC_SOURCE_DIR}" "${ESPPRC_SOURCE_DIR}/src/cc")
target_link_libraries(espprc-driver PRIVATE LEMON::lemon fmt::fmt spdlog::spdlog)
# The flags of ESPPRC's own extension build.
target_compile_options(espprc-driver PRIVATE -O3 -Wno-unused-function -Wno-uninitialized)
