#include <array>
#include <bit>
#include <cstdint>
#include <string>

#include <proto_packet/codec/collections.hpp>
#include <proto_packet/codec/scalars.hpp>
#include <proto_packet/codec/traits.hpp>

#include "structs/nested/point.hpp"
#include "structs/optional_fields/float_fields.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "test.hpp"

using structs::nested::Point;
using structs::optional_fields::FloatFields;
using structs::optional_fields::GeneralFields;
using structs::optional_fields::IntegerFields;

/// A JSON text is one value, with any white space around its tokens.
TEST(json_text) {
    CHECK(*proto_packet::from_json<Point>(" {\n\t\"x\" : 1 ,\r\"y\":2 } ") ==
          (Point{.x = 1, .y = 2}));
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1,"y":2} {})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1,"y":2,})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1,"y":2)"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<Point>(""), proto_packet::Error::InvalidJson);
}

/// A JSON number is an integer in the range of its type, and a large integer can be text.
TEST(json_numbers) {
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":-1,"y":2})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":4294967296,"y":2})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1.5,"y":2})"),
                proto_packet::Error::InvalidJson);
    IntegerFields fields;
    fields.four = 18446744073709551615U;
    fields.ten = proto_packet::i128{-1};
    const std::string json = *proto_packet::to_json(fields);
    CHECK_EQ(json, std::string(R"({"four":"18446744073709551615","ten":"-1"})"));
    CHECK(*proto_packet::from_json<IntegerFields>(json) == fields);
    CHECK(*proto_packet::from_json<IntegerFields>(R"({"four":18446744073709551615,"ten":"-1"})") ==
          fields);
    CHECK_ERROR(proto_packet::from_json<IntegerFields>(R"({"four":"+7"})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<IntegerFields>(R"({"ten":"+7"})"),
                proto_packet::Error::InvalidJson);
}

/// Hardening checks for float canonicalization, zero-run underflow, base64 sizing, and empty arrays.
TEST(json_hardening) {
    // negative zero and negative underflow canonicalize to +0.0
    float f = 1.0F;
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F32>("-0.0", f),
             proto_packet::Error::None);
    CHECK_EQ(std::bit_cast<std::uint32_t>(f), std::uint32_t{0});
    f = 1.0F;
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F32>("-1e-50", f),
             proto_packet::Error::None);
    CHECK_EQ(std::bit_cast<std::uint32_t>(f), std::uint32_t{0});
    double d = 1.0;
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F64>("-0.0", d),
             proto_packet::Error::None);
    CHECK_EQ(std::bit_cast<std::uint64_t>(d), std::uint64_t{0});

    // zero-run fractional floats do not misclassify as overflow
    d = 1.0;
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F64>("0.000000e999999", d),
             proto_packet::Error::None);
    CHECK_EQ(std::bit_cast<std::uint64_t>(d), std::uint64_t{0});
    const std::string small_nonzero = "0." + std::string(1000, '0') + "1e1000";
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F64>(small_nonzero, d),
             proto_packet::Error::None);
    CHECK(d == 0.1);
    CHECK_EQ(proto_packet::codec::read_json_from<proto_packet::codec::F64>("1e500", d),
             proto_packet::Error::InvalidJson);

    // fixed-size byte array rejects wrong base64 length without decoding full payload
    std::array<std::uint8_t, 3> fixed{};
    CHECK_EQ((proto_packet::codec::read_json_from<
                 proto_packet::codec::Array<proto_packet::codec::U8, 3>>(R"("AQID")", fixed)),
             proto_packet::Error::None);
    CHECK_EQ((proto_packet::codec::read_json_from<
                 proto_packet::codec::Array<proto_packet::codec::U8, 3>>(R"("AQIDBAUG")", fixed)),
             proto_packet::Error::InvalidJson);
    CHECK_EQ((proto_packet::codec::read_json_from<
                 proto_packet::codec::Array<proto_packet::codec::U8, 3>>(R"("AQ")", fixed)),
             proto_packet::Error::InvalidText);

    // zero-count end list rejects trailing bytes
    const std::array<std::uint8_t, 1> trailing = {0};
    CHECK_EQ(proto_packet::codec::read_entries(trailing, 0,
                                               [](std::size_t, proto_packet::Bytes) {
                                                   return proto_packet::Error::None;
                                               }),
             proto_packet::Error::TooLong);
}

/// A JSON string has its escapes, and a surrogate pair is one char.
TEST(json_strings) {
    GeneralFields fields;
    fields.four = "a\"\\\n\x01\xf0\x9f\x98\x80";
    const std::string json = *proto_packet::to_json(fields);
    CHECK_EQ(json, std::string("{\"four\":\"a\\\"\\\\\\n\\u0001\xf0\x9f\x98\x80\"}"));
    CHECK(*proto_packet::from_json<GeneralFields>(json) == fields);
    CHECK(*proto_packet::from_json<GeneralFields>(R"({"four":"a\"\\\n\u0001😀"})") == fields);
    CHECK_ERROR(proto_packet::from_json<GeneralFields>(R"({"four":"\ud83d"})"),
                proto_packet::Error::InvalidJson);
    CHECK_ERROR(proto_packet::from_json<GeneralFields>("{\"four\":\"\x01\"}"),
                proto_packet::Error::InvalidJson);
}

/// A JSON text that is cut short isn't read, wherever it is cut.
TEST(json_cut_short) {
    const std::string strings =
        R"({ "one" : true, "two": null, "four": "\"\\\/\b\f\n\r\t\u0041\ud83d\ude00é" })";
    CHECK_OK(proto_packet::from_json<GeneralFields>(strings));
    test::check_cut_json<GeneralFields>(strings);
    const std::string numbers = R"({"one":-1.25e+10,"two":0.5E-3})";
    CHECK_OK(proto_packet::from_json<FloatFields>(numbers));
    test::check_cut_json<FloatFields>(numbers);
}
