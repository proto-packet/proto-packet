#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "numbers/big_ints/big_int_case.hpp"
#include "numbers/big_ints/big_int_fields.hpp"
#include "numbers/big_ints/big_int_message.hpp"
#include "numbers/fixed/fixed_case.hpp"
#include "numbers/fixed/fixed_fields.hpp"
#include "numbers/fixed/fixed_message.hpp"
#include "numbers/fixed/prices.hpp"
#include "numbers/floats/float_case.hpp"
#include "numbers/floats/float_fields.hpp"
#include "numbers/floats/float_message.hpp"
#include "numbers/floats/halves.hpp"
#include "numbers/floats/quads.hpp"
#include "numbers/probabilities/odds.hpp"
#include "numbers/probabilities/probability_case.hpp"
#include "numbers/probabilities/probability_fields.hpp"
#include "numbers/probabilities/probability_message.hpp"

#include "fields.hpp"
#include "test.hpp"

using numbers::big_ints::BigIntCase;
using numbers::big_ints::BigIntFields;
using numbers::big_ints::BigIntMessage;
using numbers::fixed::FixedCase;
using numbers::fixed::FixedFields;
using numbers::fixed::FixedMessage;
using numbers::fixed::Prices;
using numbers::floats::FloatCase;
using numbers::floats::FloatFields;
using numbers::floats::FloatMessage;
using numbers::floats::Halves;
using numbers::floats::Quads;
using numbers::probabilities::Odds;
using numbers::probabilities::ProbabilityCase;
using numbers::probabilities::ProbabilityFields;
using numbers::probabilities::ProbabilityMessage;
using proto_packet::BigInt;
using proto_packet::BigIntRef;
using proto_packet::Error;
using proto_packet::Float128;
using proto_packet::Float16;
using proto_packet::i128;
using proto_packet::Probability16;
using proto_packet::Probability32;
using proto_packet::Probability8;
using proto_packet::u128;

namespace codec = proto_packet::codec;

namespace {

/// Creates the `f16` of the `bits`.
Float16 half(std::uint16_t bits) {
    const std::optional<Float16> value = Float16::from_bits(bits);
    CHECK(value.has_value());
    return *value;
}

/// Creates the `f128` of the `bits`.
Float128 quad(u128 bits) {
    const std::optional<Float128> value = Float128::from_bits(bits);
    CHECK(value.has_value());
    return *value;
}

/// Creates the `f128` of the `text`.
Float128 quad_text(std::string_view text) {
    const std::optional<Float128> value = Float128::from_text(text);
    CHECK(value.has_value());
    return *value;
}

/// Creates the `u128` of its `high` and `low` halves.
constexpr u128 wide(std::uint64_t high, std::uint64_t low) {
    return static_cast<u128>(high) << 64 | low;
}

/// The bits of the largest `f128`.
constexpr u128 quad_max = wide(0x7FFEFFFFFFFFFFFF, 0xFFFFFFFFFFFFFFFF);

/// The bits of the `f128` 1.
constexpr u128 quad_one = static_cast<u128>(0x3FFF) << 112;

/// The sign bit of an `f128`.
constexpr u128 quad_sign = static_cast<u128>(1) << 127;

/// A price, a decimal of 10 digits with 2 after the point.
using Price = proto_packet::Fixed<10, 2>;

/// The codec of a price.
using PriceCodec = codec::FixedCodec<10, 2>;

/// Creates the decimal of the `scaled` integer.
template <std::uint32_t P, std::uint32_t S>
proto_packet::Fixed<P, S> fixed(typename proto_packet::Fixed<P, S>::Scaled scaled) {
    const std::optional<proto_packet::Fixed<P, S>> value =
        proto_packet::Fixed<P, S>::from_scaled(scaled);
    CHECK(value.has_value());
    return *value;
}

/// Creates the decimal of the `text`.
template <std::uint32_t P, std::uint32_t S>
proto_packet::Fixed<P, S> fixed_text(std::string_view text) {
    const std::optional<proto_packet::Fixed<P, S>> value =
        proto_packet::Fixed<P, S>::from_text(text);
    CHECK(value.has_value());
    return *value;
}

/// Creates the price of the `text`.
Price price(std::string_view text) {
    return fixed_text<10, 2>(text);
}

/// The largest integer of 38 digits.
constexpr i128 max_38 = static_cast<i128>(proto_packet::detail::pow10(38) - 1);

/// The `f16` values at the edges: NaN, the infinities, the largest, a subnormal and 0.
std::vector<Float16> half_edges() {
    return {Float16::nan(), Float16::infinity(), Float16::neg_infinity(), half(0x7BFF),
            half(0x0001), half(0x03FF), half(0x0000), half(0xBC00)};
}

/// The `f128` values at the edges: NaN, the infinities, the largest, a subnormal and 0.
std::vector<Float128> quad_edges() {
    return {Float128::nan(),
            Float128::infinity(),
            Float128::neg_infinity(),
            quad(quad_max),
            quad(1),
            quad(wide(0x0000FFFFFFFFFFFF, 0xFFFFFFFFFFFFFFFF)),
            quad(0),
            quad(quad_one | quad_sign)};
}

/// Gets the JSON of the `value` of the codec `C`.
template <typename C>
std::string json_of(const typename C::Value& value) {
    std::string text;
    CHECK_EQ(codec::write_json_to<C>(value, text), Error::None);
    return text;
}

/// Reads the JSON `text` of a value of the codec `C`.
template <typename C>
proto_packet::Result<typename C::Value> from_json(std::string_view text) {
    proto_packet::Result<typename C::Value> result(std::in_place);
    result.fail(codec::read_json_from<C>(text, *result));
    return result;
}

/// Checks every form of the native `value` of a generated type.
template <typename T>
void check_value_forms(const T& value) {
    test::check_forms<T>(test::encoded(value));
}

/// Joins the `parts` of bytes.
std::vector<std::uint8_t> join(std::initializer_list<std::vector<std::uint8_t>> parts) {
    std::vector<std::uint8_t> bytes;
    for (const std::vector<std::uint8_t>& part : parts) {
        bytes.insert(bytes.end(), part.begin(), part.end());
    }
    return bytes;
}

/// Gets the little-endian bytes of the `value`.
template <typename T>
std::vector<std::uint8_t> le(T value) {
    std::vector<std::uint8_t> bytes(sizeof(T));
    proto_packet::detail::store(bytes.data(), value);
    return bytes;
}

} // namespace

/// The nearest `f16` to an `f64`, with ties to even, and its shortest text.
TEST(float16_conversions) {
    const std::array<std::pair<double, std::uint16_t>, 21> test_cases = {{
        {1.0, 0x3C00},
        {-2.0, 0xC000},
        {0.1, 0x2E66},
        {65504.0, 0x7BFF},
        {65519.99, 0x7BFF},
        {65520.0, 0x7C00},
        {1e10, 0x7C00},
        {-1e10, 0xFC00},
        {0x1p-24, 0x0001},
        {0x1p-25, 0x0000},
        {0x1p-25 * 1.000001, 0x0001},
        {3.0 * 0x1p-25, 0x0002},
        {0x1p-14, 0x0400},
        {0x1p-14 - 0x1p-24, 0x03FF},
        {1.0 + 0x1p-11, 0x3C00},
        {1.0 + 3.0 * 0x1p-11, 0x3C02},
        {-0.0, 0x0000},
        {std::numeric_limits<double>::quiet_NaN(), 0x7E00},
        {std::numeric_limits<double>::infinity(), 0x7C00},
        {-std::numeric_limits<double>::infinity(), 0xFC00},
        {1e-300, 0x0000},
    }};
    for (const auto& [value, bits] : test_cases) {
        CHECK_EQ(Float16::from_f64(value).to_bits(), bits);
    }

    // an `f16` is exact as an `f32` and an `f64`, and its shortest `f64` reads back as it
    for (std::uint32_t bits = 0; bits <= 0xFFFF; ++bits) {
        const std::optional<Float16> value = Float16::from_bits(static_cast<std::uint16_t>(bits));
        if (value) {
            CHECK(Float16::from_f64(value->to_f64()) == *value);
            CHECK(Float16::from_f32(value->to_f32()) == *value);
            CHECK(Float16::from_f64(value->to_shortest_f64()) == *value);
        }
    }

    // the JSON of an `f16` is its shortest decimal
    const std::array<std::pair<std::uint16_t, std::string_view>, 8> texts = {{
        {0x2E66, "0.1"},
        {0x7BFF, "65500.0"},
        {0x3C01, "1.001"},
        {0x0001, "6e-8"},
        {0x2400, "0.01563"},
        {0x1400, "0.000977"},
        {0x7E00, R"("NaN")"},
        {0xFC00, R"("-Infinity")"},
    }};
    for (const auto& [bits, text] : texts) {
        CHECK_EQ(json_of<codec::F16>(half(bits)), std::string(text));
    }
}

/// `-0.0` and any NaN but the one NaN aren't `f16` values, and an `f16` is ordered by number.
TEST(float16_validation_and_order) {
    const std::array<std::pair<std::uint16_t, bool>, 8> test_cases = {{
        {0x0000, true},
        {0x8000, false},
        {0x7C00, true},
        {0x7E00, true},
        {0x7E01, false},
        {0x7C01, false},
        {0xFE00, false},
        {0x8001, true},
    }};
    for (const auto& [bits, is_valid] : test_cases) {
        CHECK_EQ(Float16::is_valid_bits(bits), is_valid);
        CHECK_EQ(Float16::from_bits(bits).has_value(), is_valid);
    }
    CHECK(Float16::from_bits_normalized(0x8000) == half(0));
    CHECK(Float16::from_bits_normalized(0xFE01) == Float16::nan());

    const std::array<Float16, 7> ordered = {
        Float16::neg_infinity(),
        half(0xBC00),
        half(0x8001),
        half(0x0000),
        half(0x0001),
        Float16::infinity(),
        Float16::nan(),
    };
    for (std::size_t i = 1; i < ordered.size(); ++i) {
        CHECK(ordered[i - 1] < ordered[i]);
    }
}

/// An `f64` is exact as an `f128`, and the nearest `f64` to an `f128` has ties to even.
TEST(float128_conversions) {
    const double max = std::numeric_limits<double>::max();
    const u128 max_exp = static_cast<u128>(0x43FE) << 112;
    const u128 fraction = (static_cast<u128>(1) << 112) - 1;
    const std::array<std::pair<double, u128>, 8> test_cases = {{
        {1.0, quad_one},
        {-1.0, quad_one | quad_sign},
        {0.5, static_cast<u128>(0x3FFE) << 112},
        {-0.0, 0},
        {std::numeric_limits<double>::quiet_NaN(), Float128::nan_bits},
        {std::numeric_limits<double>::infinity(), Float128::exp_mask},
        {std::numeric_limits<double>::denorm_min(), static_cast<u128>(16383 - 1074) << 112},
        {max, max_exp | (fraction & ~((static_cast<u128>(1) << 60) - 1))},
    }};
    for (const auto& [value, bits] : test_cases) {
        const Float128 float128 = Float128::from_f64(value);
        CHECK(float128.to_bits() == bits);
        const double back = float128.to_f64();
        CHECK(std::isnan(value) ? std::isnan(back) : back == value);
    }

    const u128 tie = quad_one | static_cast<u128>(1) << 59;
    const double epsilon = std::numeric_limits<double>::epsilon();
    const double infinity = std::numeric_limits<double>::infinity();
    const u128 low = static_cast<u128>(16383 - 1075) << 112;
    const std::array<std::pair<u128, double>, 8> nearest = {{
        {tie, 1.0},
        {tie | 1, 1.0 + epsilon},
        {tie | static_cast<u128>(1) << 60, 1.0 + 2.0 * epsilon},
        {quad_max, infinity},
        {1, 0.0},
        {low, 0.0},
        {low | 1, std::numeric_limits<double>::denorm_min()},
        {max_exp | (fraction & ~((static_cast<u128>(1) << 59) - 1)), infinity},
    }};
    for (const auto& [bits, value] : nearest) {
        CHECK(quad(bits).to_f64() == value);
    }
}

/// The text of an `f128` is its shortest decimal, laid out like an `f64` in JSON.
TEST(float128_text) {
    const std::array<std::pair<u128, std::string_view>, 8> test_cases = {{
        {0, "0.0"},
        {quad_one, "1.0"},
        {quad_one | quad_sign, "-1.0"},
        {wide(0x3FFB999999999999, 0x999999999999999A), "0.1"},
        {static_cast<u128>(0x3FFE) << 112, "0.5"},
        {Float128::nan_bits, "NaN"},
        {Float128::exp_mask, "Infinity"},
        {static_cast<u128>(0xFFFF) << 112, "-Infinity"},
    }};
    for (const auto& [bits, text] : test_cases) {
        CHECK_EQ(quad(bits).to_text(), std::string(text));
        CHECK(quad_text(text) == quad(bits));
    }
    const std::array<std::pair<std::string_view, std::string_view>, 15> texts = {{
        {"1e15", "1000000000000000.0"},
        {"1e16", "1e+16"},
        {"12345.678", "12345.678"},
        {"0.00001", "0.00001"},
        {"0.000001", "1e-6"},
        {"-1.5e-300", "-1.5e-300"},
        {"1.189731495357231765085759326628007e4932", "1.189731495357231765085759326628007e+4932"},
        {"6.475175119438025110924438958227647e-4966", "6e-4966"},
        {"1e5000", "Infinity"},
        {"-1e5000", "-Infinity"},
        {"1e-5000", "0.0"},
        {"-0", "0.0"},
        {"0012.50", "12.5"},
        {"3.3e-4966", "6e-4966"},
        {"3.2e-4966", "0.0"},
    }};
    for (const auto& [text, expected] : texts) {
        CHECK_EQ(quad_text(text).to_text(), std::string(expected));
    }
    CHECK(quad_text("1.189731495357231765085759326628007e4932").to_bits() == quad_max);
    CHECK(quad_text("6e-4966").to_bits() == 1);

    // every edge, and the `f128` of each `f64`, is read back from its text
    for (const Float128 value : quad_edges()) {
        CHECK(quad_text(value.to_text()) == value);
    }
    for (const double value : {0.1, 1.0 / 3.0, 2.0 / 3.0, 1e-310, 123456789.0,
                               std::numeric_limits<double>::max(),
                               std::numeric_limits<double>::min()}) {
        const Float128 float128 = Float128::from_f64(value);
        CHECK(quad_text(float128.to_text()) == float128);
    }

    // long decimals with over 1000 significant digits and large zero runs round accurately
    const std::string long_one = "1." + std::string(11650, '0') + "1";
    CHECK(quad_text(long_one) == quad(quad_one));
    const std::string zero_frac = "0." + std::string(5000, '0') + "1e5001";
    CHECK(quad_text(zero_frac) == quad(quad_one));
    const std::string zero_int = "1" + std::string(5000, '0') + "e-5000";
    CHECK(quad_text(zero_int) == quad(quad_one));

    // asymmetric power of 2 uses exact shorter upper half-ULP
    const Float128 pow2 = quad(static_cast<u128>(16383 - 20) << 112);
    CHECK(quad_text(pow2.to_text()) == pow2);

    // text that isn't a number is rejected
    for (const std::string_view text :
         {"", "-", "1.", ".5", "1e", "1e+", "+1", " 1", "1 ", "0x1", "inf", "nan", "1,5"}) {
        CHECK(!Float128::from_text(text).has_value());
    }
}

/// `-0.0` and any NaN but the one NaN aren't `f128` values, and an `f128` is ordered by number.
TEST(float128_validation_and_order) {
    const std::array<std::pair<u128, bool>, 6> test_cases = {{
        {0, true},
        {quad_sign, false},
        {Float128::nan_bits, true},
        {Float128::nan_bits | 1, false},
        {Float128::nan_bits | quad_sign, false},
        {Float128::exp_mask | 1, false},
    }};
    for (const auto& [bits, is_valid] : test_cases) {
        CHECK_EQ(Float128::is_valid_bits(bits), is_valid);
    }
    const std::array<Float128, 6> ordered = {
        Float128::neg_infinity(),
        quad(quad_one | quad_sign),
        quad(0),
        quad(1),
        Float128::infinity(),
        Float128::nan(),
    };
    for (std::size_t i = 1; i < ordered.size(); ++i) {
        CHECK(ordered[i - 1] < ordered[i]);
    }
}

/// Every form handles `f16` and `f128` values, which are their little-endian bits.
TEST(float_forms) {
    const Halves halves{.a = half(0x3C00), .b = Float16::nan()};
    check_value_forms(halves);
    const Quads quads{.a = quad(quad_max), .b = Float128::neg_infinity()};
    check_value_forms(quads);

    check_value_forms(FloatFields{});
    FloatFields fields;
    fields.one = half(0x2E66);
    fields.two = quad_text("0.1");
    fields.three = half(0x0001);
    fields.four = quad(1);
    fields.five = half_edges();
    fields.six = {Float128::nan(), quad(quad_max)};
    const std::vector<Float16> halves_edges = half_edges();
    const std::vector<Float128> quads_edges = quad_edges();
    fields.seven.insert(halves_edges.begin(), halves_edges.end());
    for (std::size_t i = 0; i < quads_edges.size(); ++i) {
        fields.eight.emplace(quads_edges[i], halves_edges[i]);
    }
    fields.nine = {halves, Halves{.a = half(0x7BFF), .b = half(0x8001)}};
    fields.ten = {quads, Quads{.a = quad(1), .b = quad(0)}};
    check_value_forms(fields);

    for (const Float16 edge : half_edges()) {
        FloatMessage message;
        message.one = edge;
        check_value_forms(message);
        check_value_forms(FloatCase{.value = FloatCase::Half{.value = edge}});
    }
    for (const Float128 edge : quad_edges()) {
        FloatMessage message;
        message.two = edge;
        message.three = std::vector<Float128>{edge, quad(quad_one)};
        check_value_forms(message);
        check_value_forms(FloatCase{.value = FloatCase::Quad{.value = edge}});
    }

    CHECK_EQ(test::encoded(FloatCase{.value = FloatCase::Half{.value = half(0x3C00)}}),
             test::bytes("0100003c"));
    CHECK_EQ(test::encoded(FloatCase{.value = FloatCase::Quad{.value = quad(quad_one)}}),
             join({{2, 0}, le(quad_one)}));
}

/// `-0.0` and a NaN with the wrong bits are rejected wherever they are.
TEST(float_validation) {
    const std::vector<std::uint8_t> one = le<std::uint16_t>(0x3C00);
    for (const std::uint16_t bits : std::array<std::uint16_t, 3>{0x8000, 0x7E01, 0xFE00}) {
        const std::vector<std::uint8_t> bad = le(bits);
        CHECK_ERROR(proto_packet::decode<Halves>(join({one, bad})), Error::InvalidFloat);
        CHECK_EQ(codec::check_value<codec::List<codec::F16>>(bad), Error::InvalidFloat);
        CHECK_EQ(codec::check_value<codec::List<codec::Type<Halves>>>(join({one, one, one, bad})),
                 Error::InvalidFloat);
        CHECK_ERROR(proto_packet::decode<FloatCase>(join({{1, 0}, bad})), Error::InvalidFloat);
    }
    const std::vector<std::uint8_t> quad_one_bytes = le(quad_one);
    for (const u128 bits : {quad_sign, Float128::nan_bits | 1}) {
        const std::vector<std::uint8_t> bad = le(bits);
        CHECK_ERROR(proto_packet::decode<Quads>(join({quad_one_bytes, bad})), Error::InvalidFloat);
        CHECK_EQ(codec::check_value<codec::List<codec::F128>>(bad), Error::InvalidFloat);
        CHECK_EQ(codec::check_value<codec::List<codec::Type<Quads>>>(join({bad, quad_one_bytes})),
                 Error::InvalidFloat);
        CHECK_ERROR(proto_packet::decode<FloatCase>(join({{2, 0}, bad})), Error::InvalidFloat);
    }

    // the fields of a struct and of a message
    FloatFields fields;
    fields.one = half(0x3C00);
    fields.two = quad(quad_one);
    fields.three = half(0x3C00);
    fields.six = {quad(quad_one), quad(quad_one)};
    const std::vector<std::uint8_t> bytes = test::encoded(fields);
    for (const auto& [offset, size] : std::array<std::pair<std::size_t, std::size_t>, 4>{
             {{0, 2}, {2, 16}, {18, 2}, {36, 16}}}) {
        std::vector<std::uint8_t> invalid = bytes;
        std::fill_n(invalid.begin() + static_cast<std::ptrdiff_t>(offset), size - 1, 0);
        invalid[offset + size - 1] = 0x80;
        CHECK_ERROR(proto_packet::decode<FloatFields>(invalid), Error::InvalidFloat);
        CHECK_ERROR(numbers::floats::FloatFieldsRef::from_bytes(invalid), Error::InvalidFloat);
    }
    FloatMessage message;
    message.two = quad(quad_one);
    std::vector<std::uint8_t> encoded = test::encoded(message);
    const std::vector<std::uint8_t> sign = le(quad_sign);
    std::ranges::copy(sign, encoded.end() - 16);
    CHECK_ERROR(numbers::floats::FloatMessageRef::from_bytes(encoded), Error::InvalidFloat);
}

/// An `f16` is the number of its shortest decimal in JSON, and an `f128` is the text of it.
TEST(float_json) {
    FloatMessage message;
    message.one = half(0x2E66);
    message.two = quad_text("0.1");
    message.three =
        std::vector<Float128>{Float128::nan(), Float128::neg_infinity(), quad(quad_max)};
    CHECK_EQ(*proto_packet::to_json(message),
             std::string(R"({"one":0.1,"two":"0.1","three":["NaN","-Infinity",)"
                         R"("1.189731495357231765085759326628007e+4932"]})"));

    // a number is read as the nearest `f16`, and a finite one past the largest is rejected
    CHECK(*from_json<codec::F16>("0.1000001") == half(0x2E66));
    CHECK(*from_json<codec::F16>("65519") == half(0x7BFF));
    CHECK(*from_json<codec::F16>("-2") == half(0xC000));
    CHECK(*from_json<codec::F16>(R"("-Infinity")") == Float16::neg_infinity());
    CHECK_ERROR(from_json<codec::F16>("65520"), Error::InvalidJson);
    CHECK_ERROR(from_json<codec::F16>("1e300"), Error::InvalidJson);
    CHECK_ERROR(from_json<codec::F16>(R"("1.0")"), Error::InvalidJson);

    // an `f128` is never a number, which would lose its precision
    CHECK(*from_json<codec::F128>(R"("0.1")") == quad_text("0.1"));
    CHECK_ERROR(from_json<codec::F128>("0.1"), Error::InvalidJson);
    CHECK_ERROR(from_json<codec::F128>(R"("0.1x")"), Error::InvalidJson);

    // a map of `f128` keys is a list of entries, since a float isn't a text key
    FloatFields fields;
    fields.seven.insert(half(0x3C00));
    fields.eight.emplace(quad(quad_one), half(0x3C00));
    const std::string json = *proto_packet::to_json(fields);
    CHECK(json.find(R"("eight":[["1.0",1.0]])") != std::string::npos);
    CHECK(*proto_packet::from_json<FloatFields>(json) == fields);
}

/// A decimal is a scaled integer of at most `P` digits, which is ordered by number.
TEST(fixed_decimals) {
    using Wide = proto_packet::Fixed<38, 10>;
    CHECK_EQ(Price::max_scaled, std::int64_t{9999999999});
    CHECK(proto_packet::Fixed<38, 0>::max_scaled == max_38);
    CHECK_EQ((fixed<10, 2>(1250).scaled()), std::int64_t{1250});
    CHECK(fixed<10, 2>(-9999999999) == price("-99999999.99"));
    CHECK(!Price::from_scaled(10000000000).has_value());
    CHECK(!Wide::from_scaled(max_38 + 1).has_value());
    CHECK(!Wide::from_scaled(-max_38 - 1).has_value());
    CHECK(Price() == fixed<10, 2>(0));
    CHECK(price("12.5").to_f64() == 12.5);
    CHECK(price("-1.00") < price("-0.99"));
    CHECK(price("-0.01") < price("0"));
    CHECK(price("0.99") < price("1"));
}

/// The text of a decimal has exactly `S` digits after the point, and shorter text is read.
TEST(fixed_text) {
    const std::array<std::pair<std::int64_t, std::string_view>, 6> test_cases = {{
        {0, "0.00"},
        {1250, "12.50"},
        {-5, "-0.05"},
        {-100, "-1.00"},
        {9999999999, "99999999.99"},
        {-9999999999, "-99999999.99"},
    }};
    for (const auto& [scaled, text] : test_cases) {
        const Price value = fixed<10, 2>(scaled);
        CHECK_EQ(value.to_text(), std::string(text));
        CHECK(Price::from_text(text) == value);
    }
    CHECK_EQ((fixed<5, 0>(-12).to_text()), std::string("-12"));
    CHECK_EQ((fixed<38, 38>(-max_38).to_text()), "-0." + std::string(38, '9'));
    CHECK_EQ((fixed<38, 0>(max_38).to_text()), std::string(38, '9'));

    // no rounding is done, so more digits after the point are rejected
    const std::array<std::pair<std::string_view, std::optional<std::int64_t>>, 16> texts = {{
        {"12", 1200},
        {"12.5", 1250},
        {"-0", 0},
        {"-0.00", 0},
        {"007.10", 710},
        {"12.505", std::nullopt},
        {"100000000", std::nullopt},
        {"", std::nullopt},
        {"-", std::nullopt},
        {"12.", std::nullopt},
        {".5", std::nullopt},
        {"+1", std::nullopt},
        {"1e2", std::nullopt},
        {" 1", std::nullopt},
        {"1-", std::nullopt},
        {"1.2.3", std::nullopt},
    }};
    for (const auto& [text, scaled] : texts) {
        const std::optional<Price> value = Price::from_text(text);
        CHECK_EQ(value.has_value(), scaled.has_value());
        if (value && scaled) {
            CHECK_EQ(value->scaled(), *scaled);
        }
    }
    CHECK(!proto_packet::Fixed<5, 0>::from_text("1.5").has_value());
}

/// Every form handles decimals, which are a little-endian `i64` up to 18 digits and an `i128` past.
TEST(fixed_forms) {
    const Prices prices{.low = price("9.99"), .high = price("99999999.99")};
    check_value_forms(prices);

    check_value_forms(FixedFields{});
    FixedFields fields;
    fields.one = fixed<18, 2>(-999999999999999999);
    fields.two = fixed<19, 2>(9999999999999999999U);
    fields.three = fixed<38, 38>(-max_38);
    fields.four = fixed<1, 0>(9);
    fields.five = price("-0.01");
    fields.six = {price("1"), price("-99999999.99")};
    fields.seven = {fixed<30, 10>(static_cast<i128>(proto_packet::detail::pow10(30) - 1)), {}};
    for (const std::string_view text : {"-99999", "0", "99999"}) {
        fields.eight.insert(fixed_text<5, 0>(text));
    }
    fields.nine.emplace(price("0.01"), fixed_text<20, 5>("-1.00001"));
    fields.ten = {prices, Prices{.low = price("-1"), .high = price("1")}};
    check_value_forms(fields);

    FixedMessage message;
    message.one = price("-12.34");
    message.two = fixed<38, 0>(max_38);
    message.three.emplace();
    message.three->emplace(price("2"), "two");
    message.three->emplace(price("-2"), "minus two");
    check_value_forms(message);
    check_value_forms(FixedCase{.value = FixedCase::Small{.value = price("99999999.99")}});
    check_value_forms(FixedCase{.value = FixedCase::Large{.value = fixed<38, 10>(-max_38)}});

    CHECK_EQ(test::encoded(FixedCase{.value = FixedCase::Small{.value = price("12.50")}}),
             join({{1, 0}, le<std::uint64_t>(1250)}));
    CHECK_EQ(test::encoded(FixedCase{.value = FixedCase::Large{.value = fixed_text<38, 10>("-1")}}),
             join({{2, 0}, le(static_cast<u128>(i128{-10000000000}))}));
}

/// A scaled integer of more than `P` digits is rejected wherever it is.
TEST(fixed_validation) {
    const std::vector<std::uint8_t> one = le<std::uint64_t>(100);
    for (const std::int64_t scaled : {std::int64_t{10000000000}, std::int64_t{-10000000000},
                                      std::numeric_limits<std::int64_t>::min()}) {
        const std::vector<std::uint8_t> bad = le(static_cast<std::uint64_t>(scaled));
        CHECK_ERROR(proto_packet::decode<Prices>(join({one, bad})), Error::InvalidFixed);
        CHECK_EQ(codec::check_value<codec::List<PriceCodec>>(bad), Error::InvalidFixed);
        CHECK_EQ(codec::check_value<codec::List<codec::Type<Prices>>>(join({one, one, bad, one})),
                 Error::InvalidFixed);
        CHECK_ERROR(proto_packet::decode<FixedCase>(join({{1, 0}, bad})), Error::InvalidFixed);
    }
    const u128 max = proto_packet::detail::pow10(38) - 1;
    const u128 i128_max = ~static_cast<u128>(0) >> 1;
    for (const u128 scaled : {max + 1, static_cast<u128>(0) - max - 1, i128_max}) {
        CHECK_ERROR(proto_packet::decode<FixedCase>(join({{2, 0}, le(scaled)})),
                    Error::InvalidFixed);
    }

    // the fields of a struct
    const std::vector<std::uint8_t> bytes = test::encoded(FixedFields{});
    const std::array<std::pair<std::size_t, std::vector<std::uint8_t>>, 4> test_cases = {{
        {0, le(static_cast<std::uint64_t>(proto_packet::detail::pow10(18)))},
        {8, le(proto_packet::detail::pow10(19))},
        {24, le(max + 1)},
        {40, le<std::uint64_t>(10)},
    }};
    for (const auto& [offset, bad] : test_cases) {
        std::vector<std::uint8_t> invalid = bytes;
        std::ranges::copy(bad, invalid.begin() + static_cast<std::ptrdiff_t>(offset));
        CHECK_ERROR(numbers::fixed::FixedFieldsRef::from_bytes(invalid), Error::InvalidFixed);
    }
}

/// A decimal is its text in JSON, and it is a text key.
TEST(fixed_json) {
    FixedMessage message;
    message.one = price("-0.5");
    message.two = fixed<38, 0>(max_38);
    message.three.emplace();
    message.three->emplace(price("2"), "two");
    const std::string json = *proto_packet::to_json(message);
    CHECK_EQ(json,
             R"({"one":"-0.50","two":")" + std::string(38, '9') + R"(","three":{"2.00":"two"}})");
    CHECK(*proto_packet::from_json<FixedMessage>(json) == message);

    // shorter text and an integer are read, and a float number or more digits aren't
    CHECK(*from_json<PriceCodec>(R"("7.5")") == price("7.50"));
    CHECK(*from_json<PriceCodec>("-7") == price("-7.00"));
    for (const std::string_view text :
         {R"("7.555")", "7.5", R"("1000000000")", "10000000000", R"("x")", "-0"}) {
        CHECK_ERROR(from_json<PriceCodec>(text), Error::InvalidJson);
    }
    CHECK_ERROR(proto_packet::from_json<FixedMessage>(R"({"three":{"2.001":"two"}})"),
                Error::InvalidJson);
}

/// A probability is `n / max`, the nearest to a number, and read back from its `f64`.
TEST(probabilities) {
    CHECK(Probability8::zero().to_f64() == 0.0);
    CHECK(Probability8::one().to_f64() == 1.0);
    CHECK_EQ(Probability32::one().to_bits(), UINT32_MAX);
    CHECK(Probability8::from_bits(51).to_f64() == 0.2);
    CHECK(Probability16::from_bits(32768).to_f64() == 32768.0 / 65535.0);

    // the nearest probability, clamped to 0 and 1
    const std::array<std::pair<double, std::uint8_t>, 11> test_cases = {{
        {0.0, 0},
        {1.0, 255},
        {0.5, 128},
        {0.2, 51},
        {0.001, 0},
        {0.002, 1},
        {-0.5, 0},
        {1.5, 255},
        {std::numeric_limits<double>::quiet_NaN(), 0},
        {std::numeric_limits<double>::infinity(), 255},
        {-std::numeric_limits<double>::infinity(), 0},
    }};
    for (const auto& [value, bits] : test_cases) {
        CHECK_EQ(Probability8::from_f64(value).to_bits(), bits);
    }

    // every probability is read back from its `f64`
    for (std::uint32_t bits = 0; bits <= 0xFFFF; ++bits) {
        const Probability16 value = Probability16::from_bits(static_cast<std::uint16_t>(bits));
        CHECK(Probability16::from_f64(value.to_f64()) == value);
    }
    for (const std::uint32_t bits :
         {0U, 1U, 2U, UINT32_MAX / 2, UINT32_MAX / 2 + 1, UINT32_MAX - 1, UINT32_MAX}) {
        const Probability32 value = Probability32::from_bits(bits);
        CHECK(Probability32::from_f64(value.to_f64()) == value);
    }
    CHECK(Probability8::from_bits(1) < Probability8::from_bits(2));
}

/// Every form handles probabilities, which are their little-endian bits.
TEST(probability_forms) {
    const Odds odds{.win = Probability16::one(), .loss = Probability16::zero()};
    check_value_forms(odds);
    check_value_forms(ProbabilityFields{});
    ProbabilityFields fields;
    fields.one = Probability8::one();
    fields.two = Probability16::from_bits(32768);
    fields.three = Probability32::from_bits(UINT32_MAX / 2);
    fields.four = Probability8::from_bits(128);
    fields.five = {Probability32::zero(), Probability32::one()};
    fields.six = {Probability16::zero(), Probability16::from_bits(1), Probability16::one()};
    fields.seven.emplace(Probability8::zero(), Probability32::one());
    fields.seven.emplace(Probability8::one(), Probability32::zero());
    fields.eight = {odds, Odds{.win = Probability16::from_bits(16384),
                               .loss = Probability16::from_bits(49151)}};
    check_value_forms(fields);
    for (const std::uint8_t bits : std::array<std::uint8_t, 3>{0, 128, 255}) {
        ProbabilityMessage message;
        message.one = Probability8::from_bits(bits);
        message.two = Probability32::from_bits(static_cast<std::uint32_t>(bits) << 24);
        check_value_forms(message);
    }
    check_value_forms(
        ProbabilityCase{.value = ProbabilityCase::Eight{.value = Probability8::from_bits(128)}});
    check_value_forms(
        ProbabilityCase{.value = ProbabilityCase::ThirtyTwo{.value = Probability32::one()}});
    const ProbabilityCase thirty_two{
        .value = ProbabilityCase::ThirtyTwo{.value = Probability32::from_bits(0x01020304)}};
    CHECK_EQ(test::encoded(thirty_two), test::bytes("020004030201"));
}

/// A probability is its number in JSON, which is read back as the same probability.
TEST(probability_json) {
    ProbabilityMessage message;
    message.one = Probability8::from_bits(51);
    message.two = Probability32::one();
    CHECK_EQ(*proto_packet::to_json(message), std::string(R"({"one":0.2,"two":1.0})"));
    CHECK_EQ(json_of<codec::P32>(Probability32::from_bits(UINT32_MAX / 3)),
             std::string("0.3333333333333333"));
    CHECK(*from_json<codec::P8>("1") == Probability8::one());
    CHECK(*from_json<codec::P8>("0.5") == Probability8::from_bits(128));
    for (const std::string_view text : {"-0.1", "1.01", "2", "-1", R"("0.5")"}) {
        CHECK_ERROR(from_json<codec::P8>(text), Error::InvalidJson);
    }
}

namespace {

/// Creates the `bigint` of the decimal `text`.
BigInt big(std::string_view text) {
    std::optional<BigInt> value = BigInt::from_text(text);
    CHECK(value.has_value());
    return std::move(*value);
}

/// The smallest `i128`.
constexpr i128 i128_min = static_cast<i128>(static_cast<u128>(1) << 127);

/// The integers at the edges of their bytes, and a large one.
std::vector<BigInt> edges() {
    std::vector<BigInt> values;
    values.emplace_back(0);
    values.emplace_back(-1);
    values.emplace_back(127);
    values.emplace_back(128);
    values.emplace_back(-128);
    values.emplace_back(-129);
    values.emplace_back(~static_cast<u128>(0));
    values.emplace_back(i128_min);
    values.push_back(big("-123456789012345678901234567890123456789012345678901234567890"));
    return values;
}

} // namespace

/// A `bigint` is its fewest little-endian two's complement bytes, and 0 has none.
TEST(big_int_encoding) {
    const std::array<std::pair<BigInt, std::string_view>, 12> test_cases = {{
        {BigInt(0), ""},
        {BigInt(1), "01"},
        {BigInt(-1), "ff"},
        {BigInt(127), "7f"},
        {BigInt(128), "8000"},
        {BigInt(-128), "80"},
        {BigInt(-129), "7fff"},
        {BigInt(std::uint8_t{255}), "ff00"},
        {BigInt(256), "0001"},
        {BigInt(-256), "00ff"},
        {BigInt(INT64_MIN), "0000000000000080"},
        {BigInt(UINT64_MAX), "ffffffffffffffff00"},
    }};
    for (const auto& [value, hex] : test_cases) {
        const std::vector<std::uint8_t> bytes = test::bytes(hex);
        CHECK_EQ(test::copy(value.bytes()), bytes);
        CHECK(BigIntRef::from_bytes(bytes)->decode() == value);
        CHECK(BigInt::from_signed_bytes(bytes) == value);
    }

    // more bytes than the fewest are rejected
    for (const std::string_view hex : {"00", "7f00", "ffff", "80ff", "010000", "0000"}) {
        const std::vector<std::uint8_t> bytes = test::bytes(hex);
        CHECK_EQ(BigIntRef::validate(bytes), Error::InvalidBigInt);
        CHECK_ERROR(BigIntRef::from_bytes(bytes), Error::InvalidBigInt);
        CHECK_ERROR(BigInt::from_bytes(bytes), Error::InvalidBigInt);
    }
    CHECK(BigInt::from_signed_bytes(test::bytes("7f0000")) == BigInt(127));
    CHECK(BigInt::from_signed_bytes(test::bytes("ffff")) == BigInt(-1));
}

/// A `bigint` converts to and from the primitive integers and its decimal text, and is ordered by
/// number.
TEST(big_int_integers) {
    const u128 u128_max = ~static_cast<u128>(0);
    CHECK(BigInt(i128_min).to_i128() == i128_min);
    CHECK(BigInt(u128_max).to_u128() == u128_max);
    CHECK(!BigInt(u128_max).to_i128().has_value());
    CHECK(!BigInt(-1).to_u128().has_value());
    CHECK(BigInt(-1).to_i64() == -1);
    CHECK(BigInt(UINT64_MAX).to_u64() == UINT64_MAX);
    CHECK(!BigInt(UINT64_MAX).to_i64().has_value());
    CHECK(!big("340282366920938463463374607431768211456").to_u128().has_value());

    const std::array<std::pair<std::string_view, std::string_view>, 7> test_cases = {{
        {"0", "0"},
        {"-0", "0"},
        {"007", "7"},
        {"-129", "-129"},
        {"340282366920938463463374607431768211455", "340282366920938463463374607431768211455"},
        {"-170141183460469231731687303715884105728", "-170141183460469231731687303715884105728"},
        {"-0001000000000000000000000000000000000000000", "-1000000000000000000000000000000000000000"},
    }};
    for (const auto& [text, expected] : test_cases) {
        CHECK_EQ(big(text).to_text(), std::string(expected));
    }
    for (const std::string_view text : {"", "-", "+1", "1.0", " 1", "1e3", "--1", "0x10"}) {
        CHECK(!BigInt::from_text(text).has_value());
    }

    const std::array<std::string_view, 11> ordered = {
        "-1000000000000000000000000000000",
        "-129",
        "-128",
        "-1",
        "0",
        "1",
        "127",
        "128",
        "255",
        "256",
        "1000000000000000000000000000000",
    };
    for (std::size_t i = 1; i < ordered.size(); ++i) {
        CHECK(big(ordered[i - 1]) < big(ordered[i]));
        CHECK(big(ordered[i - 1]).as_ref() < big(ordered[i]).as_ref());
    }
}

/// Every form handles `bigint` values, which are views of their bytes.
TEST(big_int_forms) {
    check_value_forms(BigIntFields{});
    BigIntFields fields;
    fields.one = BigInt(-129);
    fields.two = BigInt();
    fields.three = edges();
    fields.four = {BigInt(128), BigInt(-1)};
    const std::vector<BigInt> values = edges();
    fields.five.insert(values.begin(), values.end());
    for (std::size_t i = 0; i < values.size(); ++i) {
        fields.six.emplace(values[i], values[values.size() - 1 - i]);
    }
    check_value_forms(fields);

    BigIntMessage message;
    message.one = BigInt();
    message.two = edges();
    message.three.emplace();
    message.three->emplace(BigInt(-1), "minus one");
    message.three->emplace(BigInt(~static_cast<u128>(0)), "max");
    check_value_forms(message);
    for (const BigInt& edge : edges()) {
        check_value_forms(BigIntCase{.value = BigIntCase::Value{.value = edge}});
    }
    check_value_forms(BigIntCase{.value = BigIntCase::List{.value = edges()}});
    CHECK_EQ(test::encoded(BigIntCase{.value = BigIntCase::Value{.value = BigInt(-129)}}),
             test::bytes("01007fff"));

    // a view of a set or a map is searched by the view of a `bigint`
    const std::vector<std::uint8_t> bytes = test::encoded(fields);
    const proto_packet::Result<numbers::big_ints::BigIntFieldsRef> ref =
        numbers::big_ints::BigIntFieldsRef::from_bytes(bytes);
    CHECK(ref->five().contains(BigInt(-129)));
    CHECK(!ref->five().contains(BigInt(129)));
    CHECK(ref->six().get(BigInt(0)) == BigIntRef(values.back()));
    CHECK(!ref->six().get(BigInt(1)).has_value());
}

/// More bytes than the fewest are rejected wherever they are.
TEST(big_int_validation) {
    for (const std::string_view hex : {"010000", "01007f00", "0100ffff"}) {
        CHECK_ERROR(proto_packet::decode<BigIntCase>(test::bytes(hex)), Error::InvalidBigInt);
    }
    std::vector<std::uint8_t> list;
    CHECK_EQ(codec::encode_to<codec::List<codec::BigIntCodec>>({BigInt(1), BigInt(2)}, list),
             Error::None);
    list.back() = 0;
    CHECK_EQ(codec::check_value<codec::List<codec::BigIntCodec>>(list), Error::InvalidBigInt);

    BigIntMessage message;
    message.one = BigInt(1);
    std::vector<std::uint8_t> encoded = test::encoded(message);
    encoded.back() = 0;
    CHECK_ERROR(numbers::big_ints::BigIntMessageRef::from_bytes(encoded), Error::InvalidBigInt);
}

/// A `bigint` is its decimal text in JSON, and it is a text key.
TEST(big_int_json) {
    BigIntMessage message;
    message.one = BigInt(-129);
    message.two = std::vector<BigInt>{BigInt(), BigInt(~static_cast<u128>(0))};
    message.three.emplace();
    message.three->emplace(BigInt(7), "seven");
    const std::string json = *proto_packet::to_json(message);
    CHECK_EQ(json, std::string(R"({"one":"-129","two":["0","340282366920938463463374607431768211455"],)"
                               R"("three":{"7":"seven"}})"));
    CHECK(*proto_packet::from_json<BigIntMessage>(json) == message);

    // an integer number is read too
    CHECK(*from_json<codec::BigIntCodec>("-5") == BigInt(-5));
    CHECK(*from_json<codec::BigIntCodec>("18446744073709551615") == BigInt(UINT64_MAX));
    for (const std::string_view text : {R"("1.5")", R"("")", "1.5", R"("+1")"}) {
        CHECK_ERROR(from_json<codec::BigIntCodec>(text), Error::InvalidJson);
    }
}

namespace {

/// Gets the text of the `u128` `value`.
std::string u128_text(u128 value) {
    std::string text;
    proto_packet::detail::write_u128(text, value);
    return text;
}

/// Gets the text of the `i128` `value`.
std::string i128_text(i128 value) {
    std::string text;
    proto_packet::detail::write_i128(text, value);
    return text;
}

} // namespace

/// A `u128` and an `i128` act like built-in integers, with the math of the compiler or without it.
TEST(int128_math) {
    const u128 max = ~u128();
    const std::uint64_t ones = UINT64_MAX;
    static_assert(wide(1, 0) * wide(0, 3) == wide(3, 0));
    static_assert(~u128() / wide(1, 1) == wide(0, UINT64_MAX));

    // the carries and the borrows between the halves
    CHECK(wide(0, ones) + 1 == wide(1, 0));
    CHECK(wide(1, 0) - 1 == wide(0, ones));
    CHECK(max + 1 == u128());
    CHECK(u128() - 1 == max);
    CHECK(wide(0, ones) * wide(0, ones) == wide(ones - 1, 1));
    CHECK(max * max == 1);

    // a divisor of one half, of 32 bits and of more
    CHECK(max / wide(1, 0) == wide(0, ones));
    CHECK(max % wide(1, 0) == wide(0, ones));
    CHECK(max / wide(1, 1) == wide(0, ones));
    CHECK(max % wide(1, 1) == 0);
    CHECK(max / 0xFFFFFFFF == wide(0x100000001, 0x100000001));
    CHECK(max / 10 == wide(0x1999999999999999, 0x9999999999999999));
    CHECK(max % 10 == 5);
    CHECK(wide(5, 7) / wide(5, 7) == 1);
    CHECK(wide(5, 7) / wide(5, 8) == 0);
    CHECK(wide(5, 7) % wide(5, 8) == wide(5, 7));
    const u128 divisor = 0x1234567890;
    const u128 quotient = wide(0x10, 0x23456789ABCDEF01);
    CHECK((quotient * divisor + 0x1234) / divisor == quotient);
    CHECK((quotient * divisor + 0x1234) % divisor == 0x1234);

    // the shifts across the halves
    CHECK((u128(1) << 0) == 1);
    CHECK((u128(1) << 64) == wide(1, 0));
    CHECK(((u128(1) << 127) >> 127) == 1);
    CHECK((wide(1, 0) >> 1) == wide(0, 0x8000000000000000));
    CHECK((i128(-256) >> 4) == -16);
    CHECK((i128(-1) >> 100) == -1);
    CHECK((i128(-1) << 64) == static_cast<i128>(wide(ones, 0)));
    CHECK((static_cast<i128>(u128(1) << 127) >> 127) == -1);

    // the order, the signs and the conversions
    CHECK(i128(-1) < 0);
    CHECK(i128(0) < 1);
    CHECK(i128_min < i128(-1));
    CHECK(wide(1, 0) > wide(0, ones));
    CHECK(i128(-7) / 2 == -3);
    CHECK(i128(-7) % 2 == -1);
    CHECK(i128(7) / -2 == -3);
    CHECK(i128(7) % -2 == 1);
    CHECK(-i128(5) == -5);
    CHECK(static_cast<std::int64_t>(i128(-5)) == -5);
    CHECK(static_cast<u128>(i128(-1)) == max);
    CHECK(u128(-1) == max);
    CHECK(static_cast<bool>(wide(1, 0)));
    CHECK(!static_cast<bool>(u128()));

    // the text, which divides by 10
    CHECK_EQ(u128_text(max), std::string("340282366920938463463374607431768211455"));
    CHECK_EQ(u128_text(0), std::string("0"));
    CHECK_EQ(i128_text(i128_min), std::string("-170141183460469231731687303715884105728"));
    CHECK_EQ(i128_text(-1), std::string("-1"));
}
