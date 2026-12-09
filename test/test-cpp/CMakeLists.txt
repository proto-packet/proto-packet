cmake_minimum_required(VERSION 3.20)

project(proto_packet_test LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

option(PROTO_PACKET_SANITIZE "Runs the tests under AddressSanitizer & UBSan" ON)

# Runtime
add_subdirectory(../../dep/dep-cpp proto_packet)

# Tests: the generated code of the test schema, & the tests of it & of the runtime
file(GLOB TEST_SOURCES CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/src/*.cpp)
add_executable(tests ${TEST_SOURCES})
target_link_libraries(tests PRIVATE proto_packet::proto_packet)
target_include_directories(tests PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/schema
    ${CMAKE_CURRENT_SOURCE_DIR}/generated/cpp
    ${CMAKE_CURRENT_SOURCE_DIR}/src
)
target_compile_definitions(tests PRIVATE
    PROTO_PACKET_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/encodings.jsonl"
    PROTO_PACKET_SERVICE_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/services.jsonl"
)
target_compile_options(tests PRIVATE
    -Wall -Wextra -Wpedantic -Werror -Wconversion -Wsign-conversion -Wshadow -Wold-style-cast
    -Wnon-virtual-dtor -Woverloaded-virtual -Wcast-align -Wdouble-promotion
)
if(PROTO_PACKET_SANITIZE)
    target_compile_options(tests PRIVATE
        -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer
    )
    target_link_options(tests PRIVATE -fsanitize=address,undefined)
endif()

enable_testing()
add_test(NAME tests COMMAND tests)
