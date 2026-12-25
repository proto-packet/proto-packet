#include <algorithm>
#include <array>
#include <cstdint>
#include <fstream>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "numbers/big_ints/big_int_case.hpp"
#include "numbers/fixed/fixed_case.hpp"
#include "numbers/floats/float_case.hpp"
#include "test.hpp"
#include "vectors.hpp"

namespace test {

const Checks* vector_checks(std::string_view name) {
    for (const std::span<const NamedChecks> part :
         {struct_checks(), other_struct_checks(), message_checks(), variant_checks()}) {
        const auto entry = std::ranges::find(part, name, &NamedChecks::first);
        if (entry != part.end()) {
            return &entry->second;
        }
    }
    return nullptr;
}

} // namespace test

namespace {

/// A vector of `test/vectors/encodings.jsonl`, `invalid.jsonl` or `json.jsonl`.
struct Vector {
    /// The qualified schema name of the type.
    std::string type;

    /// The JSON, which an invalid vector and a value without JSON don't have.
    std::optional<std::string> json;

    /// The encoded bytes, in hex.
    std::string hex;

    /// Checks if the vector has encoded bytes, which a JSON text that isn't read doesn't.
    bool has_hex = false;

    /// The name of the error, of an invalid vector. (ex: `InvalidFloat`)
    std::string error;
};

/// Reads the vector on the `line`.
Vector read_vector(std::string_view line) {
    Vector vector;
    proto_packet::JsonReader in(line);
    const proto_packet::Error error =
        proto_packet::codec::read_object(in, [&](std::string_view key) {
            if (key == "type") {
                return in.string(vector.type);
            }
            if (key == "json") {
                return in.string(vector.json.emplace());
            }
            if (key == "hex") {
                vector.has_hex = true;
                return in.string(vector.hex);
            }
            if (key == "error") {
                return in.string(vector.error);
            }
            return in.skip();
        });
    CHECK_EQ(error, proto_packet::Error::None);
    return vector;
}

/// Reads the vectors of the file at the `path`.
std::vector<Vector> read_vectors(const char* path = PROTO_PACKET_VECTORS) {
    std::ifstream file(path);
    CHECK(file.is_open());
    std::vector<Vector> vectors;
    std::string line;
    while (std::getline(file, line)) {
        vectors.push_back(read_vector(line));
    }
    CHECK(!vectors.empty());
    return vectors;
}

/// Gets the error of decoding the `bytes` as the type with the qualified schema `name`.
proto_packet::Error invalid_error(std::string_view name, const std::vector<std::uint8_t>& bytes) {
    if (name == "numbers.floats.FloatCase") {
        return proto_packet::decode<numbers::floats::FloatCase>(bytes).error();
    }
    if (name == "numbers.fixed.FixedCase") {
        return proto_packet::decode<numbers::fixed::FixedCase>(bytes).error();
    }
    if (name == "numbers.big_ints.BigIntCase") {
        return proto_packet::decode<numbers::big_ints::BigIntCase>(bytes).error();
    }
    test::fail(__FILE__, __LINE__, "no type of the invalid vector " + std::string(name));
}

/// The names of the errors of the invalid vectors.
constexpr std::array<std::pair<std::string_view, proto_packet::Error>, 3> error_names = {{
    {"InvalidFloat", proto_packet::Error::InvalidFloat},
    {"InvalidFixed", proto_packet::Error::InvalidFixed},
    {"InvalidBigInt", proto_packet::Error::InvalidBigInt},
}};

} // namespace

/// Checks each vector of the shared test vectors, which every language passes.
TEST(vectors) {
    std::string failures;
    for (const Vector& vector : read_vectors()) {
        const test::Checks* const checks = test::vector_checks(vector.type);
        if (checks == nullptr) {
            failures += "\n  no check of the type " + vector.type;
            continue;
        }
        try {
            checks->vector(test::bytes(vector.hex), vector.json.value_or(""));
        } catch (const test::Failure& failure) {
            failures += "\n  " + vector.type + " " + vector.hex + "\n    " + failure.message;
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed vectors:" + failures);
    }
}

/// Checks that each invalid vector fails to decode with its error, as it does in every language.
TEST(invalid_vectors) {
    for (const Vector& vector : read_vectors(PROTO_PACKET_INVALID_VECTORS)) {
        const auto index = static_cast<std::size_t>(
            std::ranges::find(error_names, vector.error,
                              &std::pair<std::string_view, proto_packet::Error>::first) -
            error_names.begin());
        CHECK(index < error_names.size());
        CHECK_EQ(invalid_error(vector.type, test::bytes(vector.hex)), error_names.at(index).second);
    }
}

/// Checks that the text of each JSON vector reads to its bytes or isn't read, as in every language.
///
/// # Note
/// - A vector without a text has the bytes of a value that has no JSON.
TEST(json_vectors) {
    std::string failures;
    for (const Vector& vector : read_vectors(PROTO_PACKET_JSON_VECTORS)) {
        const test::Checks* const checks = test::vector_checks(vector.type);
        CHECK(checks != nullptr);
        if (!vector.json) {
            CHECK_EQ(checks->json_error(test::bytes(vector.hex)), proto_packet::Error::TooLarge);
            continue;
        }
        const std::optional<std::vector<std::uint8_t>> bytes = checks->read(*vector.json);
        if (vector.has_hex ? bytes != test::bytes(vector.hex) : bytes.has_value()) {
            failures += "\n  " + vector.type + " " + *vector.json;
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed JSON vectors:" + failures);
    }
}

/// Checks each two vectors of a type: the setters of a buf of the first, and the order of both.
TEST(vector_pairs) {
    std::map<std::string, std::vector<std::string>> types;
    for (const Vector& vector : read_vectors()) {
        types[vector.type].push_back(vector.hex);
    }
    std::string failures;
    for (const auto& [type, vectors] : types) {
        const test::Checks* const checks = test::vector_checks(type);
        CHECK(checks != nullptr);
        for (const std::string& first : vectors) {
            for (const std::string& second : vectors) {
                try {
                    checks->pair(test::bytes(first), test::bytes(second));
                } catch (const test::Failure& failure) {
                    failures += "\n  " + type;
                    failures += " " + first;
                    failures += " " + second;
                    failures += "\n    " + failure.message;
                }
            }
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed pairs:" + failures);
    }
}
