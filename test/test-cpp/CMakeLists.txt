cmake_minimum_required(VERSION 3.20)

project(proto_packet_test LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

option(PROTO_PACKET_SANITIZE "Runs the tests under AddressSanitizer and UBSan" ON)
option(PROTO_PACKET_LIBFUZZER "Builds the fuzz targets with libFuzzer, without the tests" OFF)

# MSVC: it has no UndefinedBehaviorSanitizer
if(MSVC)
    set(PROTO_PACKET_SANITIZE OFF)
endif()

# Warnings: every warning is an error
if(MSVC)
    add_compile_options(/W4 /WX /permissive- /utf-8 /bigobj /MP)
else()
    add_compile_options(
        -Wall -Wextra -Wpedantic -Werror -Wconversion -Wsign-conversion -Wshadow -Wold-style-cast
        -Wnon-virtual-dtor -Woverloaded-virtual -Wcast-align -Wdouble-promotion
    )
endif()

# Sanitizers: with the coverage of libFuzzer, which Apple's Clang doesn't have
if(PROTO_PACKET_SANITIZE)
    add_compile_options(
        -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
    )
    add_link_options(-fsanitize=address,undefined)
endif()
if(PROTO_PACKET_LIBFUZZER)
    include(CheckCXXSourceCompiles)
    set(CMAKE_REQUIRED_FLAGS -fsanitize=fuzzer)
    check_cxx_source_compiles(
        "#include <cstddef>
        #include <cstdint>
        extern \"C\" int LLVMFuzzerTestOneInput(const std::uint8_t*, std::size_t) { return 0; }"
        PROTO_PACKET_HAS_LIBFUZZER
    )
    unset(CMAKE_REQUIRED_FLAGS)
    if(NOT PROTO_PACKET_HAS_LIBFUZZER)
        message(FATAL_ERROR "the compiler has no libFuzzer, so set CXX to LLVM's clang++")
    endif()
    add_compile_options(-fsanitize=fuzzer-no-link)
endif()

# Runtime
add_subdirectory(../../dep/dep-cpp proto_packet)

# Checks: the checks of each type of the test schema, for the vectors and the fuzz targets
set(CHECK_SOURCES
    ${CMAKE_CURRENT_SOURCE_DIR}/src/test.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src/vectors_messages.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src/vectors_other_structs.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src/vectors_structs.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src/vectors_variants.cpp
)
add_library(type_checks OBJECT ${CHECK_SOURCES})
target_link_libraries(type_checks PUBLIC proto_packet::proto_packet)
target_include_directories(type_checks PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/schema
    ${CMAKE_CURRENT_SOURCE_DIR}/src
)

# Precompiled Headers: the generated code, whose templates take most of the time of each file
# - GCC isn't faster with them.
if(NOT CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    file(GLOB_RECURSE PRECOMPILED_HEADERS CONFIGURE_DEPENDS
        ${CMAKE_CURRENT_SOURCE_DIR}/generated/schema/*.hpp
    )
    target_precompile_headers(type_checks PRIVATE ${PRECOMPILED_HEADERS})
endif()

# Fuzz Targets: with libFuzzer, or with a driver that runs each input file once
if(NOT MSVC)
    set(FUZZ_DIR ${CMAKE_CURRENT_SOURCE_DIR}/../fuzz-cpp/fuzz_targets)
    foreach(target decode json setters)
        add_executable(fuzz_${target} ${FUZZ_DIR}/${target}.cpp)
        target_link_libraries(fuzz_${target} PRIVATE type_checks)
        target_include_directories(fuzz_${target} PRIVATE ${FUZZ_DIR}/support)
        if(PROTO_PACKET_LIBFUZZER)
            target_link_options(fuzz_${target} PRIVATE -fsanitize=fuzzer)
        else()
            target_sources(fuzz_${target} PRIVATE ${FUZZ_DIR}/support/driver.cpp)
        endif()
    endforeach()
endif()
if(PROTO_PACKET_LIBFUZZER)
    return()
endif()

# Vectors: the tests of the shared test vectors, which take as long to compile as all the others
add_executable(vectors
    ${CMAKE_CURRENT_SOURCE_DIR}/src/main.cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src/vectors_test.cpp
)
target_link_libraries(vectors PRIVATE type_checks)
target_compile_definitions(vectors PRIVATE
    PROTO_PACKET_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/encodings.jsonl"
    PROTO_PACKET_INVALID_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/invalid.jsonl"
    PROTO_PACKET_JSON_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/json.jsonl"
)

# HTTP: the transport and the server adapter, which the tests call each other with
if(NOT TARGET proto_packet::curl)
    message(FATAL_ERROR "the tests need libcurl, for the HTTP transport")
endif()
if(NOT TARGET proto_packet::httplib)
    message(FATAL_ERROR "the tests need cpp-httplib, for the HTTP server adapter")
endif()
find_package(Threads REQUIRED)

# Lint: the include folders of the server adapter, which the lint of the runtime's headers needs
file(GENERATE OUTPUT ${CMAKE_CURRENT_BINARY_DIR}/httplib-includes.txt
    CONTENT "$<JOIN:$<TARGET_PROPERTY:proto_packet_httplib,INTERFACE_INCLUDE_DIRECTORIES>,\n>\n"
)

# Tests: the generated code of the test schema, and the tests of it and of the runtime
file(GLOB TEST_SOURCES CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/src/*.cpp)
list(FILTER TEST_SOURCES EXCLUDE REGEX "/vectors_[a-z_]+\\.cpp$")
add_executable(tests ${TEST_SOURCES})
target_link_libraries(tests PRIVATE
    proto_packet::proto_packet proto_packet::curl proto_packet::httplib Threads::Threads
)
target_include_directories(tests PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/schema
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/coroutines
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/core
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/cards
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/game
)
target_precompile_headers(tests PRIVATE ${PRECOMPILED_HEADERS})
target_compile_definitions(tests PRIVATE
    PROTO_PACKET_SERVICE_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/services.jsonl"
)

enable_testing()
add_test(NAME tests COMMAND tests)
add_test(NAME vectors COMMAND vectors)
