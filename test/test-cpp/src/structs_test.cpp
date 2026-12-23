#include <cstdint>
#include <optional>
#include <vector>

#include "structs/nested/point.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "test.hpp"

using structs::nested::Point;
using structs::optional_fields::GeneralFields;
using structs::optional_fields::IntegerFields;

/// A struct is its fields in declaration order, with no header.
TEST(struct_encoding) {
    const Point point{.x = 1, .y = 2};
    CHECK_EQ(*proto_packet::encode(point), test::bytes("0100000002000000"));
    CHECK_EQ(*proto_packet::encoded_len(point), std::size_t{8});
    CHECK(*proto_packet::decode<Point>(test::bytes("0100000002000000")) == point);
    CHECK_EQ(*proto_packet::to_json(point), std::string(R"({"x":1,"y":2})"));
    CHECK(*proto_packet::from_json<Point>(R"({"y":2,"x":1})") == point);
}

/// A fixed-size struct is exactly its size.
TEST(struct_size) {
    CHECK_ERROR(proto_packet::decode<Point>(test::bytes("01000000020000")),
                proto_packet::Error::TooShort);
    CHECK_ERROR(proto_packet::decode<Point>(test::bytes("010000000200000000")),
                proto_packet::Error::TooLong);
}

/// A struct's fields are created with their defaults, and compared in declaration order.
TEST(struct_order) {
    const Point point;
    CHECK_EQ(point.x, 0U);
    CHECK_EQ(point.y, 0U);
    CHECK(Point{.x = 1, .y = 9} < Point{.x = 2, .y = 0});
    CHECK(Point{.x = 1, .y = 1} < Point{.x = 1, .y = 2});
    CHECK(Point{.x = 3, .y = 4} == Point{.x = 3, .y = 4});
}

/// An optional field has a presence bit, and an absent one is zeros.
TEST(struct_optional_fields) {
    IntegerFields fields;
    fields.three = 7;
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(fields);
    const IntegerFields decoded = *proto_packet::decode<IntegerFields>(bytes);
    CHECK(decoded == fields);
    CHECK(!decoded.one.has_value());
    CHECK(decoded.three == 7U);
    CHECK_EQ(*proto_packet::to_json(fields), std::string(R"({"three":7})"));

    // an absent value that isn't zeros isn't the one encoding
    std::vector<std::uint8_t> changed = bytes;
    changed[0] = 0xff;
    CHECK(!proto_packet::decode<IntegerFields>(changed).has_value());
}

/// A JSON object of a struct has each field that isn't optional, and no field twice.
TEST(struct_json_fields) {
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1})"), proto_packet::Error::MissingField);
    CHECK_ERROR(proto_packet::from_json<Point>(R"({"x":1,"x":1,"y":2})"),
                proto_packet::Error::RepeatedField);
    CHECK(*proto_packet::from_json<Point>(R"({"x":1,"y":2,"z":3})") == (Point{.x = 1, .y = 2}));
    CHECK(*proto_packet::from_json<GeneralFields>(R"({"one":null})") == GeneralFields{});
    CHECK_ERROR(proto_packet::from_json<GeneralFields>(R"({"one":null,"one":null})"),
                proto_packet::Error::RepeatedField);
    CHECK_ERROR(proto_packet::from_json<GeneralFields>(R"({"one":null,"one":true})"),
                proto_packet::Error::RepeatedField);
    CHECK_ERROR(proto_packet::from_json<GeneralFields>(R"({"one":true,"one":null})"),
                proto_packet::Error::RepeatedField);
}

/// A string is well-formed UTF-8, in the bytes and in the JSON.
TEST(struct_strings) {
    GeneralFields fields;
    fields.four = "caf\xc3\xa9";
    const std::vector<std::uint8_t> bytes = *proto_packet::encode(fields);
    CHECK(*proto_packet::decode<GeneralFields>(bytes) == fields);
    fields.four = "\xff";
    CHECK_ERROR(proto_packet::encode(fields), proto_packet::Error::InvalidUtf8);
    CHECK_ERROR(proto_packet::from_json<GeneralFields>("{\"four\":\"\xff\"}"),
                proto_packet::Error::InvalidUtf8);
}
