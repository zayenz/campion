cmake_minimum_required(VERSION 3.22)
project(CampionArchiveConsumer LANGUAGES CXX)

find_package(Campion ${CAMPION_EXPECTED_VERSION} EXACT REQUIRED)

add_executable(consumer consumer.cpp)
target_link_libraries(consumer PRIVATE Campion::campion)
set_target_properties(consumer PROPERTIES CXX_EXTENSIONS OFF)
