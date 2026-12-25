cmake_minimum_required(VERSION 3.16)
project(proto_packet_fuzz LANGUAGES C)

# libFuzzer: used when the compiler has it, and otherwise a driver runs each input file once
include(CheckCSourceCompiles)
set(CMAKE_REQUIRED_FLAGS -fsanitize=fuzzer)
check_c_source_compiles(
    "#include <stddef.h>
    #include <stdint.h>
    int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) { return data[0] + (int)size; }"
    PP_HAS_LIBFUZZER
)
unset(CMAKE_REQUIRED_FLAGS)
if(PP_HAS_LIBFUZZER)
    option(PP_LIBFUZZER "Build the targets with libFuzzer" ON)
else()
    option(PP_LIBFUZZER "Build the targets with libFuzzer" OFF)
endif()
if(PP_LIBFUZZER AND NOT PP_HAS_LIBFUZZER)
    message(FATAL_ERROR "the compiler has no libFuzzer, like Apple's clang: set CC to LLVM's clang")
endif()

# Sanitizers: AddressSanitizer and UndefinedBehaviorSanitizer, and the coverage of libFuzzer
add_compile_options(-fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer)
add_link_options(-fsanitize=address,undefined)
if(PP_LIBFUZZER)
    add_compile_options(-fsanitize=fuzzer-no-link)
endif()

# Runtime: without the HTTP transport
add_subdirectory(../../dep/dep-c proto_packet EXCLUDE_FROM_ALL)

# Support: the generated code of the test schema, and the checks of the C tests
add_library(
    fuzz_support
    STATIC
    ../test-c/gen/test/test.c
    ../test-c/tests/forms.c
    ../test-c/tests/support.c
)
target_include_directories(
    fuzz_support
    PUBLIC
    ../test-c/gen/test
    ../test-c/tests
    fuzz_targets/support
)
target_link_libraries(fuzz_support PUBLIC proto_packet)
target_compile_definitions(
    fuzz_support
    PRIVATE
    PACKET_VECTORS="${CMAKE_CURRENT_SOURCE_DIR}/../vectors/encodings.jsonl"
)

# Targets
set(PP_TARGETS decode json setters)
foreach(target ${PP_TARGETS})
    add_executable(${target} fuzz_targets/${target}.c)
    target_link_libraries(${target} PRIVATE fuzz_support)
    if(PP_LIBFUZZER)
        target_link_options(${target} PRIVATE -fsanitize=fuzzer)
    else()
        target_sources(${target} PRIVATE fuzz_targets/support/driver.c)
    endif()
endforeach()

# Warnings: every warning is an error, like in the C tests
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
foreach(target fuzz_support ${PP_TARGETS})
    target_compile_options(${target} PRIVATE ${PP_WARNINGS})
    target_compile_definitions(${target} PRIVATE _POSIX_C_SOURCE=200809L)
    set_target_properties(${target} PROPERTIES C_STANDARD 11 C_STANDARD_REQUIRED ON C_EXTENSIONS OFF)
endforeach()
