#include <string>

#include "structs/nested/point.hpp"
#include "structs/optional_fields/general_fields.hpp"
#include "structs/optional_fields/integer_fields.hpp"
#include "test.hpp"

using structs::nested::Point;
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

/// A JSON number is an integer in the range of its type, & a large integer can be text.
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
}

/// A JSON string has its escapes, & a surrogate pair is one char.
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
