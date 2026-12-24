cmake_minimum_required(VERSION 3.20)

project(proto_packet_test LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

option(PROTO_PACKET_SANITIZE "Runs the tests under AddressSanitizer & UBSan" ON)

# MSVC: it has no UndefinedBehaviorSanitizer
if(MSVC)
    set(PROTO_PACKET_SANITIZE OFF)
endif()

# Runtime: with the HTTP transport and the HTTP server adapter, which the tests call each other with
add_subdirectory(../../dep/dep-cpp proto_packet)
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
add_executable(tests ${TEST_SOURCES})
target_link_libraries(tests PRIVATE proto_packet::curl proto_packet::httplib Threads::Threads)
target_include_directories(tests PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/schema
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/coroutines
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/core
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/cards
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/dependencies/game
    ${CMAKE_CURRENT_SOURCE_DIR}/src
)
target_compile_definitions(tests PRIVATE
    PROTO_PACKET_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/encodings.jsonl"
    PROTO_PACKET_INVALID_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/invalid.jsonl"
    PROTO_PACKET_SERVICE_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/services.jsonl"
)
if(MSVC)
    target_compile_options(tests PRIVATE /W4 /WX /permissive- /utf-8 /bigobj /MP)
else()
    target_compile_options(tests PRIVATE
        -Wall -Wextra -Wpedantic -Werror -Wconversion -Wsign-conversion -Wshadow -Wold-style-cast
        -Wnon-virtual-dtor -Woverloaded-virtual -Wcast-align -Wdouble-promotion
    )
endif()
if(PROTO_PACKET_SANITIZE)
    target_compile_options(tests PRIVATE
        -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
    )
    target_link_options(tests PRIVATE -fsanitize=address,undefined)
endif()

enable_testing()
add_test(NAME tests COMMAND tests)
