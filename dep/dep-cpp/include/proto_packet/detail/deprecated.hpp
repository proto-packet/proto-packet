#pragma once

// The start and end of code without the warnings of the uses of deprecated types and members.
//
// - The generated code uses them without a warning, and the code that uses it is still warned.
// - The runtime uses them only through the types its templates are given.
// - Clang and GCC both read the pragmas of GCC, and MSVC reads its own.
#ifdef __GNUC__
#define PROTO_PACKET_ALLOW_DEPRECATED_BEGIN \
    _Pragma("GCC diagnostic push") _Pragma("GCC diagnostic ignored \"-Wdeprecated-declarations\"")
#define PROTO_PACKET_ALLOW_DEPRECATED_END _Pragma("GCC diagnostic pop")
#elif defined(_MSC_VER)
#define PROTO_PACKET_ALLOW_DEPRECATED_BEGIN __pragma(warning(push)) __pragma(warning(disable : 4996))
#define PROTO_PACKET_ALLOW_DEPRECATED_END __pragma(warning(pop))
#else
#define PROTO_PACKET_ALLOW_DEPRECATED_BEGIN
#define PROTO_PACKET_ALLOW_DEPRECATED_END
#endif
