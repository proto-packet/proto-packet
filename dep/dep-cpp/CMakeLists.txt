cmake_minimum_required(VERSION 3.20)

project(proto_packet VERSION 0.4.0 LANGUAGES CXX)

# Runtime: a header-only library of C++20
include(GNUInstallDirs)
include(CMakePackageConfigHelpers)

if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
    set(PP_DEFAULT_INSTALL ON)
else()
    set(PP_DEFAULT_INSTALL OFF)
endif()
option(PROTO_PACKET_INSTALL "Generate install rules for proto_packet" ${PP_DEFAULT_INSTALL})

add_library(proto_packet INTERFACE)
add_library(proto_packet::proto_packet ALIAS proto_packet)
target_include_directories(proto_packet INTERFACE
    $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    $<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>
)
target_compile_features(proto_packet INTERFACE cxx_std_20)

# The math of `u128` and `i128` without `__int128`, as on a compiler without it
option(PROTO_PACKET_PORTABLE_INT128 "Does the math of u128 and i128 without __int128" OFF)
if(PROTO_PACKET_PORTABLE_INT128)
    target_compile_definitions(proto_packet INTERFACE PROTO_PACKET_PORTABLE_INT128)
endif()

# Install the headers, CMake package files and pkg-config file
if(PROTO_PACKET_INSTALL)
    install(DIRECTORY include/ DESTINATION ${CMAKE_INSTALL_INCLUDEDIR})
    install(TARGETS proto_packet EXPORT proto_packet-targets)

    set(PP_CMAKE_INSTALL_DIR "${CMAKE_INSTALL_LIBDIR}/cmake/proto_packet")
    install(
        EXPORT proto_packet-targets
        FILE proto_packet-targets.cmake
        NAMESPACE proto_packet::
        DESTINATION "${PP_CMAKE_INSTALL_DIR}"
    )

    configure_package_config_file(
        "${CMAKE_CURRENT_SOURCE_DIR}/cmake/proto_packet-config.cmake.in"
        "${CMAKE_CURRENT_BINARY_DIR}/proto_packet-config.cmake"
        INSTALL_DESTINATION "${PP_CMAKE_INSTALL_DIR}"
    )
    write_basic_package_version_file(
        "${CMAKE_CURRENT_BINARY_DIR}/proto_packet-config-version.cmake"
        VERSION "${PROJECT_VERSION}"
        COMPATIBILITY SameMinorVersion
        ARCH_INDEPENDENT
    )
    install(
        FILES
        "${CMAKE_CURRENT_BINARY_DIR}/proto_packet-config.cmake"
        "${CMAKE_CURRENT_BINARY_DIR}/proto_packet-config-version.cmake"
        DESTINATION "${PP_CMAKE_INSTALL_DIR}"
    )

    if(IS_ABSOLUTE "${CMAKE_INSTALL_INCLUDEDIR}")
        set(PP_PC_INCLUDEDIR "${CMAKE_INSTALL_INCLUDEDIR}")
    else()
        set(PP_PC_INCLUDEDIR "\${prefix}/${CMAKE_INSTALL_INCLUDEDIR}")
    endif()
    if(PROTO_PACKET_PORTABLE_INT128)
        set(PP_PC_DEFINES " -DPROTO_PACKET_PORTABLE_INT128")
    else()
        set(PP_PC_DEFINES "")
    endif()
    configure_file(
        "${CMAKE_CURRENT_SOURCE_DIR}/cmake/proto-packet-cpp.pc.in"
        "${CMAKE_CURRENT_BINARY_DIR}/proto-packet-cpp.pc"
        @ONLY
    )
    install(
        FILES "${CMAKE_CURRENT_BINARY_DIR}/proto-packet-cpp.pc"
        DESTINATION "${CMAKE_INSTALL_LIBDIR}/pkgconfig"
    )
endif()

# The HTTP transports of clients in `proto_packet/curl.hpp` and `proto_packet/async_curl.hpp`, with
# libcurl when it is found
find_package(CURL QUIET)
if(CURL_FOUND)
    add_library(proto_packet_curl INTERFACE)
    add_library(proto_packet::curl ALIAS proto_packet_curl)
    target_link_libraries(proto_packet_curl INTERFACE proto_packet CURL::libcurl)
endif()

# The HTTP server adapter of services in `proto_packet/httplib.hpp`, with cpp-httplib when it is found
# - Its CMake package is first, and then its pkg-config module, which is all that Debian and Ubuntu have.
find_package(httplib CONFIG QUIET)
if(TARGET httplib::httplib)
    set(PROTO_PACKET_HTTPLIB httplib::httplib)
else()
    find_package(PkgConfig QUIET)
    if(PKG_CONFIG_FOUND)
        pkg_check_modules(HTTPLIB QUIET IMPORTED_TARGET cpp-httplib)
        if(HTTPLIB_FOUND)
            set(PROTO_PACKET_HTTPLIB PkgConfig::HTTPLIB)
        endif()
    endif()
endif()
if(PROTO_PACKET_HTTPLIB)
    add_library(proto_packet_httplib INTERFACE)
    add_library(proto_packet::httplib ALIAS proto_packet_httplib)
    target_link_libraries(proto_packet_httplib INTERFACE proto_packet ${PROTO_PACKET_HTTPLIB})
endif()
