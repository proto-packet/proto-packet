cmake_minimum_required(VERSION 3.20)

project(proto_packet VERSION 0.2.0 LANGUAGES CXX)

# Runtime: a header-only library of C++20
add_library(proto_packet INTERFACE)
add_library(proto_packet::proto_packet ALIAS proto_packet)
target_include_directories(proto_packet INTERFACE
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>
)
target_compile_features(proto_packet INTERFACE cxx_std_20)

# Install: the headers & a package that `find_package(proto_packet)` finds
include(GNUInstallDirs)
install(DIRECTORY include/ DESTINATION ${CMAKE_INSTALL_INCLUDEDIR})
install(TARGETS proto_packet EXPORT proto_packet)
install(
    EXPORT proto_packet
    NAMESPACE proto_packet::
    FILE proto_packet-config.cmake
    DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/proto_packet
)

# The HTTP transport of clients in `proto_packet/curl.hpp`, with libcurl when it is found
find_package(CURL QUIET)
if(CURL_FOUND)
    add_library(proto_packet_curl INTERFACE)
    add_library(proto_packet::curl ALIAS proto_packet_curl)
    target_link_libraries(proto_packet_curl INTERFACE proto_packet CURL::libcurl)
endif()
