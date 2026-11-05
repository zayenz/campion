# Writes the CMake package of the prebuilt archive. `just cpp-archive` runs this
# with CAMPION_VERSION, CAMPION_NATIVE_LIBS and CAMPION_PACKAGE_DIR.
include(CMakePackageConfigHelpers)
configure_file("${CMAKE_CURRENT_LIST_DIR}/CampionConfig.cmake.in" "${CAMPION_PACKAGE_DIR}/CampionConfig.cmake" @ONLY)
# Before 1.0 a breaking change bumps the minor version.
write_basic_package_version_file(
  "${CAMPION_PACKAGE_DIR}/CampionConfigVersion.cmake"
  VERSION "${CAMPION_VERSION}"
  COMPATIBILITY SameMinorVersion
)
