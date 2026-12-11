#include <algorithm>
#include <cstdint>
#include <fstream>
#include <map>
#include <span>
#include <string>
#include <string_view>
#include <vector>

#include "test.hpp"
#include "vectors.hpp"

namespace test {

const Checks* vector_checks(std::string_view name) {
    for (const std::span<const NamedChecks> part :
         {struct_checks(), message_checks(), variant_checks()}) {
        const auto entry = std::ranges::find(part, name, &NamedChecks::first);
        if (entry != part.end()) {
            return &entry->second;
        }
    }
    return nullptr;
}

} // namespace test

namespace {

/// A vector of `test/vectors/encodings.jsonl`.
struct Vector {
    /// The qualified schema name of the type.
    std::string type;

    /// The JSON.
    std::string json;

    /// The encoded bytes, in hex.
    std::string hex;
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
                return in.string(vector.json);
            }
            if (key == "hex") {
                return in.string(vector.hex);
            }
            return in.skip();
        });
    CHECK_EQ(error, proto_packet::Error::None);
    return vector;
}

/// Reads the vectors of `test/vectors/encodings.jsonl`.
std::vector<Vector> read_vectors() {
    std::ifstream file(PROTO_PACKET_VECTORS);
    CHECK(file.is_open());
    std::vector<Vector> vectors;
    std::string line;
    while (std::getline(file, line)) {
        vectors.push_back(read_vector(line));
    }
    CHECK(!vectors.empty());
    return vectors;
}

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
            checks->vector(test::bytes(vector.hex), vector.json);
        } catch (const test::Failure& failure) {
            failures += "\n  " + vector.type + " " + vector.hex + "\n    " + failure.message;
        }
    }
    if (!failures.empty()) {
        test::fail(__FILE__, __LINE__, "failed vectors:" + failures);
    }
}

/// Checks the setters of the bufs of each two vectors of a type, setting the first to the second.
TEST(vector_setters) {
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
        test::fail(__FILE__, __LINE__, "failed setters:" + failures);
    }
}
