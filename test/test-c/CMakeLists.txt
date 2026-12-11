cmake_minimum_required(VERSION 3.16)
project(proto_packet_test LANGUAGES C)

# Sanitizers: AddressSanitizer & UndefinedBehaviorSanitizer, on the runtime & the tests
option(PP_SANITIZE "Build with AddressSanitizer & UndefinedBehaviorSanitizer" ON)
if(PP_SANITIZE)
    add_compile_options(-fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer)
    add_link_options(-fsanitize=address,undefined)
endif()

# Runtime: with the HTTP transport, which the tests call a server of their own with
add_subdirectory(../../dep/dep-c proto_packet)
if(NOT TARGET proto_packet_curl)
    message(FATAL_ERROR "the tests need libcurl, for the HTTP transport")
endif()
find_package(Threads REQUIRED)

# Tests
add_executable(
    test_c
    gen/names/packet.c
    gen/test/test.c
    tests/builders.c
    tests/enums.c
    tests/forms.c
    tests/json.c
    tests/levels.c
    tests/main.c
    tests/memory.c
    tests/messages.c
    tests/names.c
    tests/server.c
    tests/services.c
    tests/structs.c
    tests/support.c
    tests/variants.c
    tests/vectors.c
)
target_include_directories(test_c PRIVATE gen/names gen/test tests)
target_link_libraries(test_c PRIVATE proto_packet_curl Threads::Threads)
target_compile_definitions(
    test_c
    PRIVATE
    PACKET_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/encodings.jsonl"
    PACKET_SERVICE_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/services.jsonl"
    _POSIX_C_SOURCE=200809L
)
set_target_properties(test_c PROPERTIES C_STANDARD 11 C_STANDARD_REQUIRED ON C_EXTENSIONS OFF)

# Warnings: every warning is an error, in the runtime & the tests
set(
    PP_WARNINGS
    -Wall
    -Wextra
    -Wpedantic
    -Werror
    -Wcast-align
    -Wcast-qual
    -Wconversion
    -Wdouble-promotion
    -Wformat=2
    -Wmissing-prototypes
    -Wshadow
    -Wstrict-prototypes
    -Wundef
    -Wvla
)
target_compile_options(proto_packet PRIVATE ${PP_WARNINGS})
target_compile_options(proto_packet_curl PRIVATE ${PP_WARNINGS})
target_compile_options(test_c PRIVATE ${PP_WARNINGS})

enable_testing()
add_test(NAME test_c COMMAND test_c)
